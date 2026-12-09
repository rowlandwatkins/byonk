//! PA (Public Address) announcement admin endpoints.
//!
//! - `POST /api/admin/devices/{key}/pa` — trigger a PA announcement on one
//!   device
//! - `DELETE /api/admin/devices/{key}/pa` — clear a PA announcement on one
//!   device
//! - `POST /api/admin/pa/broadcast` — trigger a PA announcement on **every**
//!   device (fleet-wide)
//! - `DELETE /api/admin/pa/broadcast` — clear every PA announcement at once

use axum::extract::Path;
use axum::extract::State;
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

/// The response body for a PA broadcast.
#[derive(serde::Serialize)]
pub struct PaBroadcastResponse {
    /// The device keys the announcement was set on (the fleet list's keys).
    pub device_keys: Vec<String>,
    /// The number of devices the broadcast reached.
    pub count: usize,
    pub message: String,
    pub duration_secs: u64,
    pub started_at: chrono::DateTime<chrono::Utc>,
    pub end_time: chrono::DateTime<chrono::Utc>,
}

/// Broadcast a PA announcement to **every** device the Fleet list reports
/// (kiosks, physical TRMNLs, and pending devices alike).
///
/// The target set is derived by reusing `list_devices_core` — the exact same
/// enumeration the device-list endpoint uses — so a broadcast reaches precisely
/// the devices the operator sees in the Fleet pane. One `PaAnnouncement` is
/// created (so `started_at` and the expiry are identical across the fleet) and
/// written to every key under a single registry lock (`set_many`).
pub async fn handle_pa_broadcast(
    State(state): State<AppState>,
    Json(body): Json<PaRequest>,
) -> Result<Json<PaBroadcastResponse>, (StatusCode, String)> {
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

    // The devices to reach: every key the device list reports. Reuse the same
    // enumeration so a broadcast covers exactly what the operator sees.
    let devices = crate::api::admin::read::list_devices_core(&state)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    let device_keys: Vec<String> = devices.iter().map(|d| d.key.clone()).collect();

    if device_keys.is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            "no devices are configured; nothing to broadcast to".to_string(),
        ));
    }

    let announcement = PaAnnouncement::new(message.clone(), duration);
    state
        .pa_registry
        .set_many(&device_keys, announcement.clone())
        .await;

    Ok(Json(PaBroadcastResponse {
        count: device_keys.len(),
        device_keys,
        message,
        duration_secs: duration,
        started_at: announcement.started_at,
        end_time: announcement.end_time(),
    }))
}

/// Clear **every** active PA announcement at once (the fleet-wide version of
/// the per-device clear). Used after a broadcast to reset the whole fleet.
pub async fn handle_pa_broadcast_clear(
    State(state): State<AppState>,
) -> Result<StatusCode, (StatusCode, String)> {
    state.pa_registry.clear_all().await;
    Ok(StatusCode::NO_CONTENT)
}
