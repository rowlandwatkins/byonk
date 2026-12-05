//! Integration tests for the Fleet (device control) dev endpoints
//! (`/dev/api/devices`, `/dev/api/devices/{key}/deck`, `.../preview`,
//! `.../recover`, `/dev/api/screen-repos`).
//!
//! These are the dev-UI counterpart to the admin endpoints: the same
//! `*_core` logic, gated by `require_dev` (a dev login or the admin bearer
//! token) instead of `require_admin`. The tests reuse the admin deck test's
//! on-disk `local` screen repo (a deck + a static screen) and drive the dev
//! routes through the router. See docs/fleet-design.md.

mod common;

use axum::http::StatusCode;
use byonk::assets::AssetLoader;
use byonk::models::{AppConfig, DeviceId};
use byonk::server::create_app_state_with_config;
use byonk::server::AppState;
use common::app::{TestApp, TestResponse};
use std::sync::Arc;

// Under `require_dev`, the admin bearer token is one of the admission paths,
// so the same `Authorization: Bearer secret` the admin tests use admits here.
const AUTH: (&str, &str) = ("Authorization", "Bearer secret");

/// A real on-disk `local` screen repo holding a deck and a static screen, with
/// a config that names both. Returns the `TestApp` and the `AppState` (so a
/// test can seed the per-device `DeckRegistry` the way the device poll path
/// would). The config also sets `admin.token: secret` (the dev bearer path)
/// and a dev username/password (so `require_dev` is "visible" and redirects
/// rather than 404s when unauthenticated).
fn deck_app(dir: &std::path::Path) -> (TestApp, AppState) {
    let screens_dir = dir.join("screens");
    let slides = screens_dir.join("q4").join("slides");
    std::fs::create_dir_all(&slides).expect("create slides dir");
    std::fs::create_dir_all(screens_dir.join("plain")).expect("create plain dir");

    std::fs::write(
        screens_dir.join("byonk-screens.yaml"),
        "name: t\ndescription: d\nauthor: a\nlicense: MIT\n",
    )
    .unwrap();
    std::fs::write(
        screens_dir.join("q4").join("meta.yaml"),
        "title: Q4\ndescription: d\nbyonk: \"0.20\"\ntype: deck\nslides:\n  - title\n  - revenue\n  - thanks\n",
    )
    .unwrap();
    std::fs::write(
        screens_dir.join("q4").join("script.lua"),
        "return { data = { s = params.slide } }\n",
    )
    .unwrap();
    for s in ["title", "revenue", "thanks"] {
        std::fs::write(slides.join(format!("{s}.svg")), "<svg/>").unwrap();
    }
    std::fs::write(
        screens_dir.join("plain").join("meta.yaml"),
        "title: Plain\ndescription: d\nbyonk: \"0.20\"\n",
    )
    .unwrap();
    std::fs::write(screens_dir.join("plain").join("script.lua"), "return {}\n").unwrap();
    std::fs::write(screens_dir.join("plain").join("screen.svg"), "<svg/>").unwrap();

    let config_path = dir.join("config.yaml");
    std::fs::write(
        &config_path,
        "admin:\n  token: secret\n  dev_username: u\n  dev_password: p\ndevices:\n  \"AA:BB:CC:DD:EE:FF\":\n    screen: local/q4\n    name: Kiosk\n  \"11:22:33:44:55:66\":\n    screen: local/plain\n",
    )
    .unwrap();

    let asset_loader = Arc::new(AssetLoader::new(Some(screens_dir), None, Some(config_path)));
    asset_loader
        .seed_if_configured()
        .expect("seed local manifest");
    let config = AppConfig::load_from_assets(&asset_loader).expect("load config");
    let state = create_app_state_with_config(asset_loader, config).expect("state");
    let app = TestApp::from_state(state.clone());
    (app, state)
}

#[tokio::test]
async fn dev_fleet_lists_all_devices() {
    let dir = tempfile::tempdir().unwrap();
    let (app, _state) = deck_app(dir.path());

    let resp = app.get_with_headers("/dev/api/devices", &[AUTH]).await;
    assert_eq!(resp.status, StatusCode::OK);
    let v: serde_json::Value = resp.json();
    assert!(v.is_array());
    // Both configured devices appear (the registry is empty, so these are the
    // "configured but not yet seen" rows, carrying the config key as `mac`).
    let keys: Vec<&str> = v
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["key"].as_str().unwrap())
        .collect();
    assert!(keys.contains(&"AA:BB:CC:DD:EE:FF"), "deck device present");
    assert!(keys.contains(&"11:22:33:44:55:66"), "static device present");
    // The deck device carries its resolved screen and name.
    let kiosk = v
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["key"] == "AA:BB:CC:DD:EE:FF")
        .unwrap();
    assert_eq!(kiosk["screen"], "local/q4");
    assert_eq!(kiosk["name"], "Kiosk");
    // Telemetry is `null` for a never-seen device (present in the shape, no
    // value), and the token is never serialized at all.
    assert!(kiosk["battery_voltage"].is_null());
    assert!(kiosk["last_seen"].is_null());
}

#[tokio::test]
async fn dev_fleet_deck_status_reports_position() {
    let dir = tempfile::tempdir().unwrap();
    let (app, state) = deck_app(dir.path());
    let slides = vec!["title".into(), "revenue".into(), "thanks".into()];
    state
        .deck_registry
        .get_or_init(&DeviceId::new("AA:BB:CC:DD:EE:FF"), &slides)
        .await;

    let resp = app
        .get_with_headers("/dev/api/devices/AA:BB:CC:DD:EE:FF/deck", &[AUTH])
        .await;
    assert_eq!(resp.status, StatusCode::OK);
    let j: serde_json::Value = resp.json();
    assert_eq!(j["is_deck"], true);
    assert_eq!(j["slide_index"], 0);
    assert_eq!(j["slide_count"], 3);
    assert_eq!(j["slide_name"], "title");
}

