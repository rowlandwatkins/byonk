//! Kiosk / virtual display: a browser tab (iPad kiosk, TV, spare monitor) that
//! shows a screen or a deck in **full colour**, driven by a self-contained
//! tokenized public URL. See `docs/kiosk-design.md`.
//!
//! The routes are public (no dev-auth): the token in the URL path is the
//! credential. It maps to exactly one `kind: kiosk` device (its screen, panel,
//! dimensions), so a token grants read-render for that one device and nothing
//! more — it cannot configure, recover, or reach another device's content.
//!
//!   GET  /k/{token}         → the kiosk viewer page (kiosk.html), token in path
//!   GET  /k/image/{token}   → the full-colour render of the current slide (PNG)
//!   GET  /k/{token}/deck    → the device's deck position (status)
//!   POST /k/{token}/deck    → navigate the device's deck
//!
//! The image endpoint reuses the undithered preview render path
//! (`ScreenStore::render` with `include_raw = true` → `raw_png`) so the pixels
//! match the undithered preview, caches in `PreviewCache`, and records
//! per-device render status so a broken kiosk screen surfaces in the Fleet
//! pane exactly as a broken physical device does.

use axum::{
    body::Bytes,
    extract::{Path, State},
    http::{header, StatusCode},
    response::{Html, Json, Response},
};
use serde::Deserialize;
use utoipa::ToSchema;

use crate::error::ApiError;
use crate::server::AppState;

/// Serve the kiosk viewer page for `/k/{token}`. The page's `<title>` is
/// set to the device's configured name (falling back to "Byonk Kiosk" when
/// the name is unset or the token is unknown), so the browser tab / iPad
/// home-screen label matches the name in the Fleet pane.
pub async fn handle_kiosk_page(
    State(state): State<AppState>,
    Path(token): Path<String>,
) -> Html<String> {
    let config = state.config.load();
    let title = config
        .find_device_by_token(&token)
        .and_then(|(_, dc)| dc.name.as_ref().filter(|n| !n.is_empty()))
        .cloned()
        .unwrap_or_else(|| "Byonk Kiosk".to_string());
    let html = include_str!("../../static/kiosk/kiosk.html").replace("{{kiosk_title}}", &title);
    Html(html)
}

/// The kiosk image endpoint: the full-colour render of a virtual device's
/// current slide. Returns `image/png` with an `X-Byonk-Kiosk-Refresh` header
/// (the poll cadence, seconds) and, when the device's screen is a deck, an
/// `X-Byonk-Kiosk-Deck` header (`1/{index}/{count}`, else `0`) so the page can
/// render its deck bar.
pub async fn handle_kiosk_image(
    State(state): State<AppState>,
    Path(token): Path<String>,
) -> Result<Response, ApiError> {
    let config = state.config.load_full();
    let (key, device_config) = config
        .find_device_by_token(&token)
        .ok_or(ApiError::NotFound)?;
    render_kiosk_image(&state, key, device_config, &config).await
}

