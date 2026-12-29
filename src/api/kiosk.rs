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
    extract::{Path, Query, State},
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

#[derive(Debug, Default, Deserialize)]
pub struct KioskImageQuery {
    pub zoom: Option<String>,
}

/// The kiosk image endpoint: the full-colour render of a virtual device's
/// current slide. Returns `image/png` with an `X-Byonk-Kiosk-Refresh` header
/// (the poll cadence, seconds) and, when the device's screen is a deck, an
/// `X-Byonk-Kiosk-Deck` header (`1/{index}/{count}`, else `0`) so the page can
/// render its deck bar.
///
/// `?zoom=1` asks a fleet kiosk for the current device's screen on its own,
/// without the roll-call slide around it. Other screens ignore it.
pub async fn handle_kiosk_image(
    State(state): State<AppState>,
    Path(token): Path<String>,
    Query(query): Query<KioskImageQuery>,
) -> Result<Response, ApiError> {
    let config = state.config.load_full();
    let (key, device_config) = config
        .find_device_by_token(&token)
        .ok_or(ApiError::NotFound)?;
    let zoom = query.zoom.as_deref() == Some("1");
    render_kiosk_image(&state, key, device_config, &config, zoom).await
}

/// Render the current slide of a kiosk device in full colour. Factored out of
/// [`handle_kiosk_image`] so the deck navigation handlers can re-render after a
/// move and so the render + cache + status logic is directly testable.
pub async fn render_kiosk_image(
    state: &AppState,
    key: &str,
    device_config: &crate::models::DeviceConfig,
    config: &crate::models::AppConfig,
    zoom: bool,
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
    let registration_code = seen.as_ref().map(|d| d.api_key.registration_code());
    let config_key = config.resolve_device_key(key, registration_code.as_deref());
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
    //
    // A `fleet` screen is not a static `slides:` deck, so `device_deck_slides_by_key`
    // returns `None` for it — but the kiosk still navigates it (the roll-call
    // cycles through online devices). Its current slide is the deck registry's
    // index for this device (populated by navigation), falling back to 0.
    let slide_index = {
        let dev_id = crate::models::DeviceId::new(key);
        match state.content_pipeline.device_deck_slides_by_key(key) {
            Some(slides) => {
                state
                    .deck_registry
                    .get_or_init(&dev_id, &slides)
                    .await
                    .slide_index
            }
            None => {
                // A fleet kiosk (or a static screen): the registry's index if
                // there is one, live or saved before a restart, else 0. Not
                // `get_or_init` — a static screen has no deck state to create.
                state.deck_registry.position(&dev_id).await
            }
        }
    };

    // PA override: if the device has an active PA announcement, render the
    // PA screen instead of the device's normal screen. The PA screen receives
    // the message text as a parameter.
    let pa_candidates = crate::services::pa_registry::lookup_candidates(
        Some(key),
        config_key.as_deref(),
        registration_code.as_deref(),
    );
    let pa_announcement = state.pa_registry.get_by_candidates(&pa_candidates).await;
    let screen_ref = if pa_announcement.is_some() {
        "byonk-builtin/pa-announcement".to_string()
    } else {
        device_config.screen.clone()
    };

    // A `fleet` screen is rendered specially: it is a roll-call of the online
    // devices, one slide per device, each showing that device's live current
    // screen. The slide content (the target device's screen SVG) is computed
    // **in-process** here — not by the screen's Lua script making an HTTP
    // loopback (which would be a nested render + an auth question). We render
    // the target device's current screen SVG, Tera-fill the fleet template
    // with it, and return the SVG directly (a fleet kiosk is always a browser
    // showing full-colour SVG, so no PNG rasterization is needed).
    if !pa_announcement.is_some()
        && state
            .content_pipeline
            .device_screen_type(key)
            .is_some_and(|t| t == crate::models::ScreenType::Fleet)
    {
        return render_fleet_kiosk(state, key, slide_index, zoom).await;
    }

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
    let ticker = encode_ticker(device_config.ticker.as_deref());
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

/// Render a device's **current screen** as the full-colour SVG, keyed by the
/// device's config key (not a kiosk token). This is the fleet deck's feed:
/// a `type: fleet` screen's Lua script calls it (via `http_request`) for each
/// online device and embeds the returned SVG into the fleet slide.
///
/// It reuses the kiosk's render path (current deck slide, PA override, panel
/// resolution, full-colour SVG) but differs in two ways that matter for a
/// *server-side* caller:
/// - it does **not** `mark_seen` the device — a fleet deck polling a target is
///   not that target's own liveness signal (it would keep offline devices
///   "online" for as long as the fleet deck kept polling them);
/// - it returns the bare SVG (no kiosk chrome headers: no deck/ticker/PA
///   headers, no refresh cadence) — the fleet slide embeds the SVG as content,
///   it is not a kiosk page that needs to drive its own chrome.
///
/// Returns the SVG string, or `Ok(None)` when the device has no configured
/// screen / cannot be resolved (the fleet script then shows a placeholder).
pub async fn render_device_current_svg(
    state: &AppState,
    key: &str,
) -> Result<Option<String>, ApiError> {
    use crate::api::display::{device_panel_key, registry_model};
    use crate::models::DitherTuningValues;
    use crate::services::DeviceRegistry;

    let config = state.config.load_full();
    // The device config (by key, or by registration code if the key is a MAC
    // that resolves to a code). No config → nothing to render.
    let registration_code = state
        .registry
        .find_by_id(&crate::models::DeviceId::new(key))
        .await?
        .map(|d| d.api_key.registration_code());
    let device_config = config
        .get_device_config(key)
        .or_else(|| {
            registration_code
                .as_deref()
                .and_then(|c| config.get_device_config_for_code(c))
        })
        .ok_or(ApiError::NotFound)?;

    // Panel/model resolution — the same lookups the kiosk image path makes.
    let config_key = config.resolve_device_key(key, registration_code.as_deref());
    let model = match &config_key {
        Some(k) => registry_model(&state.registry, &config, k).await,
        None => "og".to_string(),
    };
    let sighting = match &config_key {
        Some(k) => state.dev_overrides.sightings.read().await.get(k).cloned(),
        None => None,
    };
    let panel_key = device_panel_key(&config, device_config, sighting.as_ref());
    let panel = panel_key.as_deref().and_then(|n| config.get_panel(n));

    // Current deck slide (the deck state the Fleet pane navigates). 0 for a
    // static screen (ignored by the renderer). This is what makes the fleet
    // slide show the device's *current* slide, not slide 0.
    let slide_index = state
        .deck_registry
        .position(&crate::models::DeviceId::new(key))
        .await;

    // PA override: an active PA announcement renders the PA screen in place of
    // the device's normal screen (same as the kiosk + preview paths). Resolve
    // against the same candidate identifiers the display handler uses, so a PA
    // triggered under an alternate valid key spelling (MAC, config key, or
    // registration-code form) still reaches the fleet roll-call embed.
    let pa_candidates = crate::services::pa_registry::lookup_candidates(
        Some(key),
        config_key.as_deref(),
        registration_code.as_deref(),
    );
    let pa_announcement = state.pa_registry.get_by_candidates(&pa_candidates).await;
    let screen_ref = if pa_announcement.is_some() {
        "byonk-builtin/pa-announcement".to_string()
    } else {
        device_config.screen.clone()
    };
    let mut effective_params = device_config.params.clone();
    if let Some(pa) = &pa_announcement {
        effective_params.insert(
            "message".to_string(),
            serde_yaml::Value::String(pa.message.clone()),
        );
    }

    let width = panel.and_then(|p| p.width);
    let height = panel.and_then(|p| p.height);
    let opts = crate::services::screen_store::RenderOpts {
        model: model.clone(),
        width,
        height,
        panel: panel_key,
        dither: device_config.dither.clone(),
        max_error: device_config.max_error,
        chroma_clamp: device_config.chroma_clamp,
        noise_scale: device_config.noise_scale,
        strength: device_config.strength,
        gamut: device_config.gamut.clone(),
        timestamp: None,
        include_raw: false,
        include_svg: true,
        svg_only: true,
        use_actual: Some(false), // full colour: never map to a measured palette
        colors_actual: None,
        params: effective_params,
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

    let store = state.screen_store.clone();
    let rendered = tokio::task::spawn_blocking(move || store.render(&screen_ref, opts))
        .await
        .map_err(|e| ApiError::Internal(format!("current-screen render panicked: {e}")))?;

    if rendered.error.is_some() {
        // A render error (script failure, missing template) — the fleet script
        // shows a placeholder rather than an error image in the roll-call.
        return Ok(None);
    }
    match rendered.svg.as_ref() {
        Some(svg) if !svg.trim().is_empty() => Ok(Some(svg.clone())),
        _ => Ok(None),
    }
}

/// Render a **fleet** kiosk: the roll-call of the online devices, showing the
/// device at `slide_index` (its live current screen). See the call site in
/// [`render_kiosk_image`] for why this is done in-process (not by the screen's
/// Lua script).
///
/// The fleet screen is `byonk-builtin/fleet-deck` (or a user fleet screen); its
/// `screen.svg` template is Tera-filled with:
/// - `is_empty`: no online devices (the template shows a placeholder);
/// - `slide_image`: the target device's current screen as a base64 data-URI
///   (embedded via `<image href=…>`, so its own viewBox is preserved);
/// - `device_name`: the target device's name (roll-call label);
/// - `device_count`: the online device count;
/// - `slide_position`: the 1-based position of this slide in the roll-call;
/// - `slide_ok`: whether the device's screen rendered (if not, `slide_image`
///   is empty and the template says so);
/// - `slide_width` / `slide_height`: the screen's size, for fitting a frame;
/// - `device_kind`: `kiosk` or `physical`;
/// - `screen_title`, `last_seen`, `battery`: the detail line, `""` if unknown;
/// - `has_ticker`: whether the page's ticker covers the bottom of the slide.
///
/// With `zoom` the response is the target device's screen itself. The
/// `X-Byonk-Kiosk-Zoom` header says which was served (`1` zoomed, `0` not):
/// a device whose screen does not render has nothing to zoom to.
pub async fn render_fleet_kiosk(
    state: &AppState,
    key: &str,
    slide_index: usize,
    zoom: bool,
) -> Result<Response, ApiError> {
    let result = render_fleet_kiosk_inner(state, key, slide_index, zoom).await;
    // Mirror the normal kiosk render path: a successful fleet render clears
    // any previous error, and a failure records one against the fleet kiosk's
    // own key so the Fleet pane flags it like any other broken device. Without
    // this, a broken fleet template returned 500 while the card stayed clean.
    let device_id = crate::models::DeviceId::new(key);
    match &result {
        Ok(_) => state.render_status.clear(&device_id).await,
        Err(err) => {
            state
                .render_status
                .record_error(&device_id, err.to_string())
                .await
        }
    }
    result
}

/// The size a rendered screen's root `<svg>` declares: its `viewBox`, else its
/// `width`/`height`. Only used to shape the roll-call frame, so an SVG that
/// declares neither gets the common panel's 800x480.
fn svg_size(svg: &str) -> (f64, f64) {
    use std::sync::LazyLock;
    static ROOT: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"<svg\b[^>]*>").expect("valid regex"));
    static ATTR: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(r#"\s(viewBox|width|height)\s*=\s*["']([^"']*)["']"#)
            .expect("valid regex")
    });
    let root = ROOT.find(svg).map_or("", |m| m.as_str());
    let attr = |name: &str| {
        ATTR.captures_iter(root)
            .find(|c| &c[1] == name)
            .map(|c| c[2].to_string())
            .unwrap_or_default()
    };
    let view_box: Vec<f64> = attr("viewBox")
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter_map(|n| n.parse().ok())
        .collect();
    let px = |name: &str| {
        attr(name)
            .trim_end_matches("px")
            .parse::<f64>()
            .unwrap_or(0.0)
    };
    let (w, h) = match view_box[..] {
        [_, _, w, h] => (w, h),
        _ => (px("width"), px("height")),
    };
    if w > 0.0 && h > 0.0 && w.is_finite() && h.is_finite() {
        (w, h)
    } else {
        (800.0, 480.0)
    }
}

