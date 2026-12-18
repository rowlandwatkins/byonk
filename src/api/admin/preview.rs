//! `GET /api/admin/devices/{key}/preview` — what a device's panel currently
//! shows, as a PNG.
//!
//! This exists for the Home Assistant integration's device page, where a
//! camera entity displays it while you configure the device. That client
//! pulls a frame every few seconds for as long as somebody is looking, so
//! every request is answered from [`PreviewCache`] unless the render is
//! genuinely stale — see that module for the two rules that decide.
//!
//! The render itself goes through `ScreenStore::render` with the device's
//! params, identity and config layer supplied (`DevicePreview`), rather than
//! a second copy of `handle_display`'s resolution chain. `handle_display` is
//! built around firmware headers — `Colors`, `Board`, `Measured-Colors`,
//! `Width`/`Height` — which a preview request does not have and must not
//! invent; going through the authoring renderer with the device's own
//! configuration is both shorter and the only version that cannot drift out
//! of step with `/dev/render` and the MCP preview.

use axum::{
    body::Bytes,
    extract::{Path, Query, State},
    http::{header, HeaderMap, HeaderName, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

use super::require_admin;
use crate::api::display::{resolve_preview_dimensions, resolve_query_palette};
use crate::api::resolution::{header_value, Resolution, RESOLUTION_HEADER};
use crate::error::ApiError;
use crate::models::{config::DeviceConfig, Device, DisplaySpec, DitherTuningValues};
use crate::server::AppState;
use crate::services::screen_store::{DevicePreview, RenderOpts};
use crate::services::DeviceRegistry;

/// Names whether the response was rendered or re-served. Purely diagnostic —
/// it is what makes the cache observable from the outside, both in a test and
/// when staring at a live add-on wondering why a preview will not move.
static CACHE_HEADER: HeaderName = HeaderName::from_static("x-byonk-preview");

#[derive(Deserialize)]
pub struct PreviewQuery {
    /// Present in any form (`?force`, `?force=1`) means re-render regardless
    /// of the cache — the "Refresh preview" button, for when the screen's
    /// *data* moved although its configuration did not. Taken as a
    /// presence flag rather than a parsed bool so `?force=1` works;
    /// `serde_urlencoded` only accepts `true`/`false` for a real bool.
    force: Option<String>,
    /// `off`/`0`/`false`/`no` returns the screen *before* dithering: the
    /// full-colour rasterization of the SVG, with no palette restriction at
    /// all. What the screen would look like on a display that could show it.
    /// Absent or anything else keeps the dithered render, which is what the
    /// panel receives.
    dither: Option<String>,
    /// `off`/`0`/`false`/`no` draws the palette in its *spec* colours — the
    /// values byonk sends to the panel — instead of the measured colours a
    /// calibration says the panel really produces. Absent leaves the normal
    /// rule (measured when a calibration resolved, spec otherwise).
    ///
    /// Has no effect when `dither` is off: an undithered render has no
    /// palette to map.
    measured: Option<String>,
    /// Truthy (`?resolution`, `?resolution=1`) adds the `X-Byonk-Resolution`
    /// diagnostic to a response that rendered. Off by default: this is the
    /// Home Assistant camera frame, the path most likely to sit behind nginx
    /// or HA Ingress, and the header can approach nginx's 4 KiB
    /// `proxy_buffer_size` (see `c5fbde6a`). Only a caller that asks pays for
    /// it.
    resolution: Option<String>,
}

/// Read a query parameter as a flag. `None` means the caller did not say.
///
/// Deliberately not `serde`'s bool: these come from a URL a human or a Home
/// Assistant entity builds, where `0`, `off` and `no` are all natural ways to
/// say no and `serde_urlencoded` accepts none of them.
fn flag(value: Option<&String>) -> Option<bool> {
    let v = value?.to_ascii_lowercase();
    Some(!matches!(v.as_str(), "0" | "false" | "off" | "no"))
}

pub async fn device_preview(
    State(state): State<AppState>,
    Path(key): Path<String>,
    Query(query): Query<PreviewQuery>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    require_admin(&state, &headers)?;
    device_preview_core(&state, &key, &query).await
}

/// The fleet deck's feed: the device's **current screen** as the full-colour
/// SVG. A `type: fleet` screen's Lua script calls this (via `http_request`) for
/// each online device and embeds the returned SVG into the fleet slide. Admin
/// auth required (the script carries a service token).
///
/// `200 text/svg+xml` with the SVG body when the device renders; `404` when the
/// device has no configured screen; an empty `200` body (still `200`, so the
/// script treats "no SVG" as a placeholder, not an error) when the render
/// produced no vector output. The fleet script distinguishes "device renders"
/// (non-empty SVG) from "placeholder" (empty) and shows an offline card in
/// the latter case.
pub async fn device_current_screen_svg(
    State(state): State<AppState>,
    Path(key): Path<String>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    require_admin(&state, &headers)?;
    match crate::api::kiosk::render_device_current_svg(&state, &key).await? {
        Some(svg) => Ok(svg_response_bare(svg)),
        None => Ok(Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, "image/svg+xml")
            .header(header::CACHE_CONTROL, "no-store")
            .body(axum::body::Body::empty())
            .map_err(|e| ApiError::Internal(format!("building response: {e}")))?),
    }
}

/// A bare SVG response (no kiosk chrome headers) — the fleet deck embeds this
/// as content, it is not a kiosk page.
fn svg_response_bare(svg: String) -> Response {
    use axum::body::Bytes;
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "image/svg+xml")
        .header(header::CONTENT_LENGTH, svg.len().to_string())
        .header(header::CACHE_CONTROL, "no-store")
        .body(axum::body::Body::from(Bytes::from(svg)))
        .expect("static response builder cannot fail")
}

