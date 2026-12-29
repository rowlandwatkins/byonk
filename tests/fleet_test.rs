//! Fleet Roll-Call deck (`type: fleet` screen): a live roll-call of the online
//! devices — one slide per device, each showing that device's current screen
//! as it is rendering it right now.
//!
//! These tests cover:
//! - `GET /api/admin/devices/online`: the online device list (kiosks + physical
//!   panels that have a recent `last_seen`), key-sorted;
//! - `GET /api/admin/devices/{key}/current-screen.svg`: a device's current
//!   screen as SVG (the fleet's per-slide feed);
//! - the fleet kiosk image endpoint: renders the roll-call for the device at
//!   the current slide index, embedding that device's live screen;
//! - fleet deck navigation: `POST /k/{token}/deck` advances the roll-call.

use std::sync::Arc;

use axum::http::StatusCode;

use byonk::assets::AssetLoader;
use byonk::models::{AppConfig, DeviceId};
use byonk::server::{create_app_state_with_config, AppState};

use common::app::TestApp;

mod common;

const AUTH: &[(&str, &str)] = &[("Authorization", "Bearer secret")];

/// Build an app with:
/// - a `hello` screen (full-colour blue),
/// - a `clock` screen (full-colour green),
/// - a **physical** device `AA:BB:CC:DD:EE:FF` on `hello` (marked seen → online),
/// - a **kiosk** `kiosk-livingroom` (token `livingroom-token`) on `clock`
///   (marked seen → online),
/// - a **kiosk** `kiosk-fleet` (token `fleet-token`) on the fleet screen
///   `local/fleet` — the roll-call display itself.
///
/// The fleet screen is a `type: fleet` screen (meta + template + a no-op
/// script; the kiosk path renders it in-process, not via the script).
fn app_with_fleet(dir: &std::path::Path) -> (TestApp, AppState) {
    let screens_dir = dir.join("screens");
    for name in ["hello", "clock", "fleet", "badfleet"] {
        std::fs::create_dir_all(screens_dir.join(name)).unwrap();
    }
    std::fs::write(
        screens_dir.join("byonk-screens.yaml"),
        "name: t\ndescription: d\nauthor: a\nlicense: MIT\n",
    )
    .unwrap();
    for (name, color) in [("hello", "#2060d0"), ("clock", "#1a7a3a")] {
        std::fs::write(
            screens_dir.join(name).join("meta.yaml"),
            "title: Hello\ndescription: d\nbyonk: \"0.20\"\n",
        )
        .unwrap();
        std::fs::write(
            screens_dir.join(name).join("script.lua"),
            "return { data = {} }\n",
        )
        .unwrap();
        std::fs::write(
            screens_dir.join(name).join("screen.svg"),
            format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="768"><rect width="1024" height="768" fill="{color}"/></svg>"#,
                color = color
            ),
        )
        .unwrap();
    }
    // The fleet screen: a `type: fleet` screen (no static slides).
    std::fs::write(
        screens_dir.join("fleet").join("meta.yaml"),
        "title: Fleet Roll-Call\ndescription: d\nbyonk: \"0.32\"\ntype: fleet\n",
    )
    .unwrap();
    std::fs::write(
        screens_dir.join("fleet").join("script.lua"),
        "return { data = { is_empty = true } }\n",
    )
    .unwrap();
    std::fs::write(
        screens_dir.join("fleet").join("screen.svg"),
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="1280" height="720">
{% if data.is_empty %}
<text x="640" y="360" fill="#fff">EMPTY</text>
{% else %}
<image href="{{ data.slide_image }}" x="60" y="60" width="1160" height="560" preserveAspectRatio="xMidYMid meet"/>
<text x="60" y="690" fill="#fff">{{ data.device_name }} — {{ data.slide_position }} of {{ data.device_count }}</text>
{% endif %}
</svg>"##,
    )
    .unwrap();
    // A deliberately broken fleet template (invalid Tera syntax), for testing
    // that a failed fleet render records render_status like the normal kiosk.
    std::fs::write(
        screens_dir.join("badfleet").join("meta.yaml"),
        "title: Broken Fleet\ndescription: d\nbyonk: \"0.32\"\ntype: fleet\n",
    )
    .unwrap();
    std::fs::write(
        screens_dir.join("badfleet").join("script.lua"),
        "return { data = {} }\n",
    )
    .unwrap();
    std::fs::write(
        screens_dir.join("badfleet").join("screen.svg"),
        "<svg xmlns=\"http://www.w3.org/2000/svg\">{% if %}</svg>",
    )
    .unwrap();

    let config_path = dir.join("config.yaml");
    std::fs::write(
        &config_path,
        "admin:\n  token: secret\ndevice_id: 00000000-0000-0000-0000-000000000001\ndevices:\n  AA:BB:CC:DD:EE:FF:\n    screen: local/hello\n    name: Living Room Panel\n  kiosk-livingroom:\n    kind: kiosk\n    token: livingroom-token\n    screen: local/clock\n    name: Living Room Kiosk\n  kiosk-fleet:\n    kind: kiosk\n    token: fleet-token\n    screen: local/fleet\n    name: Fleet Roll-Call\n    ticker: Roll call\n  kiosk-badfleet:\n    kind: kiosk\n    token: badfleet-token\n    screen: local/badfleet\n    name: Broken Fleet\n",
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

/// Mark the two target devices (the physical panel + the living-room kiosk) as
/// recently seen, so `online_devices` reports them. The fleet kiosk itself is
/// not marked (it is the roll-call display, not a roll-call subject).
async fn mark_targets_online(state: &AppState) {
    for key in ["AA:BB:CC:DD:EE:FF", "kiosk-livingroom"] {
        state.render_status.mark_seen(&DeviceId::new(key)).await;
    }
}

/// `GET /api/admin/devices/online` lists the online devices (kiosks + physical
/// panels with a recent last_seen), key-sorted. A device that has never been
/// seen is not listed.
#[tokio::test]
async fn the_online_devices_endpoint_lists_recently_seen_devices() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (app, state) = app_with_fleet(dir.path());

    // Before any device is seen: the online list is empty.
    let none = app
        .get_with_headers("/api/admin/devices/online", AUTH)
        .await
        .json::<Vec<serde_json::Value>>();
    assert!(
        none.is_empty(),
        "no device has been seen yet → empty online list; got {none:?}"
    );

    // Mark the two targets online (recent last_seen).
    mark_targets_online(&state).await;

    let online = app
        .get_with_headers("/api/admin/devices/online", AUTH)
        .await
        .json::<Vec<serde_json::Value>>();
    let keys: Vec<&str> = online.iter().map(|d| d["key"].as_str().unwrap()).collect();
    // Key-sorted: "AA:BB:CC:DD:EE:FF" < "kiosk-livingroom".
    assert_eq!(
        keys,
        vec!["AA:BB:CC:DD:EE:FF", "kiosk-livingroom"],
        "the online list is the two seen devices, key-sorted; got {keys:?}"
    );
    // The names resolve from config (the roll-call labels).
    let names: Vec<&str> = online.iter().map(|d| d["name"].as_str().unwrap()).collect();
    assert_eq!(names, vec!["Living Room Panel", "Living Room Kiosk"]);
    // The fleet kiosk (never marked seen) is not in the list.
    assert!(
        !keys.contains(&"kiosk-fleet"),
        "the roll-call display is not a subject"
    );
}

