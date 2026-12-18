//! Kiosk / virtual display (Phase 1).
//!
//! A virtual device is a browser tab driven by a self-contained tokenized
//! public URL (`/k/{token}`). These tests cover the backend end to end:
//!
//! - token → device resolution: a `kind: kiosk` device's `token` resolves; a
//!   physical device's key (no token) is a 404; an unknown token is a 404;
//! - the page route serves the kiosk viewer HTML;
//! - the image endpoint returns a full-colour PNG with the `X-Byonk-Kiosk-Refresh`
//!   header;
//! - deck navigation via the token advances the same deck state the Fleet pane
//!   uses (so a kiosk and the Fleet pane stay in lockstep);
//! - a broken kiosk screen records per-device render status, so the Fleet pane
//!   flags it like a broken physical device.

mod common;

use axum::http::StatusCode;
use byonk::assets::AssetLoader;
use byonk::models::{AppConfig, DeviceId};
use byonk::server::{create_app_state_with_config, AppState};
use common::TestApp;
use std::sync::Arc;

const AUTH: (&str, &str) = ("Authorization", "Bearer secret");

/// Read the `X-Byonk-Kiosk-Ticker` header from a response and decode it back
/// from base64 to the original ticker text (the server base64-encodes it so the
/// value survives the browser's ISO-8859-1 header decoding). Returns `None`
/// when the header is absent and `Some("")` when present but empty.
fn decoded_ticker_header(resp: &common::app::TestResponse) -> Option<String> {
    use base64::Engine as _;
    let raw = resp
        .headers
        .get("X-Byonk-Kiosk-Ticker")
        .and_then(|v| v.to_str().ok())?;
    if raw.is_empty() {
        return Some(String::new());
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(raw.as_bytes())
        .expect("ticker header is valid base64");
    Some(String::from_utf8(bytes).expect("ticker header decodes to UTF-8"))
}

/// Build an app with a `hello` screen, a physical device on it, and a kiosk
/// device (`kiosk-livingroom`, token `livingroom-token`) also on it. `dir` must
/// outlive the app.
fn app_with_kiosk(dir: &std::path::Path) -> (TestApp, AppState) {
    let screens_dir = dir.join("screens");
    std::fs::create_dir_all(screens_dir.join("hello")).expect("create hello dir");
    std::fs::create_dir_all(screens_dir.join("boom")).expect("create boom dir");
    std::fs::write(
        screens_dir.join("byonk-screens.yaml"),
        "name: t\ndescription: d\nauthor: a\nlicense: MIT\n",
    )
    .unwrap();
    std::fs::write(
        screens_dir.join("hello").join("meta.yaml"),
        "title: Hello\ndescription: d\nbyonk: \"0.20\"\n",
    )
    .unwrap();
    std::fs::write(
        screens_dir.join("hello").join("script.lua"),
        "return { data = { hello = \"world\" } }\n",
    )
    .unwrap();
    std::fs::write(
        screens_dir.join("hello").join("screen.svg"),
        r###"<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="768"><rect width="1024" height="768" fill="#2060d0"/></svg>"###,
    )
    .unwrap();
    // An erroring screen (for the render-status test).
    std::fs::write(
        screens_dir.join("boom").join("meta.yaml"),
        "title: Boom\ndescription: d\nbyonk: \"0.20\"\n",
    )
    .unwrap();
    std::fs::write(
        screens_dir.join("boom").join("script.lua"),
        "error(\"boom\")\n",
    )
    .unwrap();
    std::fs::write(
        screens_dir.join("boom").join("screen.svg"),
        r###"<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="768"><rect width="1024" height="768" fill="#f00"/></svg>"###,
    )
    .unwrap();

    let config_path = dir.join("config.yaml");
    std::fs::write(
        &config_path,
        "admin:\n  token: secret\ndevice_id: 00000000-0000-0000-0000-000000000001\ndevices:\n  AA:BB:CC:DD:EE:FF:\n    screen: local/hello\n  kiosk-livingroom:\n    kind: kiosk\n    token: livingroom-token\n    screen: local/hello\n    ticker: \"Breaking: the test ticker is on\"\n  kiosk-broken:\n    kind: kiosk\n    token: broken-token\n    screen: local/boom\n",
    )
    .unwrap();

    let asset_loader = Arc::new(AssetLoader::new(Some(screens_dir), None, Some(config_path)));
    asset_loader
        .seed_if_configured()
        .expect("seed local manifest");
    let config = AppConfig::load_from_assets(&asset_loader).expect("load config");
    let state = create_app_state_with_config(asset_loader, config).expect("create state");
    let app = TestApp::from_state(state.clone());
    (app, state)
}

/// A two-slide deck for the kiosk, in the repo layout (meta + script + slides/).
fn app_with_kiosk_deck(dir: &std::path::Path) -> (TestApp, AppState) {
    let screens_dir = dir.join("screens");
    let slides = screens_dir.join("deck").join("slides");
    std::fs::create_dir_all(&slides).expect("create slides dir");
    std::fs::write(
        screens_dir.join("byonk-screens.yaml"),
        "name: t\ndescription: d\nauthor: a\nlicense: MIT\n",
    )
    .unwrap();
    std::fs::write(
        screens_dir.join("deck").join("meta.yaml"),
        "title: Deck\ndescription: d\nbyonk: \"0.20\"\ntype: deck\nslides:\n  - one\n  - two\n",
    )
    .unwrap();
    std::fs::write(
        screens_dir.join("deck").join("script.lua"),
        "return { data = { s = params.slide } }\n",
    )
    .unwrap();
    for s in ["one", "two"] {
        std::fs::write(
            slides.join(format!("{s}.svg")),
            r###"<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="768"><rect width="1024" height="768" fill="#000"/></svg>"###,
        )
        .unwrap();
    }

    let config_path = dir.join("config.yaml");
    std::fs::write(
        &config_path,
        "admin:\n  token: secret\ndevice_id: 00000000-0000-0000-0000-000000000001\ndevices:\n  kiosk-tv:\n    kind: kiosk\n    token: tv-token\n    screen: local/deck\n",
    )
    .unwrap();

    let asset_loader = Arc::new(AssetLoader::new(Some(screens_dir), None, Some(config_path)));
    asset_loader
        .seed_if_configured()
        .expect("seed local manifest");
    let config = AppConfig::load_from_assets(&asset_loader).expect("load config");
    let state = create_app_state_with_config(asset_loader, config).expect("create state");
    let app = TestApp::from_state(state.clone());
    (app, state)
}

/// The page route serves the kiosk viewer HTML for the token.
#[tokio::test]
async fn the_page_route_serves_the_kiosk_viewer_html() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (app, _state) = app_with_kiosk(dir.path());

    let resp = app.get("/k/livingroom-token").await;
    common::assert_ok(&resp);
    let html = resp.text();
    assert!(html.contains("Byonk Kiosk"), "page title is served");
    assert!(
        html.contains("/k/image/"),
        "page pulls the image from the kiosk image route"
    );
    assert!(
        html.contains("X-Byonk-Kiosk-Live"),
        "page understands the live-deck header (fleet roll-call refresh)"
    );
}