/// Render the current slide of a kiosk device in full colour. Factored out of
/// [`handle_kiosk_image`] so the deck navigation handlers can re-render after a
/// move and so the render + cache + status logic is directly testable.
pub async fn render_kiosk_image(
    state: &AppState,
    key: &str,
    device_config: &crate::models::DeviceConfig,
    config: &crate::models::AppConfig,
) -> Result<Response, ApiError> {
    use crate::api::display::{device_panel_key, registry_model, resolve_preview_dimensions};
    use crate::models::{DisplaySpec, DitherTuningValues};
    use crate::services::DeviceRegistry;

    // Registry identity (absent for a kiosk that has never polled — normal).
    let seen = state
        .registry
        .find_by_id(&crate::models::DeviceId::new(key))
        .await?;

    // A kiosk poll *is* the liveness signal: a kiosk is config-only, so it has
    // no firmware `last_seen`. Record the sighting so the Fleet pane counts it
    // online while it's actively polling (it polls every `refresh` seconds).
    state
        .render_status
        .mark_seen(&crate::models::DeviceId::new(key))
        .await;

    // The panel `/api/display` would pick for this device: its `panel:`, else
    // the Board/Model of its last poll. A kiosk rarely polls with headers, so
    // the panel comes from its config's `panel:` (or none).
    let config_key = config.resolve_device_key(
        key,
        seen.as_ref()
            .map(|d| d.api_key.registration_code())
            .as_deref(),
    );
    let model = match &config_key {
        Some(k) => registry_model(&state.registry, config, k).await,
        None => "og".to_string(),
    };
    let sighting = match &config_key {
        Some(k) => state.dev_overrides.sightings.read().await.get(k).cloned(),
        None => None,
    };
    let panel_key = device_panel_key(config, device_config, sighting.as_ref());
    let panel = panel_key.as_deref().and_then(|n| config.get_panel(n));

    // Current deck slide (the deck state the Fleet pane also navigates). For a
    // static screen there is no deck, so slide 0 (ignored by the renderer).
    let slide_index = {
        let slides = state.content_pipeline.device_deck_slides_by_key(key);
        match slides {
            Some(slides) => {
                let dev_id = crate::models::DeviceId::new(key);
                state
                    .deck_registry
                    .get_or_init(&dev_id, &slides)
                    .await
                    .slide_index
            }
            None => 0,
        }
    };

    // PA override: if the device has an active PA announcement, render the
    // PA screen instead of the device's normal screen. The PA screen receives
    // the message text as a parameter.
    let pa_announcement = state.pa_registry.get(key).await;
    let screen_ref = if pa_announcement.is_some() {
        "byonk-builtin/pa-announcement".to_string()
    } else {
        device_config.screen.clone()
    };

    // If there's a PA announcement, inject the message into the params.
    let effective_params = {
        let mut p = device_config.params.clone();
        if let Some(pa) = &pa_announcement {
            p.insert(
                "message".to_string(),
                serde_yaml::Value::String(pa.message.clone()),
            );
        }
        p
    };

    // The kiosk prefers the **vector SVG** (crisp at any window size + cheap to
    // re-poll on a fast live cadence, since the browser rasterizes it, not us).
    // We render SVG-only first; if that comes back with no SVG (a screen that
    // produces no expanded markup) or fails, we fall through to the PNG path
    // below, which also renders the error image.
    let base_opts = || crate::services::screen_store::RenderOpts {
        model: model.clone(),
        width: panel.and_then(|p| p.width),
        height: panel.and_then(|p| p.height),
        panel: panel_key.clone(),
        dither: device_config.dither.clone(),
        max_error: device_config.max_error,
        chroma_clamp: device_config.chroma_clamp,
        noise_scale: device_config.noise_scale,
        strength: device_config.strength,
        gamut: device_config.gamut.clone(),
        timestamp: None,
        include_raw: false,
        include_svg: true,
        svg_only: false,
        use_actual: Some(false), // full colour: never map to measured palette
        colors_actual: None,
        params: effective_params.clone(),
        slide_index,
        device: Some(crate::services::screen_store::DevicePreview {
            mac: key.to_string(),
            firmware_version: None,
            battery_voltage: None,
            rssi: None,
            colors: device_config.colors.clone(),
            colors_actual: device_config.colors_actual.clone(),
            dither: device_config.dither.clone(),
            tuning: DitherTuningValues {
                deprecated_error_clamp: None,
                max_error: device_config.max_error,
                noise_scale: device_config.noise_scale,
                chroma_clamp: device_config.chroma_clamp,
                strength: device_config.strength,
                gamut: device_config.gamut.clone(),
            },
            refresh: device_config.refresh,
            final_rung: device_config.device_final(),
        }),
    };

    let png_screen_ref = screen_ref.clone();
    let store = state.screen_store.clone();
    // A second handle for the PNG fallback pass: the SVG pass's `spawn_blocking`
    // moves `store` (and `screen_ref`) into its closure, so the fallback needs
    // its own `Arc` + its own copy of the screen ref.
    let png_store = store.clone();

    // --- Primary path: the full-colour SVG (live, crisp) -------------------
    let svg_opts = {
        let mut o = base_opts();
        o.svg_only = true;
        o.include_svg = true;
        o
    };
    let svg_rendered = tokio::task::spawn_blocking(move || store.render(&screen_ref, svg_opts))
        .await
        .map_err(|e| ApiError::Internal(format!("kiosk render panicked: {e}")))?;

    let deck_header = kiosk_deck_header(state, key, device_config.auto_advance).await;
    // The kiosk's ticker line (kiosk chrome, not screen content): the device's
    // configured `ticker:` text, or empty when unset. Carried to the page in
    // the `X-Byonk-Kiosk-Ticker` header so the kiosk can show a scrolling bar
    // at the bottom of the screen. Trimmed so whitespace-only config is the
    // same as no ticker.
    //
    // The value is base64-encoded before it goes into the header: HTTP header
    // values are decoded by the browser as ISO-8859-1 (not UTF-8), so raw
    // non-ASCII text (an em-dash, a middle dot) would be mangled into
    // mojibake. Base64 is pure ASCII, so it survives the header round-trip;
    // the kiosk page decodes it back to UTF-8 with `atob` + a UTF-8 decode.
    let ticker_raw = device_config
        .ticker
        .as_deref()
        .unwrap_or("")
        .trim()
        .to_string();
    let ticker = if ticker_raw.is_empty() {
        String::new()
    } else {
        use base64::Engine as _;
        base64::engine::general_purpose::STANDARD.encode(ticker_raw.as_bytes())
    };
    // `1` while a PA announcement is active, `0` otherwise. The kiosk page uses
    // this to slide the ticker bar out of the way for the duration of the PA
    // (a scrolling ticker over a PA message is distracting), then slide it back
    // when the announcement clears. The PA screen itself is rendered in place of
    // the device's normal screen (see the `screen_ref` above), so this is purely
    // a signal to the kiosk chrome.
    let pa_active = if pa_announcement.is_some() { "1" } else { "0" };
    if let (None, Some(svg)) = (&svg_rendered.error, svg_rendered.svg.as_ref()) {
        if !svg.trim().is_empty() {
            // A clean render clears any previously recorded error.
            state
                .render_status
                .clear(&crate::models::DeviceId::new(key))
                .await;
            return Ok(svg_response(svg, &deck_header, &ticker, pa_active));
        }
    }

    // --- Fallback path: the full-colour PNG (or the error image) -----------
    // Re-render with the rasterized output (the SVG-only pass above skipped it).
    let (width, height) = (base_opts().width, base_opts().height);
    let png_opts = {
        let mut o = base_opts();
        o.svg_only = false;
        o.include_raw = true;
        o.include_svg = false;
        o
    };
    let rendered = tokio::task::spawn_blocking(move || png_store.render(&png_screen_ref, png_opts))
        .await
        .map_err(|e| ApiError::Internal(format!("kiosk render panicked: {e}")))?;

    // Full-colour pixels: the undithered `raw_png`. Fall back to the error
    // image (rendered in the resolved palette) if the render failed or the raw
    // rasterization did not come back.
    let (png, _is_error) = match rendered.error.as_ref() {
        Some(err) => {
            // Record the failure per device so the Fleet pane flags it, exactly
            // as it does for a physical device (Phase 2).
            state
                .render_status
                .record_error(&crate::models::DeviceId::new(key), err.message.clone())
                .await;
            let svg = state.content_pipeline.render_error_svg(&err.message);
            let (w, h) = resolve_preview_dimensions(&model, width, height, (None, None));
            let spec = DisplaySpec::from_dimensions(w, h).unwrap_or(crate::models::DisplaySpec::OG);
            let palette = crate::api::display::resolve_query_palette(&model, None);
            let png = state
                .content_pipeline
                .render_png_from_svg(
                    &svg, spec, &palette, None, false, None, None, None, &mut None,
                )
                .unwrap_or_default();
            (png, true)
        }
        None => {
            // A clean render clears any previously recorded error.
            state
                .render_status
                .clear(&crate::models::DeviceId::new(key))
                .await;
            match rendered.raw_png.filter(|p| !p.is_empty()) {
                Some(png) => (png, false),
                None => {
                    let svg = state
                        .content_pipeline
                        .render_error_svg("full-colour render unavailable");
                    let (w, h) = resolve_preview_dimensions(&model, width, height, (None, None));
                    let spec = DisplaySpec::from_dimensions(w, h)
                        .unwrap_or(crate::models::DisplaySpec::OG);
                    let palette = crate::api::display::resolve_query_palette(&model, None);
                    let png = state
                        .content_pipeline
                        .render_png_from_svg(
                            &svg, spec, &palette, None, false, None, None, None, &mut None,
                        )
                        .unwrap_or_default();
                    (png, true)
                }
            }
        }
    };

    if png.is_empty() {
        return Err(ApiError::Internal("kiosk render produced no image".into()));
    }

    let refresh_rate = rendered.refresh_rate.max(2); // floor: a kiosk must not hammer
                                                     // `deck_header` was computed once up front (shared by the SVG and PNG
                                                     // responses, so the page's deck bar is honest whichever path answered).
    let response = Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "image/png")
        .header(header::CONTENT_LENGTH, png.len().to_string())
        .header(header::CACHE_CONTROL, "no-store")
        .header("X-Byonk-Kiosk-Refresh", refresh_rate.to_string())
        .header("X-Byonk-Kiosk-Deck", deck_header)
        .header("X-Byonk-Kiosk-Ticker", ticker)
        .header("X-Byonk-Kiosk-PA", pa_active)
        .body(axum::body::Body::from(Bytes::from(png)))
        .map_err(|e| ApiError::Internal(format!("building kiosk response: {e}")))?;
    Ok(response)
}

