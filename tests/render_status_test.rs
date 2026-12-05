//! Per-device render status (Fleet screen, Phase 2).
//!
//! A device's poll either renders its screen or fails. The failure is recorded
//! per device (in memory) and exposed on the device list, so the Fleet screen
//! can flag a broken device. These tests cover the exposure end to end:
//!
//! - a device whose screen's script errors at render time shows `last_error` on
//!   `GET /api/admin/devices`;
//! - a device that renders cleanly has no `last_error`.
//!
//! (The registry's own record/clear/per-device behaviour is covered by unit
//! tests in `src/services/render_status.rs`.)

mod common;

use std::sync::Arc;

use byonk::assets::AssetLoader;
use byonk::models::AppConfig;
use byonk::server::{create_app_state_with_config, AppState};
use common::{fixtures, fixtures::macs};

/// Build an admin app whose `DEFAULT` device points at a screen whose Lua
/// script raises at render time, so every poll of that device fails.
fn app_with_erroring_default_screen(dir: &std::path::Path) -> (common::TestApp, AppState) {
    let screens_dir = dir.join("screens");
    std::fs::create_dir_all(&screens_dir).expect("create screens dir");

    // A script that errors at runtime. The pipeline catches the script error
    // and serves an error screen, which is what we want recorded per device.
    std::fs::write(screens_dir.join("boom.lua"), "error(\"boom\")\n").expect("write boom.lua");
    std::fs::write(
        screens_dir.join("boom.svg"),
        r#"<svg xmlns="http://www.w3.org/2000/svg"></svg>"#,
    )
    .expect("write boom.svg");

    let config_path = dir.join("config.yaml");
    // The test device is declared in `devices:` and pointed at the `boom`
    // screen, so its poll goes through the main (registered) render path — the
    // one that records a render error per device — rather than the registration
    // fallback branch, which swallows the error into a built-in screen.
    let yaml = "admin:\n  token: secret\ndevices:\n  AA:BB:CC:DD:EE:FF:\n    screen: boom\nscreens:\n  boom:\n    script: boom.lua\n    template: boom.svg\n";
    std::fs::write(&config_path, yaml).expect("write config.yaml");

    let asset_loader = Arc::new(AssetLoader::new(Some(screens_dir), None, Some(config_path)));
    asset_loader
        .seed_if_configured()
        .expect("seed local manifest");
    let config = AppConfig::load_from_assets(&asset_loader).expect("load config");
    let state = create_app_state_with_config(asset_loader, config).expect("create state");
    // Keep a clone to drive `render_status` directly (the success branch of the
    // display handler); `from_state` consumes the original to build the router.
    let clone = state.clone();
    (common::TestApp::from_state(state), clone)
}

/// A device whose render fails is flagged with a `last_error` on the device
/// list, and it clears once the device renders cleanly.
#[tokio::test]
async fn a_failed_render_is_flagged_on_the_device_list_and_clears_on_success() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (app, state) = app_with_erroring_default_screen(dir.path());

    let mac = "AA:BB:CC:DD:EE:FF";
    let headers = fixtures::display_headers(mac, "any-key");
    let response = app
        .get_with_headers("/api/display", &fixtures::as_str_pairs(&headers))
        .await;
    common::assert_ok(&response);

    // The render failed, so the device list carries the recorded error.
    let list = app
        .get_with_headers("/api/admin/devices", &[("Authorization", "Bearer secret")])
        .await
        .json::<Vec<serde_json::Value>>();
    let ours = list
        .iter()
        .find(|d| d["mac"] == mac)
        .expect("the polled device is on the device list");
    assert!(
        ours["last_error"].is_string() && !ours["last_error"].as_str().unwrap().is_empty(),
        "a failed render should be recorded as last_error; got: {ours}"
    );
    assert!(
        ours["last_error_at"].is_string(),
        "last_error_at should be set alongside last_error; got: {ours}"
    );

    // A successful render clears the recorded error. We can't make the same
    // (still-broken) screen render cleanly, so drive the registry directly the
    // way the display handler does on success, then re-read the list.
    state
        .render_status
        .clear(&byonk::models::DeviceId::new(mac))
        .await;
    let list = app
        .get_with_headers("/api/admin/devices", &[("Authorization", "Bearer secret")])
        .await
        .json::<Vec<serde_json::Value>>();
    let ours = list
        .iter()
        .find(|d| d["mac"] == mac)
        .expect("the polled device is on the device list");
    assert!(
        ours.get("last_error").is_none(),
        "a cleared error should be absent from the list; got: {ours}"
    );
}

/// A device that renders cleanly has no `last_error` on the device list.
#[tokio::test]
async fn a_device_that_renders_cleanly_has_no_last_error() {
    let app = common::TestApp::new_admin("secret");

    // Register a device that resolves to a working built-in screen and poll it.
    let mac = macs::HELLO_DEVICE;
    let api_key = app.register_device(mac).await;
    let headers = fixtures::display_headers(mac, &api_key);
    let response = app
        .get_with_headers("/api/display", &fixtures::as_str_pairs(&headers))
        .await;
    common::assert_ok(&response);
    common::assert_valid_display_response(&response);

    let list = app
        .get_with_headers("/api/admin/devices", &[("Authorization", "Bearer secret")])
        .await
        .json::<Vec<serde_json::Value>>();
    let ours = list
        .iter()
        .find(|d| d["mac"] == mac)
        .expect("the polled device is on the device list");

    assert!(
        ours.get("last_error").is_none(),
        "a clean render should leave no last_error; got: {ours}"
    );
    assert!(
        ours.get("last_error_at").is_none(),
        "last_error_at should be absent alongside a clean render; got: {ours}"
    );
}