/// The image endpoint returns a full-colour PNG with the refresh header, and a
/// full-colour **SVG** (vector, crisp at any size) with the live 1 s refresh
/// header, and a 404 for an unknown token. The SVG is the kiosk's primary
/// path: a clock or dashboard ticks smoothly because the browser re-polls
/// every second and rasterizes the SVG itself (the server never pays for a
/// full raster on a live kiosk).
#[tokio::test]
async fn the_image_endpoint_returns_the_svg_with_live_refresh() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (app, _state) = app_with_kiosk(dir.path());

    let resp = app.get("/k/image/livingroom-token").await;
    common::assert_ok(&resp);
    assert!(
        resp.is_svg(),
        "the kiosk image is the full-colour SVG (vector), not a dithered PNG; got content-type {:?}",
        resp.headers.get("content-type").map(|v| v.to_str().unwrap_or("?"))
    );
    // The SVG is the screen's own markup, expanded (Tera-rendered) — the blue
    // rect from the test `hello` screen is in there.
    assert!(
        resp.text().contains("#2060d0"),
        "the SVG carries the screen's full-colour content"
    );
    // The live cadence is exactly 1 s (not the screen's e-ink-era refresh).
    let refresh: Option<String> = resp
        .headers
        .get("X-Byonk-Kiosk-Refresh")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string());
    assert_eq!(
        refresh.as_deref(),
        Some("1"),
        "the SVG kiosk polls at the live 1 s cadence, got {refresh:?}"
    );

    let missing = app.get("/k/image/not-a-token").await;
    assert_eq!(
        missing.status,
        StatusCode::NOT_FOUND,
        "an unknown kiosk token is a 404"
    );
}