/// The admin device list exposes the server-computed `online` flag, and the
/// `/api/admin/devices/online` endpoint agrees with it. The Fleet UI reads this
/// flag instead of re-deriving the threshold from timestamps.
#[tokio::test]
async fn the_admin_device_list_exposes_the_server_online_flag() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (app, state) = app_with_fleet(dir.path());
    mark_targets_online(&state).await;

    let list = app
        .get_with_headers("/api/admin/devices", AUTH)
        .await
        .json::<Vec<serde_json::Value>>();
    let online_flag = |key: &str| {
        list.iter()
            .find(|d| d["key"] == key)
            .unwrap_or_else(|| panic!("{key} missing from device list: {list:?}"))["online"]
            .as_bool()
            .expect("online is a boolean")
    };
    assert!(
        online_flag("AA:BB:CC:DD:EE:FF"),
        "fresh physical panel is online"
    );
    assert!(online_flag("kiosk-livingroom"), "fresh kiosk is online");
    assert!(!online_flag("kiosk-fleet"), "never-seen kiosk is offline");

    let endpoint = app
        .get_with_headers("/api/admin/devices/online", AUTH)
        .await
        .json::<Vec<serde_json::Value>>();
    let mut from_endpoint: Vec<&str> = endpoint
        .iter()
        .map(|d| d["key"].as_str().unwrap())
        .collect();
    let mut from_flags: Vec<&str> = list
        .iter()
        .filter(|d| d["online"] == true)
        .map(|d| d["key"].as_str().unwrap())
        .collect();
    from_endpoint.sort_unstable();
    from_flags.sort_unstable();
    assert_eq!(
        from_endpoint, from_flags,
        "the online endpoint and the device-list online flags must list the same devices"
    );
}

