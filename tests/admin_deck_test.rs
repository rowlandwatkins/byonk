//! Integration tests for the admin deck endpoints
//! (`GET`/`POST /api/admin/devices/{key}/deck`).
//!
//! The device-facing `/api/deck/*` is keyed by the device's own MAC and
//! `Access-Token`; the admin deck endpoints are the bearer-token counterpart
//! the Home Assistant add-on uses, keyed by the config key. These tests wire a
//! real on-disk `local` screen repo with a deck and a static screen, then drive
//! both endpoints through the router.

mod common;

use axum::http::StatusCode;
use byonk::assets::AssetLoader;
use byonk::models::{AppConfig, DeviceId};
use byonk::server::{create_app_state_with_config, AppState};
use byonk::services::deck_state::NavigateDir;
use common::app::{TestApp, TestResponse};
use std::sync::Arc;

const AUTH: (&str, &str) = ("Authorization", "Bearer secret");

/// Build a router over a real config file whose `local` repo holds a deck and
/// a static screen. Returns the router, a `TestApp` (for auth'd requests), and
/// the `AppState` (so a test can seed the per-device `DeckRegistry` the way the
/// device poll path would).
fn deck_app(dir: &std::path::Path) -> (TestApp, AppState) {
    let screens_dir = dir.join("screens");
    let slides = screens_dir.join("q4").join("slides");
    std::fs::create_dir_all(&slides).expect("create slides dir");
    std::fs::create_dir_all(screens_dir.join("plain")).expect("create plain dir");

    // Writable `local` repo: a manifest plus a deck and a static screen.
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
        "admin:\n  token: secret\ndevices:\n  \"AA:BB:CC:DD:EE:FF\":\n    screen: local/q4\n  \"11:22:33:44:55:66\":\n    screen: local/plain\n",
    )
    .unwrap();

    let asset_loader = Arc::new(AssetLoader::new(Some(screens_dir), None, Some(config_path)));
    // Mirrors production wiring: seed the `local` manifest so the handle
    // registers (a no-op here, the manifest already exists).
    asset_loader
        .seed_if_configured()
        .expect("seed local manifest");
    let config = AppConfig::load_from_assets(&asset_loader).expect("load config");
    let state = create_app_state_with_config(asset_loader, config).expect("state");
    let app = TestApp::from_state(state.clone());
    (app, state)
}

#[tokio::test]
async fn admin_deck_status_reports_position_after_init() {
    let dir = tempfile::tempdir().unwrap();
    let (app, state) = deck_app(dir.path());
    // The device has polled once: its deck state is initialised to slide 0.
    let slides = vec!["title".into(), "revenue".into(), "thanks".into()];
    state
        .deck_registry
        .get_or_init(&DeviceId::new("AA:BB:CC:DD:EE:FF"), &slides)
        .await;

    let resp = app
        .get_with_headers("/api/admin/devices/AA:BB:CC:DD:EE:FF/deck", &[AUTH])
        .await;
    assert_eq!(resp.status, StatusCode::OK);
    let j: serde_json::Value = resp.json();
    assert_eq!(j["is_deck"], true);
    assert_eq!(j["slide_index"], 0);
    assert_eq!(j["slide_count"], 3);
    assert_eq!(j["slide_name"], "title");
}

#[tokio::test]
async fn admin_deck_status_is_not_a_deck_for_static_screen() {
    let dir = tempfile::tempdir().unwrap();
    let (app, _state) = deck_app(dir.path());

    let resp = app
        .get_with_headers("/api/admin/devices/11:22:33:44:55:66/deck", &[AUTH])
        .await;
    assert_eq!(resp.status, StatusCode::OK);
    let j: serde_json::Value = resp.json();
    assert_eq!(j["is_deck"], false);
    assert!(
        j.get("slide_index").is_none(),
        "no slide fields for a non-deck"
    );
}