/// The `X-Byonk-Kiosk-Ticker` header carries the device's configured `ticker:`
/// text to the kiosk page, which shows it as a scrolling bar at the bottom of
/// the screen. A device with a ticker set carries the text; a device without
/// one carries an empty header (the page hides the bar).
#[tokio::test]
async fn kiosk_image_carries_the_configured_ticker() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (app, _state) = app_with_kiosk(dir.path());

    // The `kiosk-livingroom` device has `ticker: "Breaking: the test ticker is on"`.
    let resp = app.get("/k/image/livingroom-token").await;
    common::assert_ok(&resp);
    assert_eq!(
        decoded_ticker_header(&resp).as_deref(),
        Some("Breaking: the test ticker is on"),
        "the ticker header carries the device's configured ticker text"
    );

    // The `kiosk-broken` device has no `ticker:` — the header is present but
    // empty (the page treats empty as "no ticker" and hides the bar).
    let resp2 = app.get("/k/image/broken-token").await;
    common::assert_ok(&resp2);
    assert_eq!(
        decoded_ticker_header(&resp2).as_deref(),
        Some(""),
        "a device without a ticker sets an empty ticker header"
    );
}

/// A ticker can be **authored** at runtime via a device PATCH: setting `ticker`
/// in a `PATCH /api/admin/devices/{key}` adds it to the config and the kiosk
/// image endpoint then carries it in `X-Byonk-Kiosk-Ticker`; clearing it (an
/// empty string) removes it from the config and the header goes empty. This is
/// the Fleet editor's Ticker field, end to end.
#[tokio::test]
async fn a_ticker_can_be_set_and_cleared_via_device_patch() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (app, _config_path) = TestApp::new_with_config_yaml(
        r#"
admin:
  token: secret
devices:
  kiosk-ticker:
    kind: kiosk
    token: ticker-token
    screen: byonk-builtin/calibration/grey
"#,
        dir.path(),
    );

    // Before: no ticker set, so the header is empty.
    let before = app.get("/k/image/ticker-token").await;
    common::assert_ok(&before);
    assert_eq!(
        decoded_ticker_header(&before).as_deref(),
        Some(""),
        "no ticker before the PATCH"
    );

    // Author a ticker: PATCH the device with a `ticker` value.
    let auth = [("Authorization", "Bearer secret")];
    let patch = app
        .patch_json(
            "/api/admin/devices/kiosk-ticker",
            &auth,
            r#"{"ticker": "Now playing: the test ticker"}"#,
        )
        .await;
    assert_eq!(
        patch.status,
        StatusCode::OK,
        "the ticker PATCH failed: {:?}",
        patch.body
    );

    // After: the kiosk image endpoint carries the ticker.
    let after = app.get("/k/image/ticker-token").await;
    common::assert_ok(&after);
    assert_eq!(
        decoded_ticker_header(&after).as_deref(),
        Some("Now playing: the test ticker"),
        "the ticker header carries the authored ticker after the PATCH"
    );

    // Clear it: an empty `ticker` removes the config line and the header goes
    // empty again.
    let clear = app
        .patch_json(
            "/api/admin/devices/kiosk-ticker",
            &auth,
            r#"{"ticker": ""}"#,
        )
        .await;
    assert_eq!(
        clear.status,
        StatusCode::OK,
        "the ticker clear PATCH failed: {:?}",
        clear.body
    );
    let cleared = app.get("/k/image/ticker-token").await;
    common::assert_ok(&cleared);
    assert_eq!(
        decoded_ticker_header(&cleared).as_deref(),
        Some(""),
        "the ticker header is empty again after the clear"
    );
}

/// Only `kind: kiosk` devices resolve by token: a physical device's key (no
/// `token:`) is a 404.
#[tokio::test]
async fn only_kiosk_devices_resolve_by_token() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (app, _state) = app_with_kiosk(dir.path());

    let missing = app.get("/k/image/AA:BB:CC:DD:EE:FF").await;
    assert_eq!(
        missing.status,
        StatusCode::NOT_FOUND,
        "a physical device's key is not a kiosk token"
    );
}