/// The online endpoint requires admin auth (it exposes the device inventory).
#[tokio::test]
async fn the_online_devices_endpoint_requires_admin_auth() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (app, _state) = app_with_fleet(dir.path());

    let resp = app.get("/api/admin/devices/online").await;
    assert!(
        resp.status == StatusCode::UNAUTHORIZED || resp.status == StatusCode::FORBIDDEN,
        "the online device list is admin-gated; got status {:?}",
        resp.status
    );
}

/// `GET /api/admin/devices/{key}/current-screen.svg` returns a device's current
/// screen as SVG (the fleet's per-slide feed). For a static screen it is the
/// screen's SVG; for a deck device it is the *current* slide's SVG.
#[tokio::test]
async fn the_current_screen_svg_endpoint_returns_the_device_svg() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (app, state) = app_with_fleet(dir.path());
    mark_targets_online(&state).await;

    // The physical panel is on `local/hello` (a blue rect).
    let resp = app
        .get_with_headers(
            "/api/admin/devices/AA:BB:CC:DD:EE:FF/current-screen.svg",
            AUTH,
        )
        .await;
    assert_eq!(resp.status, StatusCode::OK, "the endpoint responds");
    assert!(
        resp.headers
            .get("content-type")
            .is_some_and(|v| v.to_str().unwrap().contains("svg")),
        "the response is SVG: {:?}",
        resp.headers.get("content-type")
    );
    let body = resp.text();
    assert!(
        body.contains("#2060d0"),
        "the panel's current screen (the hello blue) is returned; got: {}",
        body.chars().take(200).collect::<String>()
    );
}

/// The fleet kiosk image endpoint renders the roll-call: the device at the
/// current slide index, embedded as a data-URI, with its name + position.
#[tokio::test]
async fn the_fleet_kiosk_renders_the_roll_call() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (app, state) = app_with_fleet(dir.path());
    mark_targets_online(&state).await;

    // The fleet kiosk's image endpoint renders the roll-call. With two online
    // devices and no navigation yet (slide 0), it shows the first device
    // (key-sorted: the physical panel, "Living Room Panel").
    let resp = app.get("/k/image/fleet-token").await;
    assert_eq!(resp.status, StatusCode::OK, "the fleet kiosk responds");
    assert!(
        resp.headers
            .get("content-type")
            .is_some_and(|v| v.to_str().unwrap().contains("svg")),
        "the fleet kiosk serves SVG: {:?}",
        resp.headers.get("content-type")
    );
    let body = resp.text();
    assert!(
        body.contains("Living Room Panel"),
        "the roll-call labels the current device; got: {}",
        body.chars().take(300).collect::<String>()
    );
    assert!(
        body.contains("1 of 2"),
        "the roll-call reports the position (1 of 2 online devices); got: {}",
        body.chars().take(300).collect::<String>()
    );
    // The current device's screen is embedded as a base64 data-URI.
    assert!(
        body.contains("data:image/svg+xml;base64,"),
        "the device's live screen is embedded as a data-URI"
    );
    // The embedded screen is the panel's hello blue (#2060d0, base64-encoded).
    let hello_b64 = use_base64();
    assert!(
        body.contains(&hello_b64),
        "the embedded screen is the panel's hello screen (base64 of the blue SVG)"
    );
    // The fleet roll-call response must carry the kiosk chrome headers so the
    // page shows the device's ticker and re-renders the live slide on every
    // poll even when the slide index has not changed.
    assert_eq!(
        resp.headers
            .get("x-byonk-kiosk-live")
            .and_then(|v| v.to_str().ok()),
        Some("1"),
        "fleet roll-call marks itself as a live deck"
    );
    assert_eq!(
        resp.headers
            .get("x-byonk-kiosk-ticker")
            .and_then(|v| v.to_str().ok()),
        Some("Um9sbCBjYWxs"),
        "fleet roll-call carries the base64 kiosk ticker header"
    );
    assert_eq!(
        resp.headers
            .get("x-byonk-kiosk-pa")
            .and_then(|v| v.to_str().ok()),
        Some("0"),
        "fleet roll-call carries the PA flag header"
    );
}

