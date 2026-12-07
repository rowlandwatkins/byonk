//! Mirror: a public, full-colour SVG view of a physical device's current
//! screen/deck, keyed by device key.
//!
//! - the page route serves the mirror viewer HTML;
//! - the image endpoint returns a full-colour render with the
//!   `X-Byonk-Kiosk-Refresh` header;
//! - deck navigation via the mirror endpoint advances the same deck state
//!   the Fleet pane uses (so the mirror and the Fleet pane stay in lockstep);
//! - an unknown device key is a 404.

mod common;

use axum::http::StatusCode;
use byonk::assets::AssetLoader;
use byonk::models::AppConfig;
use byonk::server::{create_app_state_with_config, AppState};
use common::TestApp;
use std::sync::Arc;
use tempfile::TempDir;

const KEY_ENC: &str = "AA%3ABB%3ACC%3ADD%3AEE%3AFF";

/// Build an app with a `hello` screen and a physical device on it.
fn app_with_mirror(dir: &TempDir) -> (TestApp, AppState) {
    let screens_dir = dir.path().join("screens");
    std::fs::create_dir_all(screens_dir.join("hello")).expect("create hello dir");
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

    let config_path = dir.path().join("config.yaml");
    std::fs::write(
        &config_path,
        "admin:\n  token: secret\ndevice_id: 00000000-0000-0000-0000-000000000001\ndevices:\n  AA:BB:CC:DD:EE:FF:\n    name: My TRMNL\n    screen: local/hello\n",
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

#[tokio::test]
async fn the_page_route_serves_the_mirror_viewer_html() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (app, _state) = app_with_mirror(&dir);
    let resp = app.get(&format!("/mirror/{KEY_ENC}")).await;
    assert_eq!(resp.status, StatusCode::OK);
    let body = resp.text();
    assert!(body.contains("My TRMNL"));
    // The device key is injected URL-encoded into the page's JS.
    // The device key is injected as a JSON string into the page's JS.
    assert!(body.contains("\"AA:BB:CC:DD:EE:FF\""));
}

#[tokio::test]
async fn the_image_endpoint_renders_the_device_screen() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (app, _state) = app_with_mirror(&dir);
    let resp = app
        .get(&format!("/mirror/image/{KEY_ENC}"))
        .await;
    assert_eq!(resp.status, StatusCode::OK);
    assert!(resp
        .headers
        .get("content-type")
        .is_some_and(|v| v.to_str().unwrap().starts_with("image/")));
    // The refresh header is set by the kiosk render pipeline.
    assert!(resp.headers.get("x-byonk-kiosk-refresh").is_some());
}

#[tokio::test]
async fn an_unknown_device_key_is_a_404() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (app, _state) = app_with_mirror(&dir);
    let resp = app.get("/mirror/NO%3ASUCH%3ADEVICE").await;
    assert_eq!(resp.status, StatusCode::NOT_FOUND);

    let resp = app.get("/mirror/image/NO%3ASUCH%3ADEVICE").await;
    assert_eq!(resp.status, StatusCode::NOT_FOUND);

    let resp = app.get("/mirror/NO%3ASUCH%3ADEVICE/deck").await;
    assert_eq!(resp.status, StatusCode::NOT_FOUND);
}

/// A mirror deck navigates the same shared deck state the Fleet pane uses.
#[tokio::test]
async fn a_mirror_deck_navigates_the_shared_deck_state() {
    let dir = tempfile::tempdir().expect("tempdir");
    let screens_dir = dir.path().join("screens");

    // A two-slide deck (flat slide SVGs, same layout as the kiosk deck test).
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

    let config_path = dir.path().join("config.yaml");
    std::fs::write(
        &config_path,
        "admin:\n  token: secret\ndevice_id: 00000000-0000-0000-0000-000000000001\ndevices:\n  AA:BB:CC:DD:EE:FF:\n    name: Deck TRMNL\n    screen: local/deck\n",
    )
    .unwrap();

    let asset_loader = Arc::new(AssetLoader::new(Some(screens_dir), None, Some(config_path)));
    asset_loader
        .seed_if_configured()
        .expect("seed local manifest");
    let config = AppConfig::load_from_assets(&asset_loader).expect("load config");
    let state = create_app_state_with_config(asset_loader, config).expect("create state");
    let app = TestApp::from_state(state.clone());

    // Initial deck status: slide 0 of 2.
    let resp = app.get(&format!("/mirror/{KEY_ENC}/deck")).await;
    assert_eq!(resp.status, StatusCode::OK);
    let body: serde_json::Value = resp.json();
    assert_eq!(body["is_deck"], true, "the device's screen is a deck");
    assert_eq!(body["slide_index"], 0, "the deck starts on the first slide");
    assert_eq!(body["slide_count"], 2);

    // Navigate to the next slide.
    let resp = app
        .post_json(&format!("/mirror/{KEY_ENC}/deck"), &[], r#"{"dir":"next"}"#)
        .await;
    assert_eq!(resp.status, StatusCode::OK);
    let body: serde_json::Value = resp.json();
    assert_eq!(body["slide_index"], 1, "next advances to slide 1");

    // The deck status reflects the navigation.
    let resp = app.get(&format!("/mirror/{KEY_ENC}/deck")).await;
    let body: serde_json::Value = resp.json();
    assert_eq!(body["slide_index"], 1);
}