/// Deck navigation via the token works for a kiosk whose screen is a deck, and
/// the admin deck endpoint for the same device sees the same state (shared
/// `DeckRegistry`).
#[tokio::test]
async fn a_kiosk_deck_navigates_the_shared_deck_state() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (app, state) = app_with_kiosk_deck(dir.path());
    // Initialise the deck state to slide 0, as a device poll would.
    state
        .deck_registry
        .get_or_init(&DeviceId::new("kiosk-tv"), &["one".into(), "two".into()])
        .await;

    // Initial status: a deck, on slide 0.
    let status = app
        .get("/k/tv-token/deck")
        .await
        .json::<serde_json::Value>();
    assert_eq!(
        status["is_deck"], true,
        "the kiosk device's screen is a deck"
    );
    assert_eq!(
        status["slide_index"], 0,
        "the deck starts on the first slide"
    );

    // Advance via the token; the admin deck endpoint sees the same state.
    let moved = app
        .post_json("/k/tv-token/deck", &[], r#"{"dir":"next"}"#)
        .await
        .json::<serde_json::Value>();
    assert_eq!(moved["slide_index"], 1, "next advances to slide 1");

    let admin_view = app
        .get_with_headers("/api/admin/devices/kiosk-tv/deck", &[AUTH])
        .await
        .json::<serde_json::Value>();
    assert_eq!(
        admin_view["slide_index"], 1,
        "the admin deck endpoint sees the same state the kiosk navigated"
    );
}

/// A kiosk device whose screen errors records per-device render status, so the
/// Fleet pane flags it like a broken physical device.
#[tokio::test]
async fn a_broken_kiosk_screen_records_render_status() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (app, state) = app_with_kiosk(dir.path());

    // Pull the kiosk image for the `boom`-backed kiosk: the render fails, and
    // the error is recorded against `kiosk-broken`.
    let resp = app.get("/k/image/broken-token").await;
    common::assert_ok(&resp);

    // The render status registry carries the recorded error (a present entry
    // with a non-empty message).
    let entries = state.render_status.list().await;
    let ours = entries
        .get(&DeviceId::new("kiosk-broken"))
        .expect("the kiosk device has a recorded render error");
    assert!(!ours.error.is_empty(), "the error message is recorded");
}

/// Creating a kiosk through the dev API (the "New kiosk device" flow's backend
/// half): `POST /dev/api/devices` with `kind: kiosk` + `token` + `screen`
/// writes the config entry, the device then resolves by token, and it shows up
/// in the device list as a kiosk with its token. A kiosk without a token is
/// rejected, and a token on a physical device is rejected.
#[tokio::test]
async fn a_kiosk_can_be_created_via_the_dev_api() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (app, _state) = app_with_kiosk(dir.path());

    // Create a new kiosk on the `hello` screen.
    let resp = app
        .post_json(
            "/dev/api/devices",
            &[AUTH],
            r#"{"key":"kiosk-kitchen","kind":"kiosk","token":"kitchen-token","screen":"local/hello","name":"Kitchen display"}"#,
        )
        .await;
    assert_eq!(
        resp.status,
        StatusCode::OK,
        "a kiosk is created: {}",
        resp.text()
    );

    // It now resolves by token (the page route answers, not a 404).
    let page = app.get("/k/kitchen-token").await;
    assert_eq!(
        page.status,
        StatusCode::OK,
        "the new kiosk's token resolves"
    );
    assert!(
        page.text().contains("<!DOCTYPE html>") || page.text().contains("<html"),
        "serves the viewer page"
    );

    // It shows up in the device list as a kiosk carrying its token.
    let list = app.get_with_headers("/api/admin/devices", &[AUTH]).await;
    assert_eq!(list.status, StatusCode::OK);
    assert!(
        list.text().contains("kitchen-token"),
        "the new kiosk's token is in the device list: {}",
        list.text()
    );

    // The config file on disk carries the kiosk entry.
    let config = std::fs::read_to_string(dir.path().join("config.yaml")).expect("read config");
    assert!(
        config.contains("kiosk-kitchen"),
        "config has the new key: {config}"
    );
    assert!(
        config.contains("kind: kiosk"),
        "config has the kind: {config}"
    );
    assert!(
        config.contains("kitchen-token"),
        "config has the token: {config}"
    );
}

/// A `kind: kiosk` without a token is a 400 (the token is its credential).
#[tokio::test]
async fn a_kiosk_without_a_token_is_rejected() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (app, _state) = app_with_kiosk(dir.path());
    let resp = app
        .post_json(
            "/dev/api/devices",
            &[AUTH],
            r#"{"key":"kiosk-notoken","kind":"kiosk","screen":"local/hello"}"#,
        )
        .await;
    assert_eq!(
        resp.status,
        StatusCode::BAD_REQUEST,
        "no token: {}",
        resp.text()
    );
    assert!(resp.text().contains("token"), "the error names the token");
}