/// How long ago a device checked in, for the roll-call's detail line.
fn seen_ago(last_seen: Option<&str>, now: chrono::DateTime<chrono::Utc>) -> String {
    let Some(seen) = last_seen.and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok()) else {
        return String::new();
    };
    match (now - seen.with_timezone(&chrono::Utc)).num_minutes() {
        i64::MIN..=0 => "seen just now".to_string(),
        m @ 1..=59 => format!("seen {m} min ago"),
        m => format!("seen {} h ago", m / 60),
    }
}

/// Battery charge in percent, on the scale the Fleet pane uses
/// (`batteryPct`, webui/src/lib/state/fleet.svelte.js).
fn battery_percent(voltage: f32) -> u32 {
    // 3.0 V is about empty and 4.2 V about full.
    (((voltage - 3.0) / 1.2 * 100.0).round()).clamp(0.0, 100.0) as u32
}

#[cfg(test)]
mod fleet_slide_tests {
    use super::*;

    #[test]
    fn svg_size_reads_the_root_element() {
        let size = |attrs: &str| {
            svg_size(&format!(
                "<?xml version=\"1.0\"?>\n<svg {attrs}><rect width=\"9\" height=\"9\"/></svg>"
            ))
        };
        assert_eq!(
            size(r#"viewBox="0 0 768 1024" width="10" height="10""#),
            (768.0, 1024.0)
        );
        assert_eq!(size("viewBox='0,0,300,200'"), (300.0, 200.0));
        assert_eq!(size(r#"width="640px" height="400""#), (640.0, 400.0));
        assert_eq!(
            size(r#"stroke-width="3" width="100%" height="100%""#),
            (800.0, 480.0)
        );
        assert_eq!(size(r#"viewBox="0 0 0 0""#), (800.0, 480.0));
        assert_eq!(svg_size(""), (800.0, 480.0));
    }

    #[test]
    fn detail_line_parts() {
        let now = chrono::Utc::now();
        let ago = |m| {
            seen_ago(
                Some(&(now - chrono::Duration::minutes(m)).to_rfc3339()),
                now,
            )
        };
        assert_eq!(ago(-5), "seen just now");
        assert_eq!(ago(0), "seen just now");
        assert_eq!(ago(2), "seen 2 min ago");
        assert_eq!(ago(150), "seen 2 h ago");
        assert_eq!(seen_ago(None, now), "");
        assert_eq!(battery_percent(3.6), 50);
        assert_eq!(battery_percent(5.0), 100);
        assert_eq!(battery_percent(2.0), 0);
    }
}

async fn render_fleet_kiosk_inner(
    state: &AppState,
    key: &str,
    slide_index: usize,
    zoom: bool,
) -> Result<Response, ApiError> {
    use base64::Engine as _;
    use std::collections::HashMap;

    // The fleet kiosk's own screen ref (a fleet-type screen).
    let config = state.config.load();
    let device_config = config.get_device_config(key).ok_or(ApiError::NotFound)?;
    let screen_ref = device_config.screen.clone();

    // The online device list (the roll-call's slides). Key-sorted, stable.
    // Exclude the roll-call display's own key: the fleet kiosk's own poll
    // (this very render) marks it seen, which would otherwise put it in its
    // own roll-call — a device showing itself, one slide deep.
    let all = crate::api::admin::read::online_devices(state).await?;
    let devices: Vec<_> = all.into_iter().filter(|d| d.key != key).collect();

    // The target device for this slide (clamping the index to the live count,
    // as navigation does — a device may have gone offline since the last
    // navigation, shrinking the deck). `None` when there are no online devices (the placeholder).
    let target = if devices.is_empty() {
        None
    } else {
        Some(&devices[slide_index.min(devices.len() - 1)])
    };

    let ticker = encode_ticker(device_config.ticker.as_deref());
    let mut zoomed = None;
    let mut data: HashMap<String, serde_json::Value> = HashMap::new();
    data.insert("has_ticker".into(), serde_json::json!(!ticker.is_empty()));
    match target {
        Some(dev) => {
            // The target device's current screen, as a base64 data-URI (the
            // fleet template embeds it via <image href=…>, preserving its own
            // viewBox). A device that cannot be rendered costs its own slide
            // its picture, never the roll-call.
            let slide_svg = render_device_current_svg(state, &dev.key)
                .await
                .unwrap_or_else(|e| {
                    tracing::warn!(device = %dev.key, error = %e, "roll-call render failed");
                    None
                });
            let data_uri = slide_svg.as_ref().map_or(String::new(), |svg| {
                let b64 = base64::engine::general_purpose::STANDARD.encode(svg.as_bytes());
                format!("data:image/svg+xml;base64,{b64}")
            });
            let (width, height) = svg_size(slide_svg.as_deref().unwrap_or(""));
            let screen_title = if dev.pa_active {
                "Announcement".to_string()
            } else {
                dev.screen
                    .as_deref()
                    .and_then(|s| state.content_pipeline.screen_title(s))
                    .unwrap_or_default()
            };
            // A kiosk polls every second, so "seen" says nothing about it.
            let last_seen = if dev.kind == "kiosk" {
                "live".to_string()
            } else {
                seen_ago(dev.last_seen.as_deref(), chrono::Utc::now())
            };
            let battery = dev.battery_voltage.map_or(String::new(), |v| {
                format!("battery {}%", battery_percent(v))
            });
            data.insert("slide_ok".into(), serde_json::json!(slide_svg.is_some()));
            data.insert("slide_width".into(), serde_json::json!(width));
            data.insert("slide_height".into(), serde_json::json!(height));
            data.insert("device_kind".into(), serde_json::json!(dev.kind));
            data.insert("screen_title".into(), serde_json::json!(screen_title));
            data.insert("last_seen".into(), serde_json::json!(last_seen));
            data.insert("battery".into(), serde_json::json!(battery));
            if zoom {
                zoomed = slide_svg;
            }
            data.insert("is_empty".into(), serde_json::json!(false));
            data.insert("slide_image".into(), serde_json::json!(data_uri));
            data.insert("device_name".into(), serde_json::json!(dev.name));
            data.insert("device_count".into(), serde_json::json!(devices.len()));
            data.insert(
                "slide_position".into(),
                serde_json::json!(slide_index.min(devices.len() - 1) + 1),
            );
        }
        None => {
            data.insert("is_empty".into(), serde_json::json!(true));
            data.insert("slide_image".into(), serde_json::json!(""));
            data.insert("device_name".into(), serde_json::json!(""));
            data.insert("device_count".into(), serde_json::json!(0));
            data.insert("slide_position".into(), serde_json::json!(0));
        }
    }

    // Tera-render the fleet template with the data (in-process, no Lua).
    let zoom_header = if zoomed.is_some() { "1" } else { "0" };
    let svg = match zoomed {
        Some(svg) => svg,
        None => state
            .content_pipeline
            .render_fleet_svg(&screen_ref, &serde_json::json!(data))
            .map_err(|e| ApiError::Internal(format!("fleet template render: {e}")))?,
    };

    let svg = svg.trim().to_string();
    if svg.is_empty() {
        return Err(ApiError::Internal("fleet render produced no SVG".into()));
    }
    // The fleet kiosk is a deck (one slide per online device): the page needs
    // the deck header to build its nav bar + auto-advance, and the live refresh
    // cadence to poll. `kiosk_deck_header` reports the online-device count
    // (dynamic) as the slide count.
    let auto_advance = state
        .config
        .load()
        .get_device_config(key)
        .and_then(|c| c.auto_advance);
    let deck_header = kiosk_deck_header(state, key, auto_advance).await;
    use axum::body::Bytes;
    Ok(Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "image/svg+xml")
        .header(header::CACHE_CONTROL, "no-store")
        .header("X-Byonk-Kiosk-Refresh", "1")
        .header("X-Byonk-Kiosk-Deck", deck_header)
        // A fleet roll-call's slide content is live (another device's current
        // screen, plus a dynamic online device list), so the kiosk page must
        // re-render even when the slide index has not changed — unlike a static
        // deck slide.
        .header("X-Byonk-Kiosk-Live", "1")
        .header("X-Byonk-Kiosk-Zoom", zoom_header)
        .header("X-Byonk-Kiosk-Ticker", ticker)
        .header("X-Byonk-Kiosk-PA", "0")
        .body(axum::body::Body::from(Bytes::from(svg)))
        .expect("static, well-formed response builder"))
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
    let device = crate::models::DeviceId::new(key);
    // A `fleet` deck's slide list is dynamic (one slide per online device), so
    // its count is the current online-device count — not a static `slides:`
    // list. Compute it from the same `online_devices` the fleet script uses, so
    // the nav bar's count and the roll-call's slides can never disagree.
    //
    // A `deck` (static slide list) uses the deck registry's count, as before.
    let (slide_index, slide_count) = match state.content_pipeline.device_screen_type(key) {
        Some(crate::models::ScreenType::Fleet) => {
            // The fleet count is the live online-device count (dynamic),
            // excluding the roll-call display's own key (a fleet kiosk doesn't
            // count itself). The deck registry's index is the roll-call's
            // current position (absent on the first poll → start at 0). A device
            // that went offline since the last navigation shrinks the deck, so
            // clamp the index into the live count.
            let count = crate::api::admin::read::online_device_count_excluding(state, key)
                .await
                .unwrap_or(0)
                .max(1);
            let idx = state.deck_registry.position(&device).await;
            (idx.min(count - 1), count)
        }
        _ => {
            let slides = match state.content_pipeline.device_deck_slides_by_key(key) {
                Some(slides) => slides,
                None => return "0".to_string(),
            };
            let st = state.deck_registry.get_or_init(&device, &slides).await;
            (st.slide_index, st.slide_count)
        }
    };
    // Auto-advance cadence: the device's `auto_advance` (seconds), 0 if unset.
    // Only a kiosk reads it; a physical device's poll never reaches this header.
    let auto = auto_advance.unwrap_or(0);
    format!("1/{slide_index}/{slide_count}/{auto}")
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
/// Encode a device's `ticker:` text for the `X-Byonk-Kiosk-Ticker` header.
/// Trimmed; empty/whitespace-only becomes an empty header. Base64 keeps
/// non-ASCII UTF-8 intact across HTTP header decoding (browsers decode headers
/// as ISO-8859-1), and the kiosk page decodes it back to UTF-8.
fn encode_ticker(ticker: Option<&str>) -> String {
    let raw = ticker.unwrap_or("").trim();
    if raw.is_empty() {
        String::new()
    } else {
        use base64::Engine as _;
        base64::engine::general_purpose::STANDARD.encode(raw.as_bytes())
    }
}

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
