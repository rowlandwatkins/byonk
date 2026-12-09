//! Integration tests for PA announcements.
mod common;
use common::app::TestApp;

/// Trigger a PA announcement and verify the kiosk renders the PA screen.
#[tokio::test]
async fn pa_announcement_overrides_kiosk_screen() {
    // Create a test app with a kiosk device
    let dir = tempfile::tempdir().unwrap();
    let (app, _config_path) = TestApp::new_with_config_yaml(
        r#"
admin:
  token: secret
devices:
  kiosk-test:
    kind: kiosk
    token: test-token
    screen: byonk-builtin/calibration/grey
"#,
        dir.path(),
    );

    // First, verify the kiosk renders the normal screen (not PA)
    let resp = app.get("/k/image/test-token").await;
    assert_eq!(resp.status, axum::http::StatusCode::OK);
    let body = String::from_utf8_lossy(&resp.body);
    assert!(
        !body.contains("PA ANNOUNCEMENT"),
        "should not show PA before triggering: {body}"
    );

    // Trigger a PA announcement
    let pa_resp = app
        .post_json(
            "/api/admin/devices/kiosk-test/pa",
            &[("Authorization", "Bearer secret")],
            r#"{"message": "Emergency broadcast", "duration": 60}"#,
        )
        .await;
    assert_eq!(
        pa_resp.status,
        axum::http::StatusCode::OK,
        "PA trigger failed: {:?}",
        pa_resp.body
    );

    // Now verify the kiosk renders the PA screen
    let resp = app.get("/k/image/test-token").await;
    assert_eq!(resp.status, axum::http::StatusCode::OK);
    let body = String::from_utf8_lossy(&resp.body);
    assert!(
        body.contains("PA ANNOUNCEMENT"),
        "should show PA after triggering, got: {}",
        &body[..body.len().min(500)]
    );
    assert!(
        body.contains("Emergency broadcast"),
        "should show the message text"
    );

    // Clear the PA
    let clear_resp = app
        .delete(
            "/api/admin/devices/kiosk-test/pa",
            &[("Authorization", "Bearer secret")],
        )
        .await;
    assert_eq!(clear_resp.status, axum::http::StatusCode::NO_CONTENT);

    // Verify the kiosk renders the normal screen again
    let resp = app.get("/k/image/test-token").await;
    assert_eq!(resp.status, axum::http::StatusCode::OK);
    let body = String::from_utf8_lossy(&resp.body);
    assert!(
        !body.contains("PA ANNOUNCEMENT"),
        "should not show PA after clearing"
    );
}

