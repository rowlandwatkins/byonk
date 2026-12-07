//! Mirror: a public, full-colour SVG view of a physical device's current
//! screen (and deck slide), keyed by device key rather than a kiosk token.
//!
//! Unlike a kiosk (which is its own virtual device with its own deck state),
//! a **mirror** tracks a *physical* device's deck position: if the operator
//! advances the TRMNL's deck (on the panel, from the Fleet pane, or from the
//! mirror page itself), the mirror updates. The mirror is the "alternative
//! view" for a deck on a TRMNL — the same slides, but in full-colour vector
//! SVG on a bigger screen.
//!
//! Routes (all public, no auth — the device key is the identifier, the same
//! model as the kiosk's token):
//!
//!   GET  /mirror/{key}         → the mirror viewer page (mirror.html)
//!   GET  /mirror/image/{key}   → the full-colour SVG render of the current
//!                                screen/slide (PNG fallback)
//!   GET  /mirror/{key}/deck    → the device's deck position (JSON)
//!   POST /mirror/{key}/deck    → navigate the device's deck
//!
//! The render path reuses `kiosk::render_kiosk_image` (the full-colour
//! SVG-first, PNG-fallback pipeline). The deck status and navigation reuse
//! `admin::deck::deck_status_core` / `deck_navigate_core` (the shared
//! no-auth helpers the dev API already uses).

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::Json;

use crate::error::ApiError;
use crate::server::AppState;

const MIRROR_HTML: &str = include_str!("../../static/mirror/mirror.html");

/// `GET /mirror/{key}`: serve the mirror viewer page.
pub async fn handle_mirror_page(
    State(state): State<AppState>,
    Path(key): Path<String>,
) -> Result<Response, ApiError> {
    let config = state.config.load_full();
    let device_config = config
        .get_device_config(&key)
        .ok_or(ApiError::NotFound)?;

    let title = device_config
        .name
        .clone()
        .unwrap_or_else(|| format!("Mirror · {key}"));

    // JSON-escape the key for safe embedding in a JS string literal. The page's
    // `encodeURIComponent` handles URL encoding when building the fetch URL.
    let js_key = serde_json::to_string(&key).unwrap();
    let html = MIRROR_HTML
        .replace("{{mirror_title}}", &title)
        .replace("{{mirror_key}}", &js_key);

    Ok(axum::http::Response::builder()
        .status(StatusCode::OK)
        .header(axum::http::header::CONTENT_TYPE, "text/html; charset=utf-8")
        .body(axum::body::Body::from(html))
        .unwrap())
}

/// `GET /mirror/image/{key}`: the full-colour render of the device's current
/// screen (with the current deck slide). Reuses the kiosk's render pipeline.
pub async fn handle_mirror_image(
    State(state): State<AppState>,
    Path(key): Path<String>,
) -> Result<Response, ApiError> {
    let config = state.config.load_full();
    let device_config = config
        .get_device_config(&key)
        .ok_or(ApiError::NotFound)?;
    crate::api::kiosk::render_kiosk_image(&state, &key, device_config, &config).await
}

/// `GET /mirror/{key}/deck`: the device's deck position (public).
pub async fn handle_mirror_deck_status(
    State(state): State<AppState>,
    Path(key): Path<String>,
) -> Result<Json<crate::api::admin::deck::AdminDeckResponse>, ApiError> {
    let config = state.config.load_full();
    if config.get_device_config(&key).is_none() {
        return Err(ApiError::NotFound);
    }
    Ok(Json(
        crate::api::admin::deck::deck_status_core(&state, &key).await,
    ))
}

/// `POST /mirror/{key}/deck`: navigate the device's deck (public).
#[derive(serde::Deserialize)]
pub struct DeckNavBody {
    pub dir: String,
}

pub async fn handle_mirror_deck_navigate(
    State(state): State<AppState>,
    Path(key): Path<String>,
    Json(body): Json<DeckNavBody>,
) -> Result<Json<crate::api::admin::deck::AdminDeckResponse>, ApiError> {
    let config = state.config.load_full();
    if config.get_device_config(&key).is_none() {
        return Err(ApiError::NotFound);
    }
    Ok(Json(
        crate::api::admin::deck::deck_navigate_core(&state, &key, &body.dir)
            .await?,
    ))
}