/// The `X-Byonk-Kiosk-Deck` header value for a kiosk device:
/// `1/{index}/{count}/{auto_advance_secs}` when its screen is a deck (so the
/// page builds its nav bar and, if `auto_advance_secs > 0`, advances the deck
/// on that cadence), else `0`. Factored so the SVG and PNG responses share one
/// computation.
///
/// `count` is the number of slides (from the device's deck state, not the
/// current index — a slide that is not the last still reports the full count).
/// `auto_advance_secs` is the device's `auto_advance` setting (0 = no
/// auto-advance); it is the only signal the kiosk page has that the deck should
/// play hands-free.
async fn kiosk_deck_header(state: &AppState, key: &str, auto_advance: Option<u32>) -> String {
    let slides = match state.content_pipeline.device_deck_slides_by_key(key) {
        Some(slides) => slides,
        None => return "0".to_string(),
    };
    let device = crate::models::DeviceId::new(key);
    let st = state.deck_registry.get_or_init(&device, &slides).await;
    // Auto-advance cadence: the device's `auto_advance` (seconds), 0 if unset.
    // Only a kiosk reads it; a physical device's poll never reaches this header.
    let auto = auto_advance.unwrap_or(0);
    format!("1/{}/{}/{auto}", st.slide_index, st.slide_count)
}