fn header<'a>(resp: &'a common::app::TestResponse, name: &str) -> Option<&'a str> {
    resp.headers.get(name).and_then(|v| v.to_str().ok())
}

/// `?zoom=1` serves the current device's own screen, with the headers the page
/// needs to keep its ticker and buttons.
#[tokio::test]
async fn a_zoomed_fleet_kiosk_serves_the_devices_own_screen() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (app, state) = app_with_fleet(dir.path());
    mark_targets_online(&state).await;

    let resp = app.get("/k/image/fleet-token?zoom=1&t=1").await;
    assert_eq!(resp.status, StatusCode::OK);
    assert_eq!(header(&resp, "x-byonk-kiosk-zoom"), Some("1"));
    assert_eq!(header(&resp, "x-byonk-kiosk-deck"), Some("1/0/2/0"));
    assert_eq!(header(&resp, "x-byonk-kiosk-ticker"), Some("Um9sbCBjYWxs"));
    let body = resp.text();
    assert!(body.contains("#2060d0"), "the panel's own screen: {body}");
    assert!(!body.contains("Living Room Panel"), "no slide around it");

    let resp = app.get("/k/image/fleet-token").await;
    assert_eq!(header(&resp, "x-byonk-kiosk-zoom"), Some("0"));

    // Only a fleet kiosk can zoom; an ordinary one does not offer it.
    let resp = app.get("/k/image/livingroom-token?zoom=1").await;
    assert_eq!(resp.status, StatusCode::OK);
    assert_eq!(header(&resp, "x-byonk-kiosk-zoom"), None);
}

/// The built-in slide: details line, a frame at the device's shape, a name
/// that needs escaping, and a device whose screen is broken.
#[tokio::test]
async fn the_builtin_fleet_slide_handles_awkward_devices() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (_, state) = app_with_fleet(dir.path());
    let mut config = (*state.config.load_full()).clone();
    for (key, device) in config.devices.iter_mut() {
        match key.as_str() {
            "kiosk-fleet" => device.screen = "byonk-builtin/fleet-deck".into(),
            "kiosk-livingroom" => device.screen = "local/missing".into(),
            "AA:BB:CC:DD:EE:FF" => device.name = Some("Tom & <Jerry>".into()),
            _ => {}
        }
    }
    state.config.store(Arc::new(config));
    let app = TestApp::from_state(state.clone());
    mark_targets_online(&state).await;

    let body = app.get("/k/image/fleet-token").await.text();
    usvg::roxmltree::Document::parse(&body).expect("the slide is well-formed XML");
    assert!(body.contains("Tom &amp; &lt;Jerry&gt;"), "{body}");
    assert!(body.contains("E-ink panel · Hello"), "{body}");
    assert!(body.contains("1 of 2"));

    // The second device's screen does not exist: its slide says so, and there
    // is nothing to zoom to.
    let nav = app
        .post_json("/k/fleet-token/deck", &[], r#"{"dir":"next"}"#)
        .await;
    assert_eq!(nav.status, StatusCode::OK);
    let resp = app.get("/k/image/fleet-token?zoom=1").await;
    assert_eq!(resp.status, StatusCode::OK);
    assert_eq!(header(&resp, "x-byonk-kiosk-zoom"), Some("0"));
    let body = resp.text();
    usvg::roxmltree::Document::parse(&body).expect("the slide is well-formed XML");
    assert!(body.contains("can't be shown right now"), "{body}");
    assert!(body.contains("Living Room Kiosk"));
}

