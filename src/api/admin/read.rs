//! Admin read endpoints.

use axum::{extract::State, http::HeaderMap, Json};
use serde::Serialize;

use crate::error::ApiError;
use crate::models::compat::{compat_warning, engine_version};
use crate::models::config::{AppConfig, DITHER_ALGORITHMS, RESERVED_DEFAULT_KEY};
use crate::models::param_schema::ParamField;
use crate::models::screen_meta::ScreenType;
use crate::server::AppState;
use crate::services::git_fetch::PinKind;
use crate::services::screen_repo_status::{ScreenRepoState, ScreenRepoStatus};
use crate::services::DeviceRegistry;

use super::require_admin;

#[derive(Serialize)]
pub struct PendingDevice {
    pub mac: String,
    pub registration_code: String,
    pub model: String,
    pub firmware_version: String,
    pub last_seen: String,
}

pub async fn pending(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<PendingDevice>>, ApiError> {
    require_admin(&state, &headers)?;
    Ok(Json(pending_devices(&state).await?))
}

/// Devices the registry has seen that no `devices:` entry configures yet.
/// Shared by the admin `GET /api/admin/pending` and the dev UI's
/// `GET /dev/api/pending-devices`, so there is one place this is decided.
pub async fn pending_devices(state: &AppState) -> Result<Vec<PendingDevice>, ApiError> {
    let config = state.config.load();
    let mut out = Vec::new();
    for d in state.registry.list_all().await? {
        let mac = d.device_id.to_string();
        let code = d.api_key.registration_code();
        if config.is_device_registered(&mac, Some(&code)) {
            continue;
        }
        out.push(PendingDevice {
            mac,
            registration_code: code,
            model: d.model.to_string(),
            firmware_version: d.firmware_version.clone(),
            last_seen: d.last_seen.to_rfc3339(),
        });
    }
    Ok(out)
}

/// Build the non-secret config view: the raw config file with `admin.token`
/// and every screen repo's `token` stripped. Shared by the axum `GET
/// /api/admin/config` handler and the MCP `get_config` tool, so there is
/// exactly one place redaction can drift.
///
/// Returns `Err` (a human-readable message, not a raw error type) if the
/// config file cannot be read, parsed or re-serialized. Callers decide what
/// a failure means for their own surface: the axum handler turns it into a
/// 500, the MCP tool into a tool-level error result — neither silently
/// reports success on a real failure.
pub fn redacted_config(state: &AppState) -> Result<serde_json::Value, String> {
    let text = state
        .asset_loader
        .read_config_string()
        .map_err(|e| format!("read config: {e}"))?;
    let mut value: serde_yaml::Value =
        serde_yaml::from_str(&text).map_err(|e| format!("parse config: {e}"))?;

    // Strip admin.token from the response.
    if let Some(map) = value.as_mapping_mut() {
        if let Some(admin) = map
            .get_mut(serde_yaml::Value::from("admin"))
            .and_then(|a| a.as_mapping_mut())
        {
            admin.remove(serde_yaml::Value::from("token"));
        }
        // Strip screen repo tokens — `ScreenRepoRef.token` is documented as
        // "Secret token; redacted in read APIs".
        if let Some(screen_repos) = map
            .get_mut(serde_yaml::Value::from("screen_repos"))
            .and_then(|p| p.as_mapping_mut())
        {
            for (_, pkg) in screen_repos.iter_mut() {
                if let Some(pkg_map) = pkg.as_mapping_mut() {
                    pkg_map.remove(serde_yaml::Value::from("token"));
                }
            }
        }
    }

    serde_json::to_value(&value).map_err(|e| format!("to json: {e}"))
}

pub async fn get_config(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, ApiError> {
    require_admin(&state, &headers)?;
    redacted_config(&state)
        .map(Json)
        .map_err(ApiError::Internal)
}

#[derive(Serialize)]
pub struct AdminDevice {
    /// Config key (MAC or registration code) if configured, else the MAC.
    pub key: String,
    pub mac: String,
    pub registration_code: String,
    pub registered: bool,
    /// `true` for the reserved DEFAULT device (byonk-managed fallback, not a
    /// physical device). The integration presents it specially.
    pub reserved: bool,
    // telemetry (None when never seen)
    pub model: Option<String>,
    pub firmware_version: Option<String>,
    pub last_seen: Option<String>,
    /// Whether the server currently considers this device online.
    ///
    /// Computed once in [`list_devices_core`] from `last_seen` and `refresh`
    /// using the shared [`device_is_online`] rule; clients (the Fleet UI,
    /// roll-call and header counts) must read this rather than re-deriving
    /// their own threshold.
    pub online: bool,
    pub battery_voltage: Option<f32>,
    pub rssi: Option<i32>,
    // resolved active config (None when no mapping)
    pub screen: Option<String>,
    pub dither: Option<String>,
    pub panel: Option<String>,
    pub colors: Option<String>,
    pub params: serde_json::Value,
    pub refresh: Option<u32>,
    pub name: Option<String>,
    /// The device kind: `physical` (a TRMNL panel) or `kiosk` (a virtual
    /// display, a browser tab). `physical` when the device has no `kind:` set.
    pub kind: String,
    /// The kiosk device's bearer token (the last segment of its public
    /// `/k/{token}` URL). `None` for a physical device — only `kind: kiosk`
    /// devices carry a token. The Fleet card builds the kiosk URL and its QR
    /// from this.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
    /// Kiosk-only: the deck auto-advance cadence (seconds). `Some(n)` when the
    /// device is a kiosk with `auto_advance: n` set (its deck plays hands-free,
    /// advancing every n seconds and wrapping at the end). `None` for physical
    /// devices and for kiosks without `auto_advance` (the deck only moves on
    /// navigation). The Fleet card shows an "auto-advance" badge from this.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub auto_advance: Option<u32>,
    /// Kiosk-only: the scrolling ticker line shown at the bottom of the kiosk
    /// screen. `Some(text)` when the device is a kiosk with a non-empty
    /// `ticker:` set; `None` for physical devices and for kiosks without a
    /// ticker. The Fleet editor seeds its Ticker field from this.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ticker: Option<String>,
    /// The device's `final:` rung (owner vetoes that outrank the screen).
    /// Omitted when the device vetoes nothing the integration can read, so an
    /// empty or absent `final:` block looks the same to a client.
    #[serde(rename = "final", skip_serializing_if = "Option::is_none")]
    pub final_rung: Option<AdminFinal>,
    /// The device's last render error, if its most recent render failed
    /// (script error, missing template, panel error). `None` when the device
    /// is rendering cleanly (or has never rendered). The Fleet screen uses this
    /// to flag a broken device; it is in-memory server state, cleared on the
    /// device's next successful render.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_error: Option<String>,
    /// When the last render error was recorded (RFC3339). `None` alongside an
    /// absent `last_error`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_error_at: Option<String>,
    /// The active PA announcement message, if any. `None` when no PA is
    /// currently active for this device. The Fleet card shows a PA banner
    /// with this message and a "Clear PA" button.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pa_message: Option<String>,
    /// Seconds remaining on the active PA announcement. `None` when no PA is
    /// active. The Fleet card shows a countdown next to the PA banner.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pa_remaining_secs: Option<u64>,
}

/// The slice of the `final:` rung exposed on [`AdminDevice`].
///
/// Deliberately only `dither`: that is the one veto the Home Assistant
/// integration writes, so it must be able to read it back. Like the rest of
/// `AdminDevice` this is a read projection, not the full config.
#[derive(Serialize)]
pub struct AdminFinal {
    pub dither: String,
}

impl AdminFinal {
    fn from_device(dc: Option<&crate::models::DeviceConfig>) -> Option<Self> {
        dc.and_then(|c| c.device_final().dither)
            .map(|dither| Self { dither })
    }
}

pub async fn list_devices(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<AdminDevice>>, ApiError> {
    require_admin(&state, &headers)?;
    Ok(Json(list_devices_core(&state).await?))
}

/// The **online** devices (kiosks + physical panels), key-sorted. The fleet
/// deck's feed: its Lua script fetches this to learn the device list (one slide
/// per online device), and the kiosk deck header for a fleet device uses the
/// same function for the slide *count*. Admin auth required — the fleet script
/// carries a service token.
pub async fn list_online_devices(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<OnlineDevice>>, ApiError> {
    require_admin(&state, &headers)?;
    Ok(Json(online_devices(&state).await?))
}

/// The device list, without admin auth. Shared by the admin `GET
/// /api/admin/devices` handler (which gates with `require_admin` first) and the
/// dev router's `GET /dev/api/devices` (which is gated by `require_dev`), so
/// the two cannot drift. See `pending_devices` for the same split.
pub async fn list_devices_core(state: &AppState) -> Result<Vec<AdminDevice>, ApiError> {
    let config = state.config.load();
    let seen = state.registry.list_all().await?;
    // Per-device last render error, keyed by the device's MAC (the identifier
    // this list reports for any device that has checked in). Read once, looked
    // up per device below; cheap — an in-memory map on the 5 s list cadence.
    let render_errors = state.render_status.list().await;
    // Per-device last-seen (liveness), for config-only devices like kiosks that
    // have no registry entry. A kiosk's poll records this; it is the only
    // signal the Fleet pane has that a virtual display is alive.
    let seen_map = state.render_status.seen_list().await;
    // Per-device PA announcements (message + remaining seconds). Read once,
    // looked up per device below.
    let pa_map = state.pa_registry.list_active().await;

    let mut out: Vec<AdminDevice> = Vec::new();

    // 1) Every device the registry has seen, merged with its config mapping.
    for d in &seen {
        let mac = d.device_id.to_string();
        let code = d.api_key.registration_code();
        let dc = config
            .get_device_config(&mac)
            .or_else(|| config.get_device_config_for_code(&code));
        let registered = config.is_device_registered(&mac, Some(&code));
        let reserved = mac == RESERVED_DEFAULT_KEY;
        let (pa_message, pa_remaining_secs) = pa_map
            .get(&mac)
            .map(|(m, r)| (Some(m.clone()), Some(*r)))
            .unwrap_or_default();
        out.push(AdminDevice {
            key: mac.clone(),
            mac,
            registration_code: code,
            registered,
            reserved,
            model: Some(d.model.to_string()),
            firmware_version: Some(d.firmware_version.clone()),
            last_seen: Some(d.last_seen.to_rfc3339()),
            online: false,
            battery_voltage: d.battery_voltage,
            rssi: d.rssi,
            screen: dc.map(|c| c.screen.clone()),
            dither: dc.and_then(|c| c.dither.clone()),
            panel: dc.and_then(|c| c.panel.clone()),
            colors: dc.and_then(|c| c.colors.clone()),
            params: dc
                .map(|c| serde_json::to_value(&c.params).unwrap_or(serde_json::Value::Null))
                .unwrap_or(serde_json::Value::Null),
            refresh: dc.and_then(|c| c.refresh),
            name: dc.and_then(|c| c.name.clone()),
            kind: dc
                .map(|c| c.kind.as_str().to_string())
                .unwrap_or("physical".to_string()),
            token: dc.and_then(|c| c.token.clone()),
            auto_advance: dc.and_then(|c| c.auto_advance),
            ticker: dc
                .and_then(|c| c.ticker.clone())
                .filter(|t| !t.trim().is_empty()),
            final_rung: AdminFinal::from_device(dc),
            last_error: render_errors.get(&d.device_id).map(|s| s.error.clone()),
            last_error_at: render_errors.get(&d.device_id).map(|s| s.at.to_rfc3339()),
            pa_message,
            pa_remaining_secs,
        });
    }

    // 2) Configured devices that have NOT been seen yet (telemetry = None).
    //
    // `resolve_device_key` rather than a set of MACs: a device may be
    // configured under its registration code, and matching config keys against
    // MACs alone then fails to notice that pass 1 already listed it. The extra
    // row is not a cosmetic duplicate — it carries the registration code in its
    // `mac` field and an empty `registration_code`, so it reads as a separate
    // device that has never checked in, and admin actions taken from it address
    // an identifier the device is not known by.
    let covered: std::collections::HashSet<String> = seen
        .iter()
        .filter_map(|d| {
            config.resolve_device_key(
                &d.device_id.to_string(),
                Some(&d.api_key.registration_code()),
            )
        })
        .collect();
    for (key, dc) in &config.devices {
        if covered.contains(key) {
            continue;
        }
        let (pa_message, pa_remaining_secs) = pa_map
            .get(key)
            .map(|(m, r)| (Some(m.clone()), Some(*r)))
            .unwrap_or_default();
        out.push(AdminDevice {
            key: key.clone(),
            mac: key.clone(),
            registration_code: String::new(),
            registered: true,
            reserved: key == RESERVED_DEFAULT_KEY,
            model: None,
            firmware_version: None,
            // A config-only device (a kiosk) has no registry `last_seen`; fall
            // back to the liveness timestamp the kiosk poll records, if it has
            // polled since the byonk process started.
            last_seen: seen_map
                .get(&crate::models::DeviceId::new(key))
                .map(|t| t.to_rfc3339()),
            online: false,
            battery_voltage: None,
            rssi: None,
            screen: Some(dc.screen.clone()),
            dither: dc.dither.clone(),
            panel: dc.panel.clone(),
            colors: dc.colors.clone(),
            params: serde_json::to_value(&dc.params).unwrap_or(serde_json::Value::Null),
            refresh: dc.refresh,
            name: dc.name.clone(),
            kind: dc.kind.as_str().to_string(),
            token: dc.token.clone(),
            auto_advance: dc.auto_advance,
            ticker: dc.ticker.clone().filter(|t| !t.trim().is_empty()),
            final_rung: AdminFinal::from_device(Some(dc)),
            // Never rendered, so no render error to report.
            last_error: None,
            last_error_at: None,
            pa_message,
            pa_remaining_secs,
        });
    }

    // Deterministic order: sort by key (alphabetical). The config `devices`
    // map is a HashMap (no stable iteration order), so the config-only devices
    // (kiosks) would otherwise appear in an arbitrary hash order that can
    // change between polls — the Fleet cards would visibly reorder after a
    // PATCH. Sorting by key gives a stable, predictable order that never
    // changes on a device edit.
    out.sort_by(|a, b| a.key.cmp(&b.key));

    // Single source of truth for online/offline: compute the flag here (after
    // both passes so seen devices and config-only kiosks use the same rule)
    // and expose it on the admin device list. The Fleet UI and the fleet
    // roll-call both read this instead of maintaining their own heuristics.
    let now = chrono::Utc::now();
    for d in &mut out {
        d.online = device_is_online(d.last_seen.as_deref(), d.refresh, now);
    }

    Ok(out)
}

/// Fallback refresh interval (seconds) used for the online rule when a device
/// has no explicit `refresh` override (or `refresh: 0`, which means "unset").
///
/// 5 minutes × the 3× multiplier gives 15 minutes, matching the default
/// screen refresh cadence (900 s) so a normally-slow physical panel is not
/// marked offline between regular polls.
pub const ONLINE_REFRESH_FALLBACK_SECS: u32 = 300;

/// A device is online when its `last_seen` is within 3× its refresh interval
/// (falling back to [`ONLINE_REFRESH_FALLBACK_SECS`] when no positive
/// `refresh` is configured). A missing or invalid timestamp is offline.
pub fn device_is_online(
    last_seen: Option<&str>,
    refresh: Option<u32>,
    now: chrono::DateTime<chrono::Utc>,
) -> bool {
    let Some(seen) = last_seen else {
        return false;
    };
    let Ok(seen) = chrono::DateTime::parse_from_rfc3339(seen) else {
        return false;
    };
    let interval_secs = refresh
        .filter(|&secs| secs > 0)
        .unwrap_or(ONLINE_REFRESH_FALLBACK_SECS);
    let interval_ms = i64::from(interval_secs) * 1000;
    let elapsed_ms = now.timestamp_millis() - seen.timestamp_millis();
    elapsed_ms <= 3 * interval_ms
}

/// One online device, as the fleet deck reports it: the config key (what the
/// fleet script uses to fetch the device's current screen) and a display name
/// (the roll-call label). A minimal shape — the fleet slide only needs to show
/// "which device" and "its live screen", not the full `AdminDevice` telemetry.
#[derive(Debug, Clone, Serialize)]
pub struct OnlineDevice {
    pub key: String,
    pub name: String,
    /// `"kiosk"` or `"physical"` — the roll-call can badge the kind.
    pub kind: String,
    /// The rest is for the roll-call slide's detail line, not the endpoint.
    #[serde(skip)]
    pub screen: Option<String>,
    #[serde(skip)]
    pub last_seen: Option<String>,
    #[serde(skip)]
    pub battery_voltage: Option<f32>,
    #[serde(skip)]
    pub pa_active: bool,
}

/// The **online** devices (kiosks + physical panels), in key-sorted order.
///
/// This is the fleet deck's slide list: one slide per online device, each
/// showing that device's live current screen. "Online" is the server-side
/// `online` flag computed in [`list_devices_core`] via [`device_is_online`] —
/// a device with a `last_seen` within `3 × refresh_interval` (kiosks'
/// `last_seen` is the liveness timestamp their poll records; physical panels'
/// is the firmware's last check-in). A device with no `last_seen` (never seen)
/// is offline, not a slide.
///
/// Shared by two callers: the `GET /api/admin/devices/online` endpoint (the
/// fleet script fetches this to learn the device list) and the kiosk deck
/// header for a fleet device (it needs the *count* to build the nav bar +
/// auto-advance). Both call the same Rust function, so the definition of
/// "online" cannot drift between the roll-call's slides and the nav bar's
/// count.
/// The **online** device count, excluding one key (the roll-call display's
/// own key, so a fleet kiosk doesn't count itself in its own roll-call). The
/// kiosk deck header and deck navigation use this so their count matches the
/// roll-call's actual slide list (which excludes the display).
pub async fn online_device_count_excluding(
    state: &AppState,
    exclude_key: &str,
) -> Result<usize, ApiError> {
    Ok(online_devices(state)
        .await?
        .into_iter()
        .filter(|d| d.key != exclude_key)
        .count())
}

pub async fn online_devices(state: &AppState) -> Result<Vec<OnlineDevice>, ApiError> {
    let all = list_devices_core(state).await?;
    Ok(all
        .into_iter()
        .filter(|d| d.online)
        .map(|d| OnlineDevice {
            name: d.name.clone().unwrap_or_else(|| d.key.clone()),
            key: d.key,
            kind: d.kind,
            screen: d.screen,
            last_seen: d.last_seen,
            battery_voltage: d.battery_voltage,
            pa_active: d.pa_message.is_some(),
        })
        .collect())
}

#[derive(Serialize)]
pub struct ScreenInfo {
    pub r#ref: String,
    pub title: String,
    pub description: String,
    pub params: Vec<ParamField>,
    pub byonk: String,
    pub compat_warning: Option<String>,
    /// `"static"` or `"deck"` — lets the add-on know which screens are decks.
    #[serde(rename = "type")]
    pub screen_type: String,
    /// The deck's ordered slide names; empty for a static screen.
    pub slides: Vec<String>,
}

#[derive(Serialize)]
pub struct ScreenRepoScreens {
    pub handle: String,
    pub name: String,
    pub description: String,
    pub author: String,
    pub license: String,
    pub screens: Vec<ScreenInfo>,
}

#[derive(Serialize)]
pub struct PanelInfo {
    pub name: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub colors: String,
}

#[derive(Serialize)]
pub struct ScreensResponse {
    pub screen_repos: Vec<ScreenRepoScreens>,
    pub panels: Vec<PanelInfo>,
    pub dither_algorithms: Vec<String>,
}

/// One entry in the screen repo registry listing (`GET /screen-repos`).
#[derive(Serialize)]
pub struct ScreenRepoInfo {
    pub handle: String,
    pub repo: Option<String>,
    pub pin: Option<String>,
    /// `true` for the embedded builtin or any screen repo without a remote repo.
    pub builtin: bool,
    /// Whether an auth token is configured — the token itself is never serialized.
    pub token_set: bool,
    pub screen_count: usize,
    /// `ready` | `fetching` | `error` | `offline`. Never-fetched non-builtin
    /// handles report `error` — they are not currently serving.
    pub status: String,
    /// How `pin` was resolved (`sha`/`tag`/`branch`), or `embedded` for the
    /// builtin screen repo. `None` if never successfully fetched.
    pub pin_kind: Option<PinKind>,
    /// The commit sha the screen repo is currently pinned/fetched at.
    pub resolved_sha: Option<String>,
    /// RFC3339 timestamp of the last successful fetch.
    pub last_fetched: Option<String>,
    /// The last fetch error, if any.
    pub error: Option<String>,
}

pub async fn screens(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<ScreensResponse>, ApiError> {
    require_admin(&state, &headers)?;
    let config = state.config.load();

    // Group every resolved screen by its screen repo handle. The screen-repo-level
    // metadata (name/description/author/license) comes from that screen repo's
    // manifest, read off the first screen encountered for the handle.
    let engine = engine_version();
    let mut by_handle: std::collections::BTreeMap<String, ScreenRepoScreens> =
        std::collections::BTreeMap::new();

    for screen in state.screen_repo_manager.loader().list_all() {
        let entry = by_handle.entry(screen.handle.clone()).or_insert_with(|| {
            let m = screen.source.manifest();
            ScreenRepoScreens {
                handle: screen.handle.clone(),
                name: m.name.clone(),
                description: m.description.clone(),
                author: m.author.clone(),
                license: m.license.clone(),
                screens: Vec::new(),
            }
        });
        entry.screens.push(ScreenInfo {
            r#ref: format!("{}/{}", screen.handle, screen.path),
            title: screen.meta.title.clone(),
            description: screen.meta.description.clone(),
            params: screen.meta.params.fields.clone(),
            byonk: screen.meta.byonk.clone(),
            compat_warning: compat_warning(engine, &screen.meta.byonk),
            screen_type: if screen.meta.screen_type == ScreenType::Deck {
                "deck".to_string()
            } else {
                "static".to_string()
            },
            slides: screen.meta.slides.clone(),
        });
    }

    // Deterministic order: screens within each screen repo sorted by ref.
    let screen_repos: Vec<ScreenRepoScreens> = by_handle
        .into_values()
        .map(|mut p| {
            p.screens.sort_by(|a, b| a.r#ref.cmp(&b.r#ref));
            p
        })
        .collect();

    let panels = config
        .panels
        .iter()
        .map(|(name, p)| PanelInfo {
            name: name.clone(),
            width: p.width,
            height: p.height,
            colors: p.colors.clone(),
        })
        .collect();

    Ok(Json(ScreensResponse {
        screen_repos,
        panels,
        dither_algorithms: DITHER_ALGORITHMS.iter().map(|s| s.to_string()).collect(),
    }))
}

/// Build the `ScreenRepoInfo` for a single handle from the live config and its
/// fetch status (from `ScreenRepoManager::status_snapshot()`).
///
/// Shared by `screen_repos()` (the read listing) and the screen repo write handlers
/// (`add`/`patch`/`update`), so both surfaces stay in sync.
///
/// Status mapping:
/// - builtin: always `ready` / `pin_kind: embedded`, no sha/error/timestamp
///   (there is nothing to fetch).
/// - non-builtin with a status entry: `status` mirrors the entry's `state`
///   (defaulting to `"error"` if `state` is `None`); `pin_kind`/
///   `resolved_sha`/`error` copied through; `last_fetched` rendered RFC3339.
/// - non-builtin with no status entry (never fetched — e.g. right after
///   registration, before the first refresh has started): `status:
///   "fetching"`, all other fields `None`. The first fetch is always about
///   to run, and a client that sees `error` here would stop watching it.
pub(crate) fn build_screen_repo_info(
    config: &AppConfig,
    status: Option<&ScreenRepoStatus>,
    screen_count: usize,
    handle: String,
) -> ScreenRepoInfo {
    let pkg = config.screen_repos.get(&handle);
    let repo = pkg.and_then(|p| p.repo.clone());
    let builtin = handle == crate::services::screen_repo_loader::BUILTIN_HANDLE || repo.is_none();

    let (status_str, pin_kind, resolved_sha, last_fetched, error) = if builtin {
        (
            "ready".to_string(),
            Some(PinKind::Embedded),
            None,
            None,
            None,
        )
    } else {
        match status {
            Some(s) => {
                let state = s.state.unwrap_or(ScreenRepoState::Error);
                let status_str = match state {
                    ScreenRepoState::Ready => "ready",
                    ScreenRepoState::Fetching => "fetching",
                    ScreenRepoState::Error => "error",
                    ScreenRepoState::Offline => "offline",
                }
                .to_string();
                (
                    status_str,
                    s.pin_kind,
                    s.resolved_sha.clone(),
                    s.last_fetched.map(|dt| dt.to_rfc3339()),
                    s.error.clone(),
                )
            }
            None => ("fetching".to_string(), None, None, None, None),
        }
    };

    ScreenRepoInfo {
        repo,
        pin: pkg.and_then(|p| p.pin.clone()),
        builtin,
        token_set: pkg.map(|p| p.token.is_some()).unwrap_or(false),
        screen_count,
        status: status_str,
        pin_kind,
        resolved_sha,
        last_fetched,
        error,
        handle,
    }
}

/// List the registered screen repos. `byonk-builtin` is always present (it is
/// registered by the screen repo loader even without a `screen_repos:` config entry); any
/// additional entries come from `config.screen_repos`. The screen repo `token` is never
/// serialized — only whether one is set (`token_set`).
pub async fn screen_repos(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<ScreenRepoInfo>>, ApiError> {
    require_admin(&state, &headers)?;
    Ok(Json(screen_repos_core(&state).await?))
}

/// The screen-repo list, without admin auth. Shared by the admin handler and
/// the dev router's `GET /dev/api/screen-repos` (the Fleet screen's health
/// strip).
pub async fn screen_repos_core(state: &AppState) -> Result<Vec<ScreenRepoInfo>, ApiError> {
    let config = state.config.load();

    // Screen counts per handle, from the source of truth (the screen repo loader).
    let loader = state.screen_repo_manager.loader();
    let mut counts: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for screen in loader.list_all() {
        *counts.entry(screen.handle).or_insert(0) += 1;
    }

    // Union of loader-registered handles and configured screen repo handles, so the
    // always-registered builtin appears and config-only screen repos are not dropped.
    let mut handles: std::collections::BTreeSet<String> = loader.handles().into_iter().collect();
    handles.extend(config.screen_repos.keys().cloned());

    let statuses = state.screen_repo_manager.status_snapshot();
    let out = handles
        .into_iter()
        .map(|handle| {
            let count = counts.get(&handle).copied().unwrap_or(0);
            build_screen_repo_info(&config, statuses.get(&handle), count, handle)
        })
        .collect();

    Ok(out)
}

#[cfg(test)]
mod build_package_info_tests {
    use super::*;
    use crate::models::config::ScreenRepoRef;

    #[test]
    fn builtin_handle_is_always_ready_and_embedded() {
        let config = AppConfig::default();
        let info = build_screen_repo_info(
            &config,
            None,
            3,
            crate::services::screen_repo_loader::BUILTIN_HANDLE.to_string(),
        );
        assert!(info.builtin);
        assert_eq!(info.status, "ready");
        assert_eq!(info.pin_kind, Some(PinKind::Embedded));
        assert_eq!(info.resolved_sha, None);
        assert_eq!(info.last_fetched, None);
        assert_eq!(info.error, None);
    }

    #[test]
    fn non_builtin_with_error_status_reports_it() {
        let mut config = AppConfig::default();
        config.screen_repos.insert(
            "weather".to_string(),
            ScreenRepoRef {
                repo: Some("github.com/x/y".to_string()),
                path: None,
                pin: Some("main".to_string()),
                token: None,
            },
        );
        let status = ScreenRepoStatus {
            state: Some(ScreenRepoState::Error),
            resolved_sha: Some("deadbeef".to_string()),
            last_fetched: None,
            error: Some("network unreachable".to_string()),
            pin_kind: Some(PinKind::Branch),
        };
        let info = build_screen_repo_info(&config, Some(&status), 0, "weather".to_string());
        assert!(!info.builtin);
        assert_eq!(info.status, "error");
        assert_eq!(info.pin_kind, Some(PinKind::Branch));
        assert_eq!(info.resolved_sha, Some("deadbeef".to_string()));
        assert_eq!(info.error, Some("network unreachable".to_string()));
    }

    #[test]
    fn non_builtin_never_fetched_is_fetching_not_error() {
        let mut config = AppConfig::default();
        config.screen_repos.insert(
            "weather".to_string(),
            ScreenRepoRef {
                repo: Some("github.com/x/y".to_string()),
                path: None,
                pin: Some("main".to_string()),
                token: None,
            },
        );
        let info = build_screen_repo_info(&config, None, 0, "weather".to_string());
        assert!(!info.builtin);
        assert_eq!(info.status, "fetching");
        assert_eq!(info.pin_kind, None);
        assert_eq!(info.resolved_sha, None);
        assert_eq!(info.last_fetched, None);
        assert_eq!(info.error, None);
    }

    /// A `ScreenRepoRef` for a non-builtin handle, so `build_screen_repo_info`
    /// exercises the status-mapping branch rather than the builtin shortcut.
    fn config_with_weather() -> AppConfig {
        let mut config = AppConfig::default();
        config.screen_repos.insert(
            "weather".to_string(),
            ScreenRepoRef {
                repo: Some("github.com/x/y".to_string()),
                path: None,
                pin: Some("main".to_string()),
                token: None,
            },
        );
        config
    }

    #[test]
    fn entry_present_with_none_state_defaults_to_error() {
        // The docstring's "defaulting to error if state is None" path — an
        // entry exists but never reached a terminal state. Most likely to
        // regress silently, so pin it down.
        let config = config_with_weather();
        let status = ScreenRepoStatus {
            state: None,
            resolved_sha: Some("abc123".to_string()),
            last_fetched: None,
            error: None,
            pin_kind: Some(PinKind::Tag),
        };
        let info = build_screen_repo_info(&config, Some(&status), 0, "weather".to_string());
        assert_eq!(info.status, "error");
        // Other fields still copy through from the entry.
        assert_eq!(info.pin_kind, Some(PinKind::Tag));
        assert_eq!(info.resolved_sha, Some("abc123".to_string()));
    }

    #[test]
    fn state_serializes_to_snake_case_status_string() {
        let config = config_with_weather();
        for (state, expected) in [
            (ScreenRepoState::Ready, "ready"),
            (ScreenRepoState::Fetching, "fetching"),
            (ScreenRepoState::Offline, "offline"),
        ] {
            let status = ScreenRepoStatus {
                state: Some(state),
                ..Default::default()
            };
            let info = build_screen_repo_info(&config, Some(&status), 0, "weather".to_string());
            assert_eq!(info.status, expected, "state {state:?}");
        }
    }

    #[test]
    fn last_fetched_renders_as_rfc3339() {
        use chrono::{DateTime, Utc};

        let dt: DateTime<Utc> = DateTime::parse_from_rfc3339("2026-07-03T12:34:56+00:00")
            .unwrap()
            .with_timezone(&Utc);
        let config = config_with_weather();
        let status = ScreenRepoStatus {
            state: Some(ScreenRepoState::Ready),
            last_fetched: Some(dt),
            ..Default::default()
        };
        let info = build_screen_repo_info(&config, Some(&status), 0, "weather".to_string());

        let rendered = info.last_fetched.expect("last_fetched present");
        // Equals the canonical RFC3339 rendering...
        assert_eq!(rendered, dt.to_rfc3339());
        // ...and parses back to the same instant.
        let reparsed = DateTime::parse_from_rfc3339(&rendered)
            .unwrap()
            .with_timezone(&Utc);
        assert_eq!(reparsed, dt);
    }

    #[test]
    fn device_is_online_honours_refresh_and_fallback() {
        use chrono::{Duration, Utc};

        let now = Utc::now();
        let ago = |secs: i64| (now - Duration::seconds(secs)).to_rfc3339();

        // Explicit refresh: 3 × 5 s = 15 s window.
        assert!(device_is_online(Some(&ago(15)), Some(5), now));
        assert!(!device_is_online(Some(&ago(16)), Some(5), now));

        // Missing refresh (or refresh: 0) uses the 5 min fallback:
        // 3 × 300 s = 15 min.
        assert!(device_is_online(Some(&ago(14 * 60)), None, now));
        assert!(device_is_online(Some(&ago(14 * 60)), Some(0), now));
        assert!(!device_is_online(Some(&ago(16 * 60)), None, now));

        // Missing / invalid timestamps are offline.
        assert!(!device_is_online(None, Some(5), now));
        assert!(!device_is_online(Some("not-a-date"), Some(5), now));
    }
}