/// Render a device's current slide, without admin auth. Shared by the admin
/// handler and the dev router's `GET /dev/api/devices/{key}/preview`, which the
/// dev UI's Fleet screen uses for a live current-slide thumbnail.
pub async fn device_preview_core(
    state: &AppState,
    key: &str,
    query: &PreviewQuery,
) -> Result<Response, ApiError> {
    let config = state.config.load_full();

    // Registry identity. Absent for a configured device that has never
    // polled — that is a normal state (you can configure a device in Home
    // Assistant before it first checks in), not an error.
    let seen = state
        .registry
        .find_by_id(&crate::models::DeviceId::new(key))
        .await?;
    let registration_code = seen.as_ref().map(|d| d.api_key.registration_code());

    // Same two-step lookup `list_devices` does, so the key Home Assistant
    // holds resolves the same way here as in the listing it came from.
    let device_config = config
        .get_device_config(key)
        .or_else(|| {
            registration_code
                .as_deref()
                .and_then(|c| config.get_device_config_for_code(c))
        })
        // No device config means no configured screen, so there is nothing to
        // preview. An empty image would be indistinguishable from a screen
        // that renders blank.
        .ok_or(ApiError::NotFound)?;

    // A panel profile may state the geometry; otherwise the model's default
    // applies, exactly as it does for an authoring render.
    // The panel `/api/display` would pick: the device's `panel:`, else the
    // Board or Model of its last poll (the same sightings the dev render reads).
    let config_key = config.resolve_device_key(key, registration_code.as_deref());
    // The registry's model, the same lookup the dev render makes.
    let model = match &config_key {
        Some(k) => crate::api::display::registry_model(&state.registry, &config, k).await,
        None => "og".to_string(),
    };
    let sighting = match &config_key {
        Some(k) => state.dev_overrides.sightings.read().await.get(k).cloned(),
        None => None,
    };
    let panel_key =
        crate::api::display::device_panel_key(&config, device_config, sighting.as_ref());
    let panel = panel_key.as_deref().and_then(|name| config.get_panel(name));

    // View options. These change only how the preview is *drawn* — none of
    // them is written back to the device, so toggling one never alters what
    // the panel shows.
    let dithered = flag(query.dither.as_ref()).unwrap_or(true);
    let measured = flag(query.measured.as_ref()).unwrap_or(true);

    let mut opts = RenderOpts {
        model: model.clone(),
        width: panel.and_then(|p| p.width),
        height: panel.and_then(|p| p.height),
        panel: panel_key.clone(),
        params: device_config.params.clone(),
        device: Some(device_preview_for(device_config, key, seen.as_ref())),
        // Undithered means the pre-dither, full-colour PNG, which the
        // renderer produces alongside the normal one.
        include_raw: !dithered,
        // `None` keeps byonk's own rule (measured when calibrated); only the
        // explicit "no" is passed down, since an explicit `true` cannot
        // conjure a calibration that is not there.
        use_actual: (!measured).then_some(false),
        // Deliberately not set: a device's configured dither belongs in the
        // device-config layer above, not in this override slot, or it would
        // beat a screen that picks its own algorithm.
        ..RenderOpts::default()
    };

    // PA override: if the device has an active PA announcement, render the
    // PA screen instead of the device's normal screen. The PA screen receives
    // the message text as a parameter (same logic as kiosk.rs). Use the shared
    // candidate set so a PA filed under a MAC / config-key / registration-code
    // spelling reaches the preview too.
    let pa_candidates = crate::services::pa_registry::lookup_candidates(
        Some(key),
        config_key.as_deref(),
        registration_code.as_deref(),
    );
    let pa_announcement = state.pa_registry.get_by_candidates(&pa_candidates).await;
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
    opts.params = effective_params;
    let effective_screen = if pa_announcement.is_some() {
        "byonk-builtin/pa-announcement".to_string()
    } else {
        device_config.screen.clone()
    };

    // A deck device's current slide position is part of what the preview
    // shows: navigating to a new slide must be a cache miss (a new slide is a
    // new image) AND the render must produce that slide (not slide 0). Look up
    // the deck state and fold the slide index into both the render opts and
    // the fingerprint. A non-deck device has no deck state, so the index is 0
    // and both are unchanged from before this fix.
    let deck_slide_index = state
        .deck_registry
        .get(&crate::models::DeviceId::new(key))
        .await
        .map(|st| st.slide_index)
        .unwrap_or(0);
    opts.slide_index = deck_slide_index;

    let pa_for_fp = pa_announcement.as_ref().map(|p| p.message.as_str());
    let fingerprint = fingerprint(device_config, &model, &opts, deck_slide_index, pa_for_fp);
    // The view options select between different images of the same
    // configuration, so they belong in the cache *key*, not the fingerprint.
    // Folding them into the fingerprint would leave one slot per device, and
    // flipping a toggle back and forth would re-render every time.
    let cache_key = format!("{key}#{}{}", u8::from(dithered), u8::from(measured));
    let forced = query.force.is_some();
    let now = chrono::Utc::now();

    if !forced {
        if let Some(png) = state.preview_cache.get(&cache_key, &fingerprint, now) {
            return Ok(png_response(png, "hit", None));
        }
    }

    let screen_ref = effective_screen.clone();
    let (width, height) = (opts.width, opts.height);
    let store = state.screen_store.clone();
    let pipeline = state.content_pipeline.clone();

    // Rendering is CPU-bound and synchronous (Lua, rasterizing, dithering):
    // off the async runtime, or one preview stalls every device poll.
    let rendered = tokio::task::spawn_blocking(move || {
        let result = store.render(&screen_ref, opts);
        if result.error.is_none() {
            // `raw_png` is `None` only if the undithered rasterization itself
            // failed, which `ScreenStore::render` swallows — fall through to
            // the error image rather than serve nothing.
            let chosen = if dithered {
                Some(result.png)
            } else {
                result.raw_png
            };
            if let Some(png) = chosen.filter(|p| !p.is_empty()) {
                return (png, result.refresh_rate, result.resolution);
            }
        }
        let message = match result.error.as_ref() {
            Some(e) => e.message.clone(),
            None => "undithered preview could not be rendered".to_string(),
        };
        // A failed render still owes the device page an image: the error the
        // panel itself would display. A broken-image icon would say only
        // that something went wrong, not what.
        let svg = pipeline.render_error_svg(&message);
        let (w, h) = resolve_preview_dimensions(&model, width, height, (None, None));
        let spec = DisplaySpec::from_dimensions(w, h).unwrap_or(DisplaySpec::OG);
        let palette = resolve_query_palette(&model, None);
        let png = pipeline
            .render_png_from_svg(
                &svg, spec, &palette, None, false, None, None, None, &mut None,
            )
            .unwrap_or_default();
        // Refresh rate 0: the cache floors it, so a broken screen is retried
        // on a short cycle rather than pinned for the screen's own interval.
        // The error image is not the screen's render, so it carries no
        // resolution to report.
        (png, 0, None)
    })
    .await
    .map_err(|e| ApiError::Internal(format!("preview render panicked: {e}")))?;

    let (png, refresh_rate, resolution) = rendered;
    if png.is_empty() {
        return Err(ApiError::Internal("preview produced no image".to_string()));
    }

    state
        .preview_cache
        .store(&cache_key, &fingerprint, png.clone(), refresh_rate, now);

    let report = resolution.filter(|_| flag(query.resolution.as_ref()).unwrap_or(false));
    Ok(png_response(png, "miss", report.as_ref()))
}