/// A device that comes online after the roll-call was first navigated joins it.
#[tokio::test]
async fn the_fleet_deck_reaches_devices_that_join_later() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (app, state) = app_with_fleet(dir.path());
    let next = || app.post_json("/k/fleet-token/deck", &[], r#"{"dir":"next"}"#);

    let panel = DeviceId::new("AA:BB:CC:DD:EE:FF");
    state.render_status.mark_seen(&panel).await;
    assert_eq!(next().await.json::<serde_json::Value>()["slide_index"], 0);
    let kiosk = DeviceId::new("kiosk-livingroom");
    state.render_status.mark_seen(&kiosk).await;
    let moved = next().await.json::<serde_json::Value>();
    assert_eq!(moved["slide_index"], 1);
    assert_eq!(moved["slide_count"], 2);
    let body = app.get("/k/image/fleet-token").await.text();
    assert!(body.contains("Living Room Kiosk"), "{body}");
}

/// After a restart the page opens on the saved device, so the first "next"
/// moves on from the one that is showing.
#[tokio::test]
async fn the_fleet_deck_resumes_where_it_was_after_a_restart() {
    let dir = tempfile::tempdir().expect("tempdir");
    let boot = || {
        let (_, mut state) = app_with_fleet(dir.path());
        let saved = dir.path().join("deck_state.json");
        state.deck_registry = Arc::new(byonk::services::deck_state::DeckRegistry::new_persisted(
            saved,
        ));
        (TestApp::from_state(state.clone()), state)
    };
    let (app, state) = boot();
    mark_targets_online(&state).await;
    app.post_json("/k/fleet-token/deck", &[], r#"{"dir":"next"}"#)
        .await;

    let (app, state) = boot();
    mark_targets_online(&state).await;
    let resp = app.get("/k/image/fleet-token").await;
    assert_eq!(header(&resp, "x-byonk-kiosk-deck"), Some("1/1/2/0"));
    assert!(resp.text().contains("Living Room Kiosk"));
}

/// The fleet deck header reports the online-device count (dynamic):
/// `1/{index}/{count}/{auto}`. With two online devices and no auto-advance,
/// it is `1/0/2/0` (index 0, count 2, auto 0).
#[tokio::test]
async fn the_fleet_kiosk_deck_header_reports_the_online_count() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (app, state) = app_with_fleet(dir.path());
    mark_targets_online(&state).await;

    let resp = app.get("/k/image/fleet-token").await;
    let deck = resp
        .headers
        .get("X-Byonk-Kiosk-Deck")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    // `1/{index}/{count}/{auto}` → `1/0/2/0`.
    assert!(
        deck == "1/0/2/0",
        "the fleet deck header reports index 0, count 2 (online devices), auto 0; got {deck:?}"
    );
}

/// Navigating the fleet kiosk's deck advances the roll-call to the next online
/// device (the living-room kiosk, "Living Room Kiosk").
#[tokio::test]
async fn the_fleet_kiosk_navigation_advances_the_roll_call() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (app, state) = app_with_fleet(dir.path());
    mark_targets_online(&state).await;

    // Navigate to the next slide (the second online device).
    let nav = app
        .post_json(
            "/k/fleet-token/deck",
            &[],
            &serde_json::json!({ "dir": "next" }).to_string(),
        )
        .await;
    assert_eq!(nav.status, StatusCode::OK, "fleet deck navigation responds");
    let nav_body = nav.json::<serde_json::Value>();
    assert_eq!(nav_body["slide_index"], 1, "navigation advances to slide 1");
    assert_eq!(
        nav_body["slide_count"], 2,
        "the fleet deck count is 2 (online devices)"
    );

    // The fleet kiosk now renders slide 1 (the living-room kiosk).
    let resp = app.get("/k/image/fleet-token").await;
    let body = resp.text();
    assert!(
        body.contains("Living Room Kiosk"),
        "after navigation, the roll-call shows the second device; got: {}",
        body.chars().take(300).collect::<String>()
    );
    assert!(
        body.contains("2 of 2"),
        "the position is now 2 of 2; got: {}",
        body.chars().take(300).collect::<String>()
    );
    // The embedded screen is now the living-room kiosk's clock screen (green).
    let clock_b64 = use_base64_clock();
    assert!(
        body.contains(&clock_b64),
        "the embedded screen is the kiosk's clock screen (base64 of the green SVG)"
    );
}