#[tokio::test]
async fn admin_deck_navigate_advances_and_wraps() {
    let dir = tempfile::tempdir().unwrap();
    let (app, state) = deck_app(dir.path());
    let key = "AA:BB:CC:DD:EE:FF";
    let dev = DeviceId::new(key);
    let slides = vec!["title".into(), "revenue".into(), "thanks".into()];
    state.deck_registry.get_or_init(&dev, &slides).await;

    let path = format!("/api/admin/devices/{key}/deck");
    let j = |r: &TestResponse| {
        let v: serde_json::Value = r.json();
        v
    };

    // next: 0 -> 1
    let r = app.post_json(&path, &[AUTH], r#"{"dir":"next"}"#).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(j(&r)["slide_index"], 1);
    assert_eq!(j(&r)["slide_name"], "revenue");

    // end: -> 2
    let r = app.post_json(&path, &[AUTH], r#"{"dir":"end"}"#).await;
    assert_eq!(j(&r)["slide_index"], 2);
    assert_eq!(j(&r)["slide_name"], "thanks");

    // next wraps: 2 -> 0
    let r = app.post_json(&path, &[AUTH], r#"{"dir":"next"}"#).await;
    assert_eq!(j(&r)["slide_index"], 0);
    assert_eq!(j(&r)["slide_name"], "title");

    // previous wraps: 0 -> 2
    let r = app.post_json(&path, &[AUTH], r#"{"dir":"previous"}"#).await;
    assert_eq!(j(&r)["slide_index"], 2);
}

#[tokio::test]
async fn admin_deck_navigate_requires_auth_and_rejects_bad_dir() {
    let dir = tempfile::tempdir().unwrap();
    let (app, _state) = deck_app(dir.path());

    // No token: 401.
    let r = app
        .post_json(
            "/api/admin/devices/AA:BB:CC:DD:EE:FF/deck",
            &[],
            r#"{"dir":"next"}"#,
        )
        .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);

    // Bad dir: 400.
    let r = app
        .post_json(
            "/api/admin/devices/AA:BB:CC:DD:EE:FF/deck",
            &[AUTH],
            r#"{"dir":"diagonal"}"#,
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn admin_deck_navigate_of_non_deck_is_404() {
    let dir = tempfile::tempdir().unwrap();
    let (app, _state) = deck_app(dir.path());

    let r = app
        .post_json(
            "/api/admin/devices/11:22:33:44:55:66/deck",
            &[AUTH],
            r#"{"dir":"next"}"#,
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn admin_screens_list_carries_deck_type_and_slides() {
    let dir = tempfile::tempdir().unwrap();
    let (app, _state) = deck_app(dir.path());

    let resp = app.get_with_headers("/api/admin/screens", &[AUTH]).await;
    assert_eq!(resp.status, StatusCode::OK);
    let j: serde_json::Value = resp.json();

    // Flatten the grouped screens.
    let mut found_deck = false;
    let mut found_static = false;
    for repo in j["screen_repos"].as_array().unwrap() {
        for s in repo["screens"].as_array().unwrap() {
            match s["ref"].as_str().unwrap() {
                "local/q4" => {
                    found_deck = true;
                    assert_eq!(s["type"], "deck");
                    let slides: Vec<String> = s["slides"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|v| v.as_str().unwrap().to_string())
                        .collect();
                    assert_eq!(slides, vec!["title", "revenue", "thanks"]);
                }
                "local/plain" => {
                    found_static = true;
                    assert_eq!(s["type"], "static");
                    assert_eq!(s["slides"].as_array().unwrap().len(), 0);
                }
                _ => {}
            }
        }
    }
    assert!(found_deck, "deck screen should be listed");
    assert!(found_static, "static screen should be listed");
}

/// The admin endpoints and the device poll path share one `DeckRegistry` slot
/// per device key: a navigation made via the admin API is visible to a status
/// read made via the device-facing `/api/deck/status`.
#[tokio::test]
async fn admin_navigation_is_visible_to_the_device_path() {
    let dir = tempfile::tempdir().unwrap();
    let (app, state) = deck_app(dir.path());
    let key = "AA:BB:CC:DD:EE:FF";
    let dev = DeviceId::new(key);
    let slides = vec!["title".into(), "revenue".into(), "thanks".into()];
    state.deck_registry.get_or_init(&dev, &slides).await;

    // Navigate via the admin API (next -> 1).
    let r = app
        .post_json(
            "/api/admin/devices/AA:BB:CC:DD:EE:FF/deck",
            &[AUTH],
            r#"{"dir":"next"}"#,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK);

    // The device path reads the same slot: it now sees slide 1.
    let st = state.deck_registry.get(&dev).await.unwrap();
    assert_eq!(st.slide_index, 1);
    // And the shared navigate primitive the device path uses agrees.
    let st2 = state
        .deck_registry
        .navigate(&dev, NavigateDir::Next)
        .await
        .unwrap();
    assert_eq!(st2.slide_index, 2);
}