/// Build the preview's device identity and its cascade rungs.
///
/// Named rather than inlined so a field added to `DevicePreview` has one
/// place to be added and one place to be tested. The admin preview must
/// render the same image `/api/display` would for the same device; a rung
/// missing here is a preview that quietly disagrees with the glass.
fn device_preview_for(
    device_config: &DeviceConfig,
    key: &str,
    seen: Option<&Device>,
) -> DevicePreview {
    DevicePreview {
        mac: key.to_string(),
        firmware_version: seen.map(|d| d.firmware_version.clone()),
        battery_voltage: seen.and_then(|d| d.battery_voltage),
        rssi: seen.and_then(|d| d.rssi),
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
    }
}

/// Hash everything the render depends on that this handler can see.
///
/// It cannot see the screen's *source*, so editing a screen's files does not
/// invalidate a preview — the TTL bounds how long that can be wrong, and the
/// refresh button ends it immediately.
///
/// Params are hashed through a `BTreeMap`: `DeviceConfig::params` is a
/// `HashMap`, whose iteration order varies per process, and a fingerprint
/// that varies per process is a cache that never hits.
fn fingerprint(
    device_config: &DeviceConfig,
    model: &str,
    opts: &RenderOpts,
    deck_slide_index: usize,
    pa_message: Option<&str>,
) -> String {
    let params: BTreeMap<_, _> = opts.params.iter().collect();
    let params_yaml = serde_yaml::to_string(&params).unwrap_or_default();

    let mut hasher = Sha256::new();
    // Use the effective screen (PA override or the device's configured screen):
    // `opts.params` already carries the PA message if active, so a PA
    // start/end changes both the screen hash and the params hash, guaranteeing
    // a cache miss.
    let effective_screen = match pa_message {
        Some(_) => "byonk-builtin/pa-announcement".to_string(),
        None => device_config.screen.clone(),
    };
    hasher.update(effective_screen.as_bytes());
    hasher.update([0]);
    hasher.update(params_yaml.as_bytes());
    hasher.update([0]);
    hasher.update(model.as_bytes());
    hasher.update([0]);
    hasher.update(format!("{:?}x{:?}", opts.width, opts.height).as_bytes());
    hasher.update([0]);
    // `opts.panel` is the *resolved* panel key (explicit `panel:` or the
    // sighted Board/Model), so a new sighting is a new fingerprint.
    hasher.update(format!("{:?}", opts.panel).as_bytes());
    hasher.update([0]);
    hasher.update(format!("{:?}", device_config.colors).as_bytes());
    hasher.update([0]);
    hasher.update(format!("{:?}", device_config.dither).as_bytes());
    hasher.update([0]);
    hasher.update(format!("{:?}", device_config.refresh).as_bytes());
    hasher.update([0]);
    hasher.update(
        format!(
            "{:?}/{:?}/{:?}/{:?}/{:?}",
            device_config.max_error,
            device_config.noise_scale,
            device_config.chroma_clamp,
            device_config.strength,
            device_config.gamut,
        )
        .as_bytes(),
    );
    hasher.update([0]);
    hasher.update(format!("{:?}", device_config.colors_actual).as_bytes());
    hasher.update([0]);
    // The whole final rung, not a field list: a field added to CascadeValues
    // is then covered automatically. The derived Debug form distinguishes
    // every field, which is all the cache needs -- it is a change detector,
    // not a stable identifier.
    hasher.update(format!("{:?}", device_config.final_rung).as_bytes());
    hasher.update([0]);
    // A deck's current slide: navigating to a new slide changes the image, so
    // it must be a cache miss. Non-deck devices always have index 0, so this
    // is a no-op for them.
    hasher.update(deck_slide_index.to_string().as_bytes());
    hex::encode(hasher.finalize())
}

