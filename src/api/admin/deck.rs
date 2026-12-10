//! Admin deck (presentation) navigation, under `/api/admin/devices/{key}/deck`.
//!
//! The device-facing deck API (`/api/deck/*`) is keyed by the device's own MAC
//! and `Access-Token`, so the Home Assistant add-on — which speaks `/api/admin/*`
//! with a bearer token and holds no device MAC — cannot reach it. These
//! endpoints are the admin-side counterpart: they are keyed by the config key
//! the admin API exposes (a MAC or a registration code) and gated by the same
//! `require_admin` token.
//!
//! A device's deck state lives in the per-device `DeckRegistry` (keyed by the
//! MAC the device polls with). The admin key and that MAC are the same string
//! for a MAC-keyed device and for a registration-code device alike —
//! `config.devices` is keyed by whatever the operator wrote, and the display
//! path's `get_device_config` / `get_device_config_for_code` lookups make the
//! two resolve to the same entry — so navigating by the admin key navigates
//! the same `DeckRegistry` slot the device poll path reads.

use axum::{
    extract::{Path, State},
    http::HeaderMap,
    Json,
};
use serde::{Deserialize, Serialize};

use crate::error::ApiError;
use crate::models::DeviceId;
use crate::server::AppState;
use crate::services::deck_state::NavigateDir;

use super::require_admin;

/// `GET /api/admin/devices/{key}/deck`
///
/// The device's current deck position. For a device whose screen is not a
/// deck, `is_deck` is `false` and the slide fields are absent — an ordinary
/// answer, not an error, so the add-on can probe any device to find out
/// whether it is a deck.
pub async fn deck_status(
    State(state): State<AppState>,
    Path(key): Path<String>,
    headers: HeaderMap,
) -> Result<Json<AdminDeckResponse>, ApiError> {
    require_admin(&state, &headers)?;
    Ok(Json(deck_status_core(&state, &key).await))
}

/// The device's deck position, without admin auth. Shared by the admin handler
/// and the dev router's `GET /dev/api/devices/{key}/deck`.
pub async fn deck_status_core(state: &AppState, key: &str) -> AdminDeckResponse {
    let slides = match state.content_pipeline.device_deck_slides_by_key(key) {
        Some(slides) => slides,
        None => {
            return AdminDeckResponse {
                is_deck: false,
                slide_index: None,
                slide_count: None,
                slide_name: None,
            }
        }
    };
    let device = DeviceId::new(key);
    let st = state.deck_registry.get_or_init(&device, &slides).await;
    AdminDeckResponse {
        is_deck: true,
        slide_index: Some(st.slide_index),
        slide_count: Some(st.slide_count),
        slide_name: st.current_slide_name().map(|s| s.to_string()),
    }
}

#[derive(Debug, Serialize)]
pub struct AdminDeckResponse {
    /// Whether the device's configured screen is a deck.
    pub is_deck: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slide_index: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slide_count: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slide_name: Option<String>,
}

/// `POST /api/admin/devices/{key}/deck` with `{"dir": "next"|"previous"|"beginning"|"end"}`.
///
/// Navigates the device's deck and answers with the new position, in the same
/// shape as [`deck_status`]. Navigating a non-deck device is a 404 — there is
/// no deck to navigate.
pub async fn deck_navigate(
    State(state): State<AppState>,
    Path(key): Path<String>,
    headers: HeaderMap,
    Json(body): Json<AdminDeckNavigateRequest>,
) -> Result<Json<AdminDeckResponse>, ApiError> {
    require_admin(&state, &headers)?;
    Ok(Json(deck_navigate_core(&state, &key, &body.dir).await?))
}

/// Navigate a device's deck, without admin auth. Shared by the admin handler
/// and the dev router's `POST /dev/api/devices/{key}/deck`.
pub async fn deck_navigate_core(
    state: &AppState,
    key: &str,
    dir: &str,
) -> Result<AdminDeckResponse, ApiError> {
    let dir = match dir {
        "next" => NavigateDir::Next,
        "previous" => NavigateDir::Previous,
        "beginning" => NavigateDir::Beginning,
        "end" => NavigateDir::End,
        other => {
            return Err(ApiError::BadRequest(format!(
                "dir must be one of next, previous, beginning, end (got {other})"
            )))
        }
    };

    // A `fleet` deck's slide list is dynamic (one slide per online device), so
    // its "slides" are a synthetic list of the current online count (the names
    // are meaningless — the fleet script fetches the real device per index).
    // A `deck` uses its static `slides:` list, as before. A static screen has
    // no deck → 404, as before.
    let (slides, is_fleet) = match state.content_pipeline.device_screen_type(key) {
        Some(crate::models::ScreenType::Fleet) => {
            // Exclude the roll-call display's own key (a fleet kiosk doesn't
            // navigate itself into its own roll-call).
            let count = crate::api::admin::read::online_device_count_excluding(state, key)
                .await
                .unwrap_or(0);
            let synthetic: Vec<String> = (0..count).map(|i| format!("dev{i}")).collect();
            (synthetic, true)
        }
        _ => {
            let slides = state
                .content_pipeline
                .device_deck_slides_by_key(key)
                .ok_or(ApiError::NotFound)?;
            (slides, false)
        }
    };

    // Ensure the device's deck state exists (slide 0) before navigating, so a
    // first navigation from the admin side behaves like the device's own first
    // poll: it starts at slide 0 and then moves.
    let device = DeviceId::new(key);
    state.deck_registry.get_or_init(&device, &slides).await;
    let Some(st) = state.deck_registry.navigate(&device, dir).await else {
        return Err(ApiError::NotFound);
    };
    Ok(AdminDeckResponse {
        is_deck: true,
        slide_index: Some(st.slide_index),
        slide_count: Some(st.slide_count),
        // A fleet deck's slide "name" is a synthetic index label (dev0, dev1,
        // …) — the roll-call shows the real device name from the render, not
        // from the deck state. Suppress it for fleet devices.
        slide_name: (!is_fleet)
            .then(|| st.current_slide_name().map(|s| s.to_string()))
            .flatten(),
    })
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AdminDeckNavigateRequest {
    pub dir: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_navigate_request_parses() {
        let r: AdminDeckNavigateRequest = serde_json::from_str(r#"{"dir":"next"}"#).unwrap();
        assert_eq!(r.dir, "next");
    }

    #[test]
    fn test_navigate_request_rejects_unknown_fields() {
        assert!(
            serde_json::from_str::<AdminDeckNavigateRequest>(r#"{"dir":"next","x":1}"#).is_err()
        );
    }

    #[test]
    fn test_response_omits_slide_fields_when_not_a_deck() {
        let json = serde_json::to_string(&AdminDeckResponse {
            is_deck: false,
            slide_index: None,
            slide_count: None,
            slide_name: None,
        })
        .unwrap();
        assert!(json.contains("\"is_deck\":false"));
        assert!(!json.contains("slide_index"));
    }
}