/// With no online devices, the fleet kiosk renders the empty placeholder.
#[tokio::test]
async fn the_fleet_kiosk_shows_a_placeholder_when_no_devices_are_online() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (app, _state) = app_with_fleet(dir.path());

    // No device is marked seen → the roll-call is empty.
    let resp = app.get("/k/image/fleet-token").await;
    assert_eq!(
        resp.status,
        StatusCode::OK,
        "the fleet kiosk responds even when empty"
    );
    let body = resp.text();
    assert!(
        body.contains("EMPTY"),
        "with no online devices, the fleet kiosk shows the placeholder; got: {}",
        body.chars().take(300).collect::<String>()
    );
}

/// A fleet deck wraps at the end: navigating next from the last slide returns
/// to slide 0.
#[tokio::test]
async fn the_fleet_deck_wraps_at_the_end() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (app, state) = app_with_fleet(dir.path());
    mark_targets_online(&state).await;

    // Two online devices. Navigate next twice: 0 → 1 → 0 (wrap).
    for expected in [1usize, 0] {
        let nav = app
            .post_json(
                "/k/fleet-token/deck",
                &[],
                &serde_json::json!({ "dir": "next" }).to_string(),
            )
            .await;
        assert_eq!(nav.status, StatusCode::OK);
        let body = nav.json::<serde_json::Value>();
        assert_eq!(
            body["slide_index"], expected,
            "the fleet deck wraps at the end (0 → 1 → 0)"
        );
    }
}

// --- base64 helpers (the fleet embeds the device screen as a data-URI) -----

/// A failed fleet kiosk render records render_status against the fleet
/// kiosk's own key, so the Fleet pane flags a broken fleet template just like
/// a broken normal kiosk/panel.
#[tokio::test]
async fn a_failed_fleet_kiosk_render_records_render_status() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (app, state) = app_with_fleet(dir.path());

    let resp = app.get("/k/image/badfleet-token").await;
    assert_eq!(
        resp.status,
        StatusCode::INTERNAL_SERVER_ERROR,
        "the malformed fleet template fails its render"
    );
    let entries = state.render_status.list().await;
    let ours = entries
        .get(&DeviceId::new("kiosk-badfleet"))
        .expect("the fleet kiosk has a recorded render error");
    assert!(
        !ours.error.is_empty(),
        "the error message is recorded for the fleet kiosk"
    );
}

/// A successful fleet kiosk render clears any previously recorded error for
/// the fleet kiosk (the same clear-on-success contract as the normal kiosk).
#[tokio::test]
async fn a_successful_fleet_kiosk_render_clears_a_previous_error() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (app, state) = app_with_fleet(dir.path());
    let fleet_key = DeviceId::new("kiosk-fleet");
    state
        .render_status
        .record_error(&fleet_key, "stale fleet error")
        .await;

    let resp = app.get("/k/image/fleet-token").await;
    assert_eq!(resp.status, StatusCode::OK, "the valid fleet kiosk renders");
    assert!(
        state.render_status.get(&fleet_key).await.is_none(),
        "a successful fleet render clears the recorded error"
    );
}

/// The base64 of the `hello` screen SVG (the blue rect the physical panel
/// shows). Computed from the same source string the test writes, so it cannot
/// drift from the screen file.
fn use_base64() -> String {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="768"><rect width="1024" height="768" fill="#2060d0"/></svg>"##;
    base64_encode(svg.as_bytes())
}

/// The base64 of the `clock` screen SVG (the green rect the living-room kiosk
/// shows).
fn use_base64_clock() -> String {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="768"><rect width="1024" height="768" fill="#1a7a3a"/></svg>"##;
    base64_encode(svg.as_bytes())
}

/// Minimal standard base64 (the same the kiosk uses). Avoids a dev-dependency
/// just for a test assertion.
fn base64_encode(data: &[u8]) -> String {
    const CHARS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(CHARS[(n >> 18) as usize & 63] as char);
        out.push(CHARS[(n >> 12) as usize & 63] as char);
        if chunk.len() > 1 {
            out.push(CHARS[(n >> 6) as usize & 63] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(CHARS[n as usize & 63] as char);
        } else {
            out.push('=');
        }
    }
    out
}