/// A `token` on a non-kiosk device is a 400 (it is dead config).
#[tokio::test]
async fn a_token_on_a_physical_device_is_rejected() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (app, _state) = app_with_kiosk(dir.path());
    let resp = app
        .post_json(
            "/dev/api/devices",
            &[AUTH],
            r#"{"key":"kitchen-panel","token":"stray-token","screen":"local/hello"}"#,
        )
        .await;
    assert_eq!(
        resp.status,
        StatusCode::BAD_REQUEST,
        "stray token: {}",
        resp.text()
    );
    assert!(resp.text().contains("token"), "the error names the token");
}

/// A kiosk that polls shows a `last_seen` in the device list (so the Fleet
/// pane counts it online); a kiosk that has never polled shows `null` (offline).
///
/// Kiosks are config-only: they have no registry entry and no firmware
/// `last_seen`. The kiosk poll is their only liveness signal, and
/// `render_status.mark_seen` records it so `list_devices_core` can report it.
#[tokio::test]
async fn a_polling_kiosk_reports_last_seen_in_the_device_list() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (app, _state) = app_with_kiosk(dir.path());

    // Before any poll: the kiosk has never been seen → last_seen is null.
    let before = app
        .get_with_headers("/api/admin/devices", &[AUTH])
        .await
        .json::<Vec<serde_json::Value>>();
    let before_seen = before
        .iter()
        .find(|d| d["key"] == "kiosk-livingroom")
        .map(|d| d["last_seen"].is_null())
        .unwrap_or(false);
    assert!(before_seen, "a kiosk that never polled has no last_seen");

    // Poll the kiosk image once (as the iPad would).
    let poll = app.get("/k/image/livingroom-token").await;
    assert_eq!(
        poll.status,
        StatusCode::OK,
        "the kiosk image endpoint responds: {}",
        poll.text()
    );

    // After the poll: the device list reports a last_seen for the kiosk.
    let after = app
        .get_with_headers("/api/admin/devices", &[AUTH])
        .await
        .json::<Vec<serde_json::Value>>();
    let after_seen = after
        .iter()
        .find(|d| d["key"] == "kiosk-livingroom")
        .and_then(|d| d["last_seen"].as_str());
    assert!(
        after_seen.is_some(),
        "a kiosk that polled has a last_seen: {:?}",
        after
    );
}

/// The `X-Byonk-Kiosk-Deck` header carries the auto-advance cadence as its 4th
/// field: `1/{index}/{count}/{auto}`. A deck with `auto_advance: 5` reports
/// `1/0/2/5` on slide 0 (count is the number of slides, index is 0, auto is 5).
/// A deck without `auto_advance` reports `1/0/2/0` (no auto-advance).
#[tokio::test]
async fn the_deck_header_carries_the_auto_advance_cadence() {
    let dir = tempfile::tempdir().expect("tempdir");
    let screens_dir = dir.path().join("screens");
    let slides = screens_dir.join("deck").join("slides");
    std::fs::create_dir_all(&slides).unwrap();
    std::fs::write(
        screens_dir.join("byonk-screens.yaml"),
        "name: t\ndescription: d\nauthor: a\nlicense: MIT\n",
    )
    .unwrap();
    std::fs::write(
        screens_dir.join("deck").join("meta.yaml"),
        "title: Deck\ndescription: d\nbyonk: \"0.20\"\ntype: deck\nslides:\n  - one\n  - two\n",
    )
    .unwrap();
    std::fs::write(
        screens_dir.join("deck").join("script.lua"),
        "return { data = { s = params.slide } }\n",
    )
    .unwrap();
    for s in ["one", "two"] {
        std::fs::write(
            slides.join(format!("{s}.svg")),
            r###"<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="768"><rect width="1024" height="768" fill="#000"/></svg>"###,
        )
        .unwrap();
    }

    // A kiosk deck with auto_advance: 5.
    let config_path = dir.path().join("config.yaml");
    std::fs::write(
        &config_path,
        "admin:\n  token: secret\ndevice_id: 00000000-0000-0000-0000-000000000001\ndevices:\n  kiosk-tv:\n    kind: kiosk\n    token: tv-token\n    screen: local/deck\n    auto_advance: 5\n",
    )
    .unwrap();
    let asset_loader = Arc::new(AssetLoader::new(
        Some(screens_dir.clone()),
        None,
        Some(config_path.clone()),
    ));
    asset_loader.seed_if_configured().unwrap();
    let config = AppConfig::load_from_assets(&asset_loader).unwrap();
    let state = create_app_state_with_config(asset_loader.clone(), config).unwrap();
    let app = TestApp::from_state(state.clone());

    // The first image poll resolves the deck screen and inits the deck state to
    // slide 0; the deck header then reports 1/{index=0}/{count=2}/{auto=5}.
    let resp = app.get("/k/image/tv-token").await;
    assert_eq!(resp.status, StatusCode::OK);
    let deck_header = resp
        .headers
        .get("X-Byonk-Kiosk-Deck")
        .map(|v| v.to_str().unwrap_or("").to_string())
        .unwrap_or_default();
    assert_eq!(
        deck_header, "1/0/2/5",
        "the deck header carries index, count, and the auto-advance cadence"
    );
}

