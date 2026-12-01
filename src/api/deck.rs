//! Deck (presentation) navigation API.
//!
//! Endpoints:
//! - `POST /api/deck/next`      — advance to next slide
//! - `POST /api/deck/previous`  — go to previous slide
//! - `POST /api/deck/beginning` — jump to first slide
//! - `POST /api/deck/end`       — jump to last slide
//! - `GET  /api/deck/status`    — current slide index + count
//!
//! Auth: same as `/api/display` — `ID` header (device MAC) + `Access-Token`.

use axum::{
    extract::State,
    response::{IntoResponse, Json},
    routing::{get, post},
    Router,
};
use serde::Serialize;
use std::sync::Arc;

use crate::error::ApiError;
use crate::models::DeviceId;
use crate::server::AppState;
use crate::services::deck_state::{DeckRegistry, NavigateDir};

/// Build the deck router. The parent router injects the `AppState`.
pub fn deck_router() -> Router<AppState> {
    Router::new()
        .route("/next", post(handle_next))
        .route("/previous", post(handle_previous))
        .route("/beginning", post(handle_beginning))
        .route("/end", post(handle_end))
        .route("/status", get(handle_status))
}

#[derive(Debug, Serialize)]
struct DeckResponse {
    status: u16,
    slide_index: usize,
    slide_count: usize,
    slide_name: String,
}

/// Extract the device ID from the `ID` header (same as /api/display).
fn extract_device_id(headers: &axum::http::HeaderMap) -> Result<DeviceId, ApiError> {
    use crate::api::headers::HeaderMapExt;
    let mac = headers
        .require_str("ID")
        .map_err(|_| ApiError::MissingHeader("ID"))?;
    Ok(DeviceId::new(mac))
}

async fn navigate(
    state: AppState,
    headers: axum::http::HeaderMap,
    dir: NavigateDir,
) -> Result<impl IntoResponse, ApiError> {
    let device_id = extract_device_id(&headers)?;
    let registry: &DeckRegistry = &state.deck_registry;

    match registry.navigate(&device_id, dir).await {
        Some(st) => Ok(Json(DeckResponse {
            status: 0,
            slide_index: st.slide_index,
            slide_count: st.slide_count,
            slide_name: st.current_slide_name().unwrap_or("").to_string(),
        })),
        None => Err(ApiError::NotFound),
    }
}

async fn handle_next(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    navigate(state, headers, NavigateDir::Next).await
}

async fn handle_previous(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    navigate(state, headers, NavigateDir::Previous).await
}

async fn handle_beginning(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    navigate(state, headers, NavigateDir::Beginning).await
}

async fn handle_end(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    navigate(state, headers, NavigateDir::End).await
}

async fn handle_status(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    let device_id = extract_device_id(&headers)?;
    let registry: &DeckRegistry = &state.deck_registry;
    match registry.get(&device_id).await {
        Some(st) => Ok(Json(DeckResponse {
            status: 0,
            slide_index: st.slide_index,
            slide_count: st.slide_count,
            slide_name: st.current_slide_name().unwrap_or("").to_string(),
        })),
        None => Err(ApiError::NotFound),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_deck_response_serializes() {
        let resp = DeckResponse {
            status: 0,
            slide_index: 2,
            slide_count: 5,
            slide_name: "risks".into(),
        };
        let json = serde_json::to_string(&resp).unwrap();
        assert!(json.contains("\"slide_index\":2"));
        assert!(json.contains("\"slide_name\":\"risks\""));
    }
}