/// The PA endpoint validates the message.
#[tokio::test]
async fn pa_announcement_validates_message() {
    let dir = tempfile::tempdir().unwrap();
    let (app, _config_path) = TestApp::new_with_config_yaml(
        r#"
admin:
  token: secret
devices:
  kiosk-test:
    kind: kiosk
    token: test-token
    screen: byonk-builtin/calibration/grey
"#,
        dir.path(),
    );

    // Empty message is rejected
    let resp = app
        .post_json(
            "/api/admin/devices/kiosk-test/pa",
            &[("Authorization", "Bearer secret")],
            r#"{"message": "", "duration": 60}"#,
        )
        .await;
    assert_eq!(resp.status, axum::http::StatusCode::BAD_REQUEST);

    // Too-long message is rejected
    let long_msg = "a".repeat(300);
    let body = format!(r#"{{"message": "{}", "duration": 60}}"#, long_msg);
    let resp = app
        .post_json(
            "/api/admin/devices/kiosk-test/pa",
            &[("Authorization", "Bearer secret")],
            &body,
        )
        .await;
    assert_eq!(resp.status, axum::http::StatusCode::BAD_REQUEST);
}

/// A PA announcement overrides the **physical TRMNL device**'s render path too
/// (not just kiosks): while a PA is active the device's `/api/display` poll
/// serves the PA screen instead of its configured screen, and the content hash
/// changes; after the PA clears it reverts.
#[tokio::test]
async fn pa_announcement_overrides_trmnl_screen() {
    let dir = tempfile::tempdir().unwrap();
    let (app, _config_path) = TestApp::new_with_config_yaml(
        r#"
admin:
  token: secret
devices:
  AA:BB:CC:DD:EE:FF:
    screen: byonk-builtin/calibration/grey
"#,
        dir.path(),
    );

    use common::fixtures;

    let mac = "AA:BB:CC:DD:EE:FF";
    let display_headers = fixtures::display_headers(mac, "any-key");
    let headers = fixtures::as_str_pairs(&display_headers);

    /// Poll the device and return the content hash from the image URL.
    async fn poll_hash(app: &TestApp, headers: &[(&str, &str)]) -> Option<String> {
        let resp = app.get_with_headers("/api/display", headers).await;
        assert_eq!(
            resp.status,
            axum::http::StatusCode::OK,
            "display poll failed"
        );
        let json: serde_json::Value =
            serde_json::from_slice(&resp.body).expect("display response is JSON");
        // The image URL is `http://host/api/image/{hash}.png`; pull out the hash.
        json.get("image_url")
            .and_then(|c| c.as_str())
            .and_then(|url| url.rsplit('/').next())
            .and_then(|s| s.strip_suffix(".png"))
            .map(|s| s.to_string())
    }

    // 1. Normal render (no PA).
    let hash_normal = poll_hash(&app, &headers).await;
    assert!(
        hash_normal.is_some(),
        "expected a content hash on first poll"
    );

    // 2. Trigger a PA for this device (keyed by its MAC, which is the config key).
    let pa_resp = app
        .post_json(
            "/api/admin/devices/AA:BB:CC:DD:EE:FF/pa",
            &[("Authorization", "Bearer secret")],
            r#"{"message": "Kitchen door", "duration": 60}"#,
        )
        .await;
    assert_eq!(
        pa_resp.status,
        axum::http::StatusCode::OK,
        "PA trigger failed: {:?}",
        pa_resp.body
    );

    // 3. Re-poll: the PA screen should be served, so the content hash differs.
    let hash_pa = poll_hash(&app, &headers).await;
    assert!(
        hash_pa.is_some(),
        "expected a content hash while PA is active"
    );
    assert_ne!(
        hash_pa, hash_normal,
        "PA active: the device should render the PA screen (different content hash)"
    );

    // 4. Clear the PA and re-poll: it should revert to the normal content.
    let clear_resp = app
        .delete(
            "/api/admin/devices/AA:BB:CC:DD:EE:FF/pa",
            &[("Authorization", "Bearer secret")],
        )
        .await;
    assert_eq!(clear_resp.status, axum::http::StatusCode::NO_CONTENT);

    let hash_after = poll_hash(&app, &headers).await;
    assert_eq!(
        hash_after, hash_normal,
        "after clearing the PA the device should render its normal screen again"
    );
}

/// A PA triggered under a **registration-code spelling** that differs from the
/// device's stored config key still reaches the physical TRMNL device that
/// polls with its **MAC**.
///
/// The device is configured under its *un-hyphenated* registration code, so
/// `device_entry_key` resolves to that un-hyphenated form. The PA is triggered
/// under the *hyphenated* spelling (the other canonical form the code can be
/// written in) — which is neither the config key nor the MAC, so a lookup that
/// only tries the config key and the MAC would miss it. The display handler
/// resolves the polling device against the full candidate set (MAC, config
/// key, and every registration-code spelling) so the panel shows the PA.
#[tokio::test]
async fn pa_announcement_triggered_by_code_reaches_mac_polling_device() {
    use byonk::models::ApiKey;
    use common::fixtures;

    // A fixed API key with a MAC the config does *not* list; the device is
    // keyed by the registration code derived from this key.
    let api_key = "code-configured-device-key";
    let mac = "11:22:33:44:55:66";
    let code = ApiKey::new(api_key).registration_code();
    let hyphenated = format!("{}-{}", &code[..5], &code[5..]);
    // The two code spellings must be distinct, and neither may equal the MAC,
    // or the test would not isolate the spelling-resolution path.
    assert_ne!(
        hyphenated.to_uppercase(),
        code,
        "test precondition: the hyphenated and un-hyphenated spellings must differ"
    );
    assert_ne!(
        hyphenated.to_uppercase(),
        mac,
        "test precondition: the config key (code) must differ from the MAC"
    );

    let dir = tempfile::tempdir().unwrap();
    // `registration.enabled` defaults to true; the device is registered because
    // its config entry is found by code. Configured under the UN-HYPHENATED
    // code so `device_entry_key` resolves to that form; the PA is triggered
    // under the HYPHENATED spelling to force the spelling candidates.
    let yaml = format!(
        "admin:\n  token: secret\ndevices:\n  {code}:\n    screen: byonk-builtin/calibration/grey\n"
    );
    let (app, _config_path) = TestApp::new_with_config_yaml(&yaml, dir.path());

    let display_headers = fixtures::display_headers(mac, api_key);
    let headers = fixtures::as_str_pairs(&display_headers);

    /// Poll the device and return the content hash from the image URL.
    async fn poll_hash(app: &TestApp, headers: &[(&str, &str)]) -> Option<String> {
        let resp = app.get_with_headers("/api/display", headers).await;
        assert_eq!(
            resp.status,
            axum::http::StatusCode::OK,
            "display poll failed"
        );
        let json: serde_json::Value =
            serde_json::from_slice(&resp.body).expect("display response is JSON");
        json.get("image_url")
            .and_then(|c| c.as_str())
            .and_then(|url| url.rsplit('/').next())
            .and_then(|s| s.strip_suffix(".png"))
            .map(|s| s.to_string())
    }

    // 1. Normal render (no PA) — the device must be registered (served its
    //    configured screen, not the registration screen).
    let hash_normal = poll_hash(&app, &headers).await;
    assert!(
        hash_normal.is_some(),
        "expected a content hash on first poll"
    );

    // 2. Trigger a PA under the **hyphenated** code spelling — the other
    //    canonical form, which is neither the stored config key (un-hyphenated)
    //    nor the MAC, so only the spelling candidates can resolve it.
    let pa_resp = app
        .post_json(
            &format!("/api/admin/devices/{hyphenated}/pa"),
            &[("Authorization", "Bearer secret")],
            r#"{"message": "Gate is open", "duration": 60}"#,
        )
        .await;
    assert_eq!(
        pa_resp.status,
        axum::http::StatusCode::OK,
        "PA trigger under the hyphenated code failed: {:?}",
        pa_resp.body
    );

    // 3. Re-poll by **MAC**: the PA screen should be served, so the hash differs.
    let hash_pa = poll_hash(&app, &headers).await;
    assert!(
        hash_pa.is_some(),
        "expected a content hash while PA is active"
    );
    assert_ne!(
        hash_pa, hash_normal,
        "PA triggered under the code key must still override the panel that \
         polls by MAC (different content hash)"
    );
}

/// Clearing a PA for a device with no active PA is a no-op (204).
#[tokio::test]
async fn pa_clear_without_active_pa() {
    let dir = tempfile::tempdir().unwrap();
    let (app, _config_path) = TestApp::new_with_config_yaml(
        r#"
admin:
  token: secret
devices:
  kiosk-test:
    kind: kiosk
    token: test-token
    screen: byonk-builtin/calibration/grey
"#,
        dir.path(),
    );

    let resp = app
        .delete(
            "/api/admin/devices/kiosk-test/pa",
            &[("Authorization", "Bearer secret")],
        )
        .await;
    assert_eq!(resp.status, axum::http::StatusCode::NO_CONTENT);
}