/// A deck without `auto_advance` reports a 4th header field of 0 (no
/// auto-advance), so the kiosk page does not start the auto-advance timer.
#[tokio::test]
async fn a_deck_without_auto_advance_reports_zero() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (app, _state) = app_with_kiosk_deck(dir.path());
    let resp = app.get("/k/image/tv-token").await;
    assert_eq!(resp.status, StatusCode::OK);
    let deck_header = resp
        .headers
        .get("X-Byonk-Kiosk-Deck")
        .map(|v| v.to_str().unwrap_or("").to_string())
        .unwrap_or_default();
    assert_eq!(
        deck_header, "1/0/2/0",
        "no auto_advance means a 4th field of 0"
    );
}

/// A kiosk with `auto_advance` set can have it cleared via
/// `PATCH /dev/api/devices/{key}` with `clear: ["auto_advance"]`. After the
/// patch, the deck header's 4th field is 0 (no auto-advance), so the kiosk
/// page stops the auto-advance timer.
#[tokio::test]
async fn a_kiosk_auto_advance_can_be_cleared_via_patch() {
    let dir = tempfile::tempdir().expect("tempdir");
    let screens_dir = dir.path().join("screens");
    let slides = screens_dir.join("deck").join("slides");
    std::fs::create_dir_all(&slides).unwrap();
    std::fs::write(
        screens_dir.join("byonk-screens.yaml"),
        "name: t\ndescription: d\nauthor: a\nlicense: MIT\n",
    )
    .unwrap();
    std::fs::write(
        screens_dir.join("deck").join("meta.yaml"),
        "title: Deck\ndescription: d\nbyonk: \"0.20\"\ntype: deck\nslides:\n  - one\n  - two\n",
    )
    .unwrap();
    std::fs::write(
        screens_dir.join("deck").join("script.lua"),
        "return { data = { s = params.slide } }\n",
    )
    .unwrap();
    for s in ["one", "two"] {
        std::fs::write(
            slides.join(format!("{s}.svg")),
            r###"<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="768"><rect width="1024" height="768" fill="#000"/></svg>"###,
        )
        .unwrap();
    }
    // A kiosk deck with auto_advance: 5.
    let config_path = dir.path().join("config.yaml");
    std::fs::write(
        &config_path,
        "admin:\n  token: secret\ndevice_id: 00000000-0000-0000-0000-000000000001\ndevices:\n  kiosk-tv:\n    kind: kiosk\n    token: tv-token\n    screen: local/deck\n    auto_advance: 5\n",
    )
    .unwrap();
    let asset_loader = Arc::new(AssetLoader::new(Some(screens_dir), None, Some(config_path)));
    asset_loader.seed_if_configured().unwrap();
    let config = AppConfig::load_from_assets(&asset_loader).unwrap();
    let state = create_app_state_with_config(asset_loader, config).unwrap();
    let app = TestApp::from_state(state);

    // Before the patch: the deck header carries the cadence (1/0/2/5).
    let before = app.get("/k/image/tv-token").await;
    assert_eq!(before.status, StatusCode::OK);
    let before_header = before
        .headers
        .get("X-Byonk-Kiosk-Deck")
        .map(|v| v.to_str().unwrap_or("").to_string())
        .unwrap_or_default();
    assert_eq!(
        before_header, "1/0/2/5",
        "auto_advance 5 is present before the patch"
    );

    // Clear it: PATCH /dev/api/devices/kiosk-tv with clear: ["auto_advance"].
    let resp = app
        .patch_json(
            "/dev/api/devices/kiosk-tv",
            &[("Authorization", "Bearer secret")],
            &serde_json::json!({ "clear": ["auto_advance"] }).to_string(),
        )
        .await;
    assert_eq!(
        resp.status,
        StatusCode::OK,
        "the clear patch succeeds: {:?}",
        resp.body
    );

    // After the patch: the deck header's 4th field is 0 (no auto-advance).
    let after = app.get("/k/image/tv-token").await;
    assert_eq!(after.status, StatusCode::OK);
    let after_header = after
        .headers
        .get("X-Byonk-Kiosk-Deck")
        .map(|v| v.to_str().unwrap_or("").to_string())
        .unwrap_or_default();
    assert_eq!(
        after_header, "1/0/2/0",
        "auto_advance is cleared: the 4th header field is 0"
    );
}