/// `resolution` is the cascade report of the render that produced these
/// bytes, and is `Some` only when this response rendered (`X-Byonk-Preview:
/// miss`) AND the caller asked for it with `?resolution`: a cache hit
/// re-serves bytes without resolving anything, and the error image resolves
/// nothing at all. The header is the same diagnostic
/// `/dev/api/render` answers with, so the preview a device page shows can be
/// checked against the glass without guessing which rung won.
fn png_response(
    png: Vec<u8>,
    cache_state: &'static str,
    resolution: Option<&Resolution>,
) -> Response {
    let mut response = (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "image/png".to_string()),
            (header::CONTENT_LENGTH, png.len().to_string()),
            // The bytes are only valid until the next render; a browser or
            // proxy holding on to a frame would outlive it.
            (header::CACHE_CONTROL, "no-store".to_string()),
            (CACHE_HEADER.clone(), cache_state.to_string()),
        ],
        Bytes::from(png),
    )
        .into_response();
    if let Some(report) = resolution {
        // Same emitter semantics as `/dev/api/render`: `header_value` escapes
        // every non-ASCII character, so the value is always a legal header.
        response.headers_mut().insert(
            HeaderName::from_static(RESOLUTION_HEADER),
            HeaderValue::from_str(&header_value(report))
                .expect("header_value yields printable ASCII"),
        );
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::DeviceId;

    fn dc(yaml: &str) -> DeviceConfig {
        serde_yaml::from_str(yaml).expect("device config parses")
    }

    /// `fingerprint` is the preview cache's only idea of "has anything
    /// changed". A `final:` edit it cannot see serves a stale image until the
    /// TTL.
    #[test]
    fn fingerprint_changes_when_only_the_final_rung_changes() {
        let base = dc("screen: local/hello");
        let vetoed = dc("screen: local/hello\nfinal:\n  dither: atkinson\n");
        let opts = RenderOpts::default();
        assert_ne!(
            fingerprint(&base, "og", &opts, 0, None),
            fingerprint(&vetoed, "og", &opts, 0, None),
            "a final: change must invalidate the cached preview"
        );
    }

    #[test]
    fn fingerprint_changes_when_only_device_colors_actual_changes() {
        let a = dc("screen: local/hello");
        let b = dc("screen: local/hello\ncolors_actual: '#1C5240,#FFFFFF'\n");
        let opts = RenderOpts::default();
        assert_ne!(
            fingerprint(&a, "og", &opts, 0, None),
            fingerprint(&b, "og", &opts, 0, None)
        );
    }

    /// Two different `final:` blocks must not collide.
    #[test]
    fn fingerprint_distinguishes_two_different_final_rungs() {
        let a = dc("screen: local/hello\nfinal:\n  dither: atkinson\n");
        let b = dc("screen: local/hello\nfinal:\n  dither: stucki\n");
        let opts = RenderOpts::default();
        assert_ne!(
            fingerprint(&a, "og", &opts, 0, None),
            fingerprint(&b, "og", &opts, 0, None)
        );
    }

    #[test]
    fn fingerprint_changes_when_only_final_rung_gamut_changes() {
        let base = dc("screen: local/hello\nfinal:\n  gamut:\n    knee: 0.41\n    amount: 0.42\n    max_compression: 0.43\n");
        let changed = dc("screen: local/hello\nfinal:\n  gamut:\n    knee: 0.51\n    amount: 0.52\n    max_compression: 0.53\n");
        let opts = RenderOpts::default();
        assert_ne!(
            fingerprint(&base, "og", &opts, 0, None),
            fingerprint(&changed, "og", &opts, 0, None),
            "changing gamut inside final: must invalidate the cached preview"
        );
    }

    /// A deck device's current slide position must be part of the fingerprint:
    /// navigating to a new slide is a new image, so it must be a cache miss.
    #[test]
    fn fingerprint_changes_when_the_deck_slide_index_changes() {
        let cfg = dc("screen: local/hello");
        let opts = RenderOpts::default();
        assert_ne!(
            fingerprint(&cfg, "og", &opts, 0, None),
            fingerprint(&cfg, "og", &opts, 3, None),
            "navigating to a different deck slide must invalidate the cached preview"
        );
    }

    /// Every field gets a distinct value, so swapping any pair fails.
    #[test]
    fn device_preview_for_assigns_each_field_from_its_own_source() {
        let cfg = dc("screen: local/hello
colors: '#000003,#FFFFFC'
colors_actual: '#060606,#F9F9F9'
dither: atkinson
max_error: 0.71
noise_scale: 0.72
chroma_clamp: 0.73
strength: 0.74
gamut:
  knee: 0.81
  amount: 0.82
  max_compression: 0.83
refresh: 777
final:
  colors: '#000004,#FFFFFB'
  colors_actual: '#050505,#FAFAFA'
  dither: stucki
  max_error: 0.51
  noise_scale: 0.52
  chroma_clamp: 0.53
  strength: 0.54
  gamut:
    knee: 0.41
    amount: 0.42
    max_compression: 0.43
  refresh: 1800
");
        let mut seen = Device::new(
            DeviceId::new("AA:BB:CC:DD:EE:FF"),
            "og".into(),
            "1.2.3".into(),
        );
        seen.battery_voltage = Some(3.9);
        seen.rssi = Some(-61);

        let p = device_preview_for(&cfg, "key-1", Some(&seen));
        assert_eq!(p.mac, "key-1");
        assert_eq!(p.firmware_version.as_deref(), Some("1.2.3"));
        assert_eq!(p.battery_voltage, Some(3.9));
        assert_eq!(p.rssi, Some(-61));
        // Base rung.
        assert_eq!(p.colors.as_deref(), Some("#000003,#FFFFFC"));
        assert_eq!(p.colors_actual.as_deref(), Some("#060606,#F9F9F9"));
        assert_eq!(p.dither.as_deref(), Some("atkinson"));
        assert_eq!(p.tuning.max_error, Some(0.71));
        assert_eq!(p.tuning.noise_scale, Some(0.72));
        assert_eq!(p.tuning.chroma_clamp, Some(0.73));
        assert_eq!(p.tuning.strength, Some(0.74));
        assert_eq!(p.tuning.gamut.knee, Some(0.81));
        assert_eq!(p.tuning.gamut.amount, Some(0.82));
        assert_eq!(p.tuning.gamut.max_compression, Some(0.83));
        assert_eq!(p.refresh, Some(777));
        // Final rung: its own values, none of the base ones.
        let f = &p.final_rung;
        assert_eq!(f.colors.as_deref(), Some("#000004,#FFFFFB"));
        assert_eq!(f.colors_actual.as_deref(), Some("#050505,#FAFAFA"));
        assert_eq!(f.dither.as_deref(), Some("stucki"));
        assert_eq!(f.max_error, Some(0.51));
        assert_eq!(f.noise_scale, Some(0.52));
        assert_eq!(f.chroma_clamp, Some(0.53));
        assert_eq!(f.strength, Some(0.54));
        assert_eq!(f.gamut.knee, Some(0.41));
        assert_eq!(f.gamut.amount, Some(0.42));
        assert_eq!(f.gamut.max_compression, Some(0.43));
        assert_eq!(f.refresh, Some(1800));

        // No sighting, no `final:` block: identity empty, final rung empty.
        let bare = device_preview_for(&dc("screen: local/hello"), "k", None);
        assert_eq!(bare.firmware_version, None);
        assert_eq!(
            bare.final_rung,
            crate::models::config::CascadeValues::default()
        );
    }
}
