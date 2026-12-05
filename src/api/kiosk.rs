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

/// Serve the kiosk viewer page for `/k/{token}`.
pub async fn handle_kiosk_page(Path(_token): Path<String>) -> Html<&'static str> {
    Html(include_str!("../../static/kiosk/kiosk.html"))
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
async fn render_kiosk_image(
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

    // Full-colour render (undithered), exactly the preview's `dither=off` path.
    let opts = crate::services::screen_store::RenderOpts {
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
        include_raw: true,
        include_svg: false,
        use_actual: Some(false), // full colour: never map to measured palette
        colors_actual: None,
        params: device_config.params.clone(),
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

    let screen_ref = device_config.screen.clone();
    let store = state.screen_store.clone();

    let (width, height) = (opts.width, opts.height);
    let rendered = tokio::task::spawn_blocking(move || store.render(&screen_ref, opts))
        .await
        .map_err(|e| ApiError::Internal(format!("kiosk render panicked: {e}")))?;

    let refresh_rate = rendered.refresh_rate.max(2); // floor: a kiosk must not hammer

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

    // Deck header so the page can build its bar without a second status call.
    let deck_header = {
        let is_deck = state
            .content_pipeline
            .device_deck_slides_by_key(key)
            .is_some();
        if is_deck {
            format!("1/{slide_index}/{}", slide_index.saturating_add(1))
        } else {
            "0".to_string()
        }
    };

    let response = Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "image/png")
        .header(header::CONTENT_LENGTH, png.len().to_string())
        .header(header::CACHE_CONTROL, "no-store")
        .header("X-Byonk-Kiosk-Refresh", refresh_rate.to_string())
        .header("X-Byonk-Kiosk-Deck", deck_header)
        .body(axum::body::Body::from(Bytes::from(png)))
        .map_err(|e| ApiError::Internal(format!("building kiosk response: {e}")))?;
    Ok(response)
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