/// A kiosk without `auto_advance` can have it set via
/// `PATCH /dev/api/devices/{key}` with `{"auto_advance": 5}`. After the patch,
/// the deck header's 4th field is 5 (auto-advance on), so the kiosk page starts
/// the timer. This is the "turn on" half of the card's persistent toggle
/// (the "turn off" half is `a_kiosk_auto_advance_can_be_cleared_via_patch`).
#[tokio::test]
async fn a_kiosk_auto_advance_can_be_set_via_patch() {
    let dir = tempfile::tempdir().expect("tempdir");
    let screens_dir = dir.path().join("screens");
    let slides = screens_dir.join("deck").join("slides");
    std::fs::create_dir_all(&slides).unwrap();
    std::fs::write(
        screens_dir.join("byonk-screens.yaml"),
        "name: t\ndescription: d\nauthor: a\nlicense: MIT\n",
    )
    .unwrap();
    std::fs::write(
        screens_dir.join("deck").join("meta.yaml"),
        "title: Deck\ndescription: d\nbyonk: \"0.20\"\ntype: deck\nslides:\n  - one\n  - two\n",
    )
    .unwrap();
    std::fs::write(
        screens_dir.join("deck").join("script.lua"),
        "return { data = { s = params.slide } }\n",
    )
    .unwrap();
    for s in ["one", "two"] {
        std::fs::write(
            slides.join(format!("{s}.svg")),
            r###"<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="768"><rect width="1024" height="768" fill="#000"/></svg>"###,
        )
        .unwrap();
    }
    // A kiosk deck WITHOUT auto_advance.
    let config_path = dir.path().join("config.yaml");
    std::fs::write(
        &config_path,
        "admin:\n  token: secret\ndevice_id: 00000000-0000-0000-0000-000000000001\ndevices:\n  kiosk-tv:\n    kind: kiosk\n    token: tv-token\n    screen: local/deck\n",
    )
    .unwrap();
    let asset_loader = Arc::new(AssetLoader::new(
        Some(screens_dir),
        None,
        Some(config_path.clone()),
    ));
    asset_loader.seed_if_configured().unwrap();
    let config = AppConfig::load_from_assets(&asset_loader).unwrap();
    let state = create_app_state_with_config(asset_loader, config).unwrap();
    let app = TestApp::from_state(state);

    // Before the patch: the deck header has no auto-advance (1/0/2/0).
    let before = app.get("/k/image/tv-token").await;
    assert_eq!(before.status, StatusCode::OK);
    let before_header = before
        .headers
        .get("X-Byonk-Kiosk-Deck")
        .map(|v| v.to_str().unwrap_or("").to_string())
        .unwrap_or_default();
    assert_eq!(before_header, "1/0/2/0", "no auto_advance before the patch");

    // Set it: PATCH /dev/api/devices/kiosk-tv with auto_advance: 5.
    let resp = app
        .patch_json(
            "/dev/api/devices/kiosk-tv",
            &[("Authorization", "Bearer secret")],
            &serde_json::json!({ "auto_advance": 5 }).to_string(),
        )
        .await;
    assert_eq!(
        resp.status,
        StatusCode::OK,
        "the set patch succeeds: {:?}",
        resp.body
    );

    // After the patch: the deck header's 4th field is 5 (auto-advance on).
    let after = app.get("/k/image/tv-token").await;
    assert_eq!(after.status, StatusCode::OK);
    let after_header = after
        .headers
        .get("X-Byonk-Kiosk-Deck")
        .map(|v| v.to_str().unwrap_or("").to_string())
        .unwrap_or_default();
    assert_eq!(
        after_header, "1/0/2/5",
        "auto_advance is set: the 4th header field is 5"
    );
}