/// The poll cadence a live kiosk uses when the server answers with the vector
/// SVG: **1 s**, flat. A kiosk is a live display — a clock or dashboard should
/// tick smoothly, not jump on the screen's (e-ink-era, possibly slow) refresh
/// rate. The SVG is cheap to re-poll (the browser rasterizes it, not the
/// server), so a 1 s cadence is light even for a wall-mounted display. This is
/// independent of the screen's `refresh` (which bounds how often the screen's
/// *data* changes, not how often a live display should repaint).
const KIOSK_LIVE_REFRESH_SECS: &str = "1";

/// Build the kiosk SVG response: the full-colour, undithered, Tera-expanded SVG
/// served as `image/svg+xml` so the browser scales it crisply. Carries the live
/// 1 s `X-Byonk-Kiosk-Refresh` cadence (see [`KIOSK_LIVE_REFRESH_SECS`]), the
/// `X-Byonk-Kiosk-Deck` header, the (base64) `X-Byonk-Kiosk-Ticker` header, and
/// the `X-Byonk-Kiosk-PA` flag (`1` while a PA announcement is active, `0`
/// otherwise — the kiosk page uses it to slide the ticker bar out of the way).
/// The SVG's own `viewBox` carries the panel's aspect ratio, so the page just
/// points an `<img>` at it.
fn svg_response(svg: &str, deck_header: &str, ticker: &str, pa_active: &str) -> Response {
    let bytes = svg.as_bytes();
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "image/svg+xml")
        .header(header::CONTENT_LENGTH, bytes.len().to_string())
        .header(header::CACHE_CONTROL, "no-store")
        .header("X-Byonk-Kiosk-Refresh", KIOSK_LIVE_REFRESH_SECS)
        .header("X-Byonk-Kiosk-Deck", deck_header)
        .header("X-Byonk-Kiosk-Ticker", ticker)
        .header("X-Byonk-Kiosk-PA", pa_active)
        .body(axum::body::Body::from(Bytes::from(bytes.to_vec())))
        .expect("static, well-formed response builder")
}

/// A kiosk deck navigation request — the same `{dir}` as the admin deck
/// endpoint, so a kiosk and the Fleet pane advance the same deck state.
#[derive(Debug, Deserialize, ToSchema)]
pub struct KioskDeckNavigateRequest {
    pub dir: String,
}

/// `GET /k/{token}/deck`: the kiosk device's deck position.
pub async fn handle_kiosk_deck_status(
    State(state): State<AppState>,
    Path(token): Path<String>,
) -> Result<Json<crate::api::admin::deck::AdminDeckResponse>, ApiError> {
    let key = kiosk_key_by_token(&state, &token)?;
    Ok(Json(
        crate::api::admin::deck::deck_status_core(&state, &key).await,
    ))
}

/// `POST /k/{token}/deck`: navigate the kiosk device's deck.
pub async fn handle_kiosk_deck_navigate(
    State(state): State<AppState>,
    Path(token): Path<String>,
    Json(body): Json<KioskDeckNavigateRequest>,
) -> Result<Json<crate::api::admin::deck::AdminDeckResponse>, ApiError> {
    let key = kiosk_key_by_token(&state, &token)?;
    Ok(Json(
        crate::api::admin::deck::deck_navigate_core(&state, &key, &body.dir).await?,
    ))
}

/// Resolve a kiosk token to its `config.devices` key (the key the deck
/// registries and the deck cores are keyed by).
fn kiosk_key_by_token(state: &AppState, token: &str) -> Result<String, ApiError> {
    let config = state.config.load_full();
    config
        .find_device_by_token(token)
        .map(|(k, _)| k.clone())
        .ok_or(ApiError::NotFound)
}