#[tokio::test]
async fn dev_fleet_deck_status_not_a_deck_for_static() {
    let dir = tempfile::tempdir().unwrap();
    let (app, _state) = deck_app(dir.path());

    let resp = app
        .get_with_headers("/dev/api/devices/11:22:33:44:55:66/deck", &[AUTH])
        .await;
    assert_eq!(resp.status, StatusCode::OK);
    let j: serde_json::Value = resp.json();
    assert_eq!(j["is_deck"], false);
    assert!(j.get("slide_index").is_none());
}

#[tokio::test]
async fn dev_fleet_deck_navigate_advances_and_wraps() {
    let dir = tempfile::tempdir().unwrap();
    let (app, state) = deck_app(dir.path());
    let key = "AA:BB:CC:DD:EE:FF";
    let dev = DeviceId::new(key);
    let slides = vec!["title".into(), "revenue".into(), "thanks".into()];
    state.deck_registry.get_or_init(&dev, &slides).await;

    let path = format!("/dev/api/devices/{key}/deck");
    let j = |r: &TestResponse| r.json::<serde_json::Value>();

    // next: 0 -> 1
    let r = app.post_json(&path, &[AUTH], r#"{"dir":"next"}"#).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(j(&r)["slide_index"], 1);
    assert_eq!(j(&r)["slide_name"], "revenue");
    // end: -> 2
    let r = app.post_json(&path, &[AUTH], r#"{"dir":"end"}"#).await;
    assert_eq!(j(&r)["slide_index"], 2);
    // next wraps: 2 -> 0
    let r = app.post_json(&path, &[AUTH], r#"{"dir":"next"}"#).await;
    assert_eq!(j(&r)["slide_index"], 0);
    // previous wraps: 0 -> 2
    let r = app.post_json(&path, &[AUTH], r#"{"dir":"previous"}"#).await;
    assert_eq!(j(&r)["slide_index"], 2);
}

#[tokio::test]
async fn dev_fleet_deck_requires_login() {
    let dir = tempfile::tempdir().unwrap();
    let (app, _state) = deck_app(dir.path());

    // No credentials: 401 (a `/api/` path answers JSON, not a redirect).
    let r = app
        .post_json(
            "/dev/api/devices/AA:BB:CC:DD:EE:FF/deck",
            &[],
            r#"{"dir":"next"}"#,
        )
        .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);

    // Bad dir: 400 (admitted, but an unknown direction).
    let r = app
        .post_json(
            "/dev/api/devices/AA:BB:CC:DD:EE:FF/deck",
            &[AUTH],
            r#"{"dir":"diagonal"}"#,
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn dev_fleet_device_list_requires_login() {
    let dir = tempfile::tempdir().unwrap();
    let (app, _state) = deck_app(dir.path());

    let r = app.get_with_headers("/dev/api/devices", &[]).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn dev_fleet_screen_repos_lists_handles_with_status() {
    let dir = tempfile::tempdir().unwrap();
    let (app, _state) = deck_app(dir.path());

    // The Fleet screen's repo health strip reuses the existing dev
    // `/dev/api/screen-repos`, which answers `{addon_mode, repos: [...]}`.
    let resp = app.get_with_headers("/dev/api/screen-repos", &[AUTH]).await;
    assert_eq!(resp.status, StatusCode::OK);
    let v: serde_json::Value = resp.json();
    let repos = v["repos"].as_array().expect("repos array");
    // The builtin handle is always present.
    let handles: Vec<&str> = repos
        .iter()
        .map(|r| r["handle"].as_str().unwrap())
        .collect();
    assert!(
        handles.contains(&"byonk-builtin"),
        "builtin screen repo present: {handles:?}"
    );
    // Each repo carries a `status` (the health strip reads it) and a
    // `has_token` boolean; the token itself is never serialized.
    for r in repos {
        assert!(
            r["status"].is_string(),
            "status present and a string: {r:?}"
        );
        assert!(r.get("token").is_none(), "token must not be serialized");
        assert!(r.get("has_token").is_some(), "has_token present");
    }
}

#[tokio::test]
async fn dev_fleet_recover_get_reports_inactive() {
    let dir = tempfile::tempdir().unwrap();
    let (app, _state) = deck_app(dir.path());

    let resp = app
        .get_with_headers("/dev/api/devices/AA:BB:CC:DD:EE:FF/recover", &[AUTH])
        .await;
    assert_eq!(resp.status, StatusCode::OK);
    let j: serde_json::Value = resp.json();
    assert_eq!(j["active"], false);
}

#[tokio::test]
async fn dev_fleet_recover_start_and_cancel() {
    let dir = tempfile::tempdir().unwrap();
    let (app, _state) = deck_app(dir.path());
    let path = "/dev/api/devices/AA:BB:CC:DD:EE:FF/recover";

    // Start a session (default wipes).
    let r = app.post_json(path, &[AUTH], "{}").await;
    assert_eq!(r.status, StatusCode::OK);
    let j: serde_json::Value = r.json();
    assert_eq!(j["active"], true);
    assert!(j["total"].as_u64().unwrap() >= 1);

    // It now reports active.
    let g = app.get_with_headers(path, &[AUTH]).await;
    assert_eq!(g.status, StatusCode::OK);
    assert_eq!(g.json::<serde_json::Value>()["active"], true);

    // Cancel it.
    let c = app.delete(path, &[AUTH]).await;
    assert_eq!(c.status, StatusCode::OK);
    assert_eq!(c.json::<serde_json::Value>()["active"], false);
}