/// The kiosk page's `<title>` is set to the device's configured name, so the
/// browser tab / iPad home-screen label matches the name in the Fleet pane. A
/// kiosk without a name falls back to "Byonk Kiosk".
#[tokio::test]
async fn the_page_title_is_the_device_name() {
    let dir = tempfile::tempdir().expect("tempdir");
    let screens_dir = dir.path().join("screens");
    std::fs::create_dir_all(screens_dir.join("hello")).unwrap();
    std::fs::write(
        screens_dir.join("byonk-screens.yaml"),
        "name: t\ndescription: d\nauthor: a\nlicense: MIT\n",
    )
    .unwrap();
    std::fs::write(
        screens_dir.join("hello").join("meta.yaml"),
        "title: Hello\ndescription: d\nbyonk: \"0.20\"\n",
    )
    .unwrap();
    std::fs::write(
        screens_dir.join("hello").join("script.lua"),
        "return { data = { hello = \"world\" } }\n",
    )
    .unwrap();
    std::fs::write(
        screens_dir.join("hello").join("screen.svg"),
        r###"<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="768"><rect width="1024" height="768" fill="#000"/></svg>"###,
    )
    .unwrap();
    // One kiosk WITH a name, one WITHOUT (falls back to "Byonk Kiosk").
    let config_path = dir.path().join("config.yaml");
    std::fs::write(
        &config_path,
        "admin:\n  token: secret\ndevice_id: 00000000-0000-0000-0000-000000000001\ndevices:\n  kiosk-named:\n    kind: kiosk\n    token: named-token\n    screen: local/hello\n    name: Living Room Display\n  kiosk-unnamed:\n    kind: kiosk\n    token: unnamed-token\n    screen: local/hello\n",
    )
    .unwrap();
    let asset_loader = Arc::new(AssetLoader::new(Some(screens_dir), None, Some(config_path)));
    asset_loader.seed_if_configured().unwrap();
    let config = AppConfig::load_from_assets(&asset_loader).unwrap();
    let state = create_app_state_with_config(asset_loader, config).unwrap();
    let app = TestApp::from_state(state);

    // The named kiosk: the title is the device name.
    let named = app.get("/k/named-token").await;
    common::assert_ok(&named);
    let named_html = named.text();
    assert!(
        named_html.contains("<title>Living Room Display</title>"),
        "the named kiosk's title is its configured name"
    );
    assert!(
        !named_html.contains("{{kiosk_title}}"),
        "the title placeholder is replaced"
    );

    // The unnamed kiosk: the title falls back to "Byonk Kiosk".
    let unnamed = app.get("/k/unnamed-token").await;
    common::assert_ok(&unnamed);
    let unnamed_html = unnamed.text();
    assert!(
        unnamed_html.contains("<title>Byonk Kiosk</title>"),
        "the unnamed kiosk's title falls back to Byonk Kiosk"
    );
}

/// The `X-Byonk-Kiosk-PA` header carries the PA-announcement state so the kiosk
/// page can slide the ticker bar out of the way while a PA is active. It is `0`
/// when no PA is active and `1` while one is. The kiosk reads this alongside the
/// ticker header: a PA coming up hides the ticker (even if there's ticker
/// text), and a PA clearing shows it again.
#[tokio::test]
async fn kiosk_image_pa_header_tracks_announcement_state() {
    let dir = tempfile::tempdir().unwrap();
    let (app, state) = app_with_kiosk(dir.path());

    // No PA active: the header is `0`.
    let resp = app.get("/k/image/livingroom-token").await;
    common::assert_ok(&resp);
    let pa = resp
        .headers
        .get("X-Byonk-Kiosk-PA")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert_eq!(pa, "0", "no PA active, header is 0");

    // Trigger a PA: the header flips to `1`.
    let body = r#"{ "message": "Test announcement", "duration_secs": 60 }"#;
    let resp = app
        .post_json("/api/admin/devices/kiosk-livingroom/pa", &[AUTH], body)
        .await;
    common::assert_ok(&resp);

    // The kiosk image now reports the PA as active.
    let resp = app.get("/k/image/livingroom-token").await;
    common::assert_ok(&resp);
    let pa = resp
        .headers
        .get("X-Byonk-Kiosk-PA")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert_eq!(pa, "1", "PA active, header is 1");

    // Clear the PA: the header returns to `0`. (DELETE returns 204, not 200.)
    let resp = app
        .delete("/api/admin/devices/kiosk-livingroom/pa", &[AUTH])
        .await;
    common::assert_status(&resp, StatusCode::NO_CONTENT);
    let resp = app.get("/k/image/livingroom-token").await;
    common::assert_ok(&resp);
    let pa = resp
        .headers
        .get("X-Byonk-Kiosk-PA")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert_eq!(pa, "0", "PA cleared, header is 0");

    // Drop the app to release the registry.
    drop(app);
    drop(state);
}
