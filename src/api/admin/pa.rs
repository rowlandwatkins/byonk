//! PA (Public Address) announcement admin endpoints.
//!
//! - `POST /api/admin/devices/{key}/pa` — trigger a PA announcement
//! - `DELETE /api/admin/devices/{key}/pa` — clear a PA announcement

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use serde::Deserialize;

use crate::server::AppState;
use crate::services::pa_registry::PaAnnouncement;

/// The request body for triggering a PA announcement.
#[derive(Deserialize)]
pub struct PaRequest {
    /// The message text to display.
    pub message: String,
    /// How long the announcement lasts (seconds). Defaults to 10.
    #[serde(default = "default_duration")]
    pub duration: u64,
}

fn default_duration() -> u64 {
    10
}

/// The response body for a PA announcement.
#[derive(serde::Serialize)]
pub struct PaResponse {
    pub device_key: String,
    pub message: String,
    pub duration_secs: u64,
    pub started_at: chrono::DateTime<chrono::Utc>,
    pub end_time: chrono::DateTime<chrono::Utc>,
}

/// Trigger a PA announcement for a device.
pub async fn handle_pa_announce(
    State(state): State<AppState>,
    Path(key): Path<String>,
    Json(body): Json<PaRequest>,
) -> Result<Json<PaResponse>, (StatusCode, String)> {
    let message = body.message.trim().to_string();
    if message.is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            "message must not be empty".to_string(),
        ));
    }
    if message.len() > 200 {
        return Err((
            StatusCode::BAD_REQUEST,
            "message must be 200 characters or fewer".to_string(),
        ));
    }

    let duration = body.duration.clamp(1, 300); // 1s to 5min
    let announcement = PaAnnouncement::new(message.clone(), duration);
    state.pa_registry.set(&key, announcement.clone()).await;

    Ok(Json(PaResponse {
        device_key: key,
        message,
        duration_secs: duration,
        started_at: announcement.started_at,
        end_time: announcement.end_time(),
    }))
}

/// Clear a PA announcement for a device.
pub async fn handle_pa_clear(
    State(state): State<AppState>,
    Path(key): Path<String>,
) -> Result<StatusCode, (StatusCode, String)> {
    state.pa_registry.clear(&key).await;
    Ok(StatusCode::NO_CONTENT)
}
