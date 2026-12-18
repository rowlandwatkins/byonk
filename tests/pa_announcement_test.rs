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

    // 4. The fleet roll-call's current-screen SVG feed resolves the same PA
    //    under the alternate spelling too (it looks up the device by MAC, while
    //    the PA was filed under the hyphenated code).
    let current = app
        .get_with_headers(
            &format!("/api/admin/devices/{mac}/current-screen.svg"),
            &[("Authorization", "Bearer secret")],
        )
        .await;
    assert_eq!(
        current.status,
        axum::http::StatusCode::OK,
        "current-screen endpoint failed for PA under alternate spelling"
    );
    let body = String::from_utf8_lossy(&current.body);
    assert!(
        body.contains("PA ANNOUNCEMENT") && body.contains("Gate is open"),
        "the current-screen SVG must render the PA filed under the alternate code spelling; got: {}",
        &body[..body.len().min(500)]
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

/// A broadcast reaches **every** device the Fleet list reports — a kiosk and a
/// physical TRMNL device alike — and every one of them renders the PA screen.
/// After a fleet-wide clear, all revert to their normal screens.
#[tokio::test]
async fn pa_broadcast_reaches_all_devices() {
    // A kiosk (keyed by label) and a physical TRMNL (keyed by MAC) so the
    // broadcast covers both device kinds.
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
  AA:BB:CC:DD:EE:FF:
    screen: byonk-builtin/calibration/grey
"#,
        dir.path(),
    );
    let auth: &[(&str, &str)] = &[("Authorization", "Bearer secret")];

    use common::fixtures;
    let display_headers = fixtures::display_headers("AA:BB:CC:DD:EE:FF", "test-physical-key");
    let d_headers = fixtures::as_str_pairs(&display_headers);

    /// Poll the physical device and return the content hash from the image URL.
    async fn poll_hash(app: &TestApp, headers: &[(&str, &str)]) -> Option<String> {
        let resp = app.get_with_headers("/api/display", headers).await;
        assert_eq!(
            resp.status,
            axum::http::StatusCode::OK,
            "display poll failed"
        );
        let json: serde_json::Value = serde_json::from_slice(&resp.body).expect("JSON");
        json.get("image_url")
            .and_then(|c| c.as_str())
            .and_then(|url| url.rsplit('/').next())
            .and_then(|s| s.strip_suffix(".png"))
            .map(|s| s.to_string())
    }

    // Before the broadcast, neither device shows a PA. Capture the TRMNL's
    // normal content hash first (it must be taken BEFORE the broadcast, or the
    // PA would already be active and the "normal" hash would be the PA's).
    let kiosk_before =
        String::from_utf8_lossy(&app.get("/k/image/test-token").await.body).into_owned();
    assert!(
        !kiosk_before.contains("PA ANNOUNCEMENT"),
        "no PA before broadcast"
    );
    let trmnl_normal = poll_hash(&app, &d_headers).await;
    assert!(
        trmnl_normal.is_some(),
        "expected a content hash before broadcast"
    );

    // Broadcast a PA to all devices.
    let resp = app
        .post_json(
            "/api/admin/pa/broadcast",
            auth,
            r#"{"message": "All clear, stand by", "duration": 60}"#,
        )
        .await;
    assert_eq!(
        resp.status,
        axum::http::StatusCode::OK,
        "broadcast failed: {:?}",
        resp.body
    );
    let json: serde_json::Value = serde_json::from_slice(&resp.body).expect("JSON");
    // The response reports the devices reached — both the kiosk and the TRMNL.
    assert_eq!(
        json["count"].as_u64(),
        Some(2),
        "expected 2 devices: {json}"
    );
    let keys: Vec<&str> = json["device_keys"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|v| v.as_str())
        .collect();
    assert!(
        keys.contains(&"kiosk-test") && keys.contains(&"AA:BB:CC:DD:EE:FF"),
        "broadcast should cover both device kinds, got: {keys:?}"
    );

    // The kiosk now renders the PA screen with the broadcast message.
    let kiosk_pa = String::from_utf8_lossy(&app.get("/k/image/test-token").await.body).into_owned();
    assert!(
        kiosk_pa.contains("PA ANNOUNCEMENT"),
        "kiosk should show the broadcast PA"
    );
    assert!(
        kiosk_pa.contains("All clear, stand by"),
        "kiosk should show the broadcast message"
    );

    // The physical TRMNL's display render serves the PA screen too: its content
    // hash differs from the normal render while the broadcast is active.
    let trmnl_pa = poll_hash(&app, &d_headers).await;
    assert!(
        trmnl_pa.is_some(),
        "expected a content hash while the broadcast is active"
    );
    assert_ne!(
        trmnl_pa, trmnl_normal,
        "broadcast active: the physical TRMNL should render the PA screen (different content hash)"
    );

    // Fleet-wide clear: both devices revert.
    let clear_resp = app.delete("/api/admin/pa/broadcast", auth).await;
    assert_eq!(clear_resp.status, axum::http::StatusCode::NO_CONTENT);

    let kiosk_after =
        String::from_utf8_lossy(&app.get("/k/image/test-token").await.body).into_owned();
    assert!(
        !kiosk_after.contains("PA ANNOUNCEMENT"),
        "kiosk should revert after the fleet-wide clear"
    );
}

/// The broadcast endpoint validates the message the same way the per-device
/// endpoint does: empty and over-length messages are rejected with 400.
#[tokio::test]
async fn pa_broadcast_validates_message() {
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
    let auth: &[(&str, &str)] = &[("Authorization", "Bearer secret")];

    // Empty message
    let resp = app
        .post_json(
            "/api/admin/pa/broadcast",
            auth,
            r#"{"message": "", "duration": 60}"#,
        )
        .await;
    assert_eq!(resp.status, axum::http::StatusCode::BAD_REQUEST);

    // Over-length message
    let long_msg = "a".repeat(300);
    let body = format!(r#"{{"message": "{}", "duration": 60}}"#, long_msg);
    let resp = app.post_json("/api/admin/pa/broadcast", auth, &body).await;
    assert_eq!(resp.status, axum::http::StatusCode::BAD_REQUEST);
}

/// Broadcasting with no configured devices is a 400 (there is nothing to
/// reach) rather than a silent no-op that reports success.
#[tokio::test]
async fn pa_broadcast_with_no_devices_is_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let (app, _config_path) = TestApp::new_with_config_yaml(
        r#"
admin:
  token: secret
devices: {}
"#,
        dir.path(),
    );
    let auth: &[(&str, &str)] = &[("Authorization", "Bearer secret")];

    let resp = app
        .post_json(
            "/api/admin/pa/broadcast",
            auth,
            r#"{"message": "hello", "duration": 60}"#,
        )
        .await;
    assert_eq!(resp.status, axum::http::StatusCode::BAD_REQUEST);
    let body = String::from_utf8_lossy(&resp.body);
    assert!(
        body.contains("no devices"),
        "should explain there is nothing to broadcast to: {body}"
    );
}

/// A broadcast sets a PA on the device list for **every** device, so the Fleet
/// UI's per-card banners and the fleet-wide header banner both light up. The
/// device list reports `pa_message` / `pa_remaining_secs` for each device after
/// a broadcast.
#[tokio::test]
async fn pa_broadcast_sets_pa_state_on_device_list() {
    let dir = tempfile::tempdir().unwrap();
    let (app, _config_path) = TestApp::new_with_config_yaml(
        r#"
admin:
  token: secret
devices:
  kiosk-a:
    kind: kiosk
    token: token-a
    screen: byonk-builtin/calibration/grey
  kiosk-b:
    kind: kiosk
    token: token-b
    screen: byonk-builtin/calibration/grey
"#,
        dir.path(),
    );
    let auth: &[(&str, &str)] = &[("Authorization", "Bearer secret")];

    let resp = app
        .post_json(
            "/api/admin/pa/broadcast",
            auth,
            r#"{"message": "Fleet test", "duration": 60}"#,
        )
        .await;
    assert_eq!(resp.status, axum::http::StatusCode::OK);

    // The device list now reports a PA for both devices.
    let list_resp = app.get_with_headers("/api/admin/devices", auth).await;
    assert_eq!(list_resp.status, axum::http::StatusCode::OK);
    let devices: Vec<serde_json::Value> =
        serde_json::from_slice(&list_resp.body).expect("device list JSON");
    let with_pa = devices
        .iter()
        .filter(|d| d["pa_message"].as_str() == Some("Fleet test"))
        .count();
    assert_eq!(
        with_pa, 2,
        "both devices should carry the broadcast PA, got: {devices:?}"
    );

    // A fleet-wide clear removes it from both.
    let clear_resp = app.delete("/api/admin/pa/broadcast", auth).await;
    assert_eq!(clear_resp.status, axum::http::StatusCode::NO_CONTENT);
    let list_resp = app.get_with_headers("/api/admin/devices", auth).await;
    let devices: Vec<serde_json::Value> =
        serde_json::from_slice(&list_resp.body).expect("device list JSON");
    let still_pa = devices
        .iter()
        .filter(|d| d["pa_message"].is_string())
        .count();
    assert_eq!(still_pa, 0, "no device should carry a PA after the clear");
}

/// The PA 200-character limit counts characters, not bytes: a 200-character
/// accented/emoji message is accepted, 201 is rejected.
#[tokio::test]
async fn pa_message_limit_counts_characters_not_bytes() {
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
    let headers = [("Authorization", "Bearer secret")];

    let ok_msg = "é".repeat(200);
    let body = serde_json::json!({"message": ok_msg, "duration": 10}).to_string();
    let resp = app
        .post_json("/api/admin/devices/kiosk-test/pa", &headers, &body)
        .await;
    assert_eq!(
        resp.status,
        axum::http::StatusCode::OK,
        "200 chars in 400 bytes should be accepted"
    );

    let too_long = serde_json::json!({"message": "é".repeat(201), "duration": 10}).to_string();
    let resp = app
        .post_json("/api/admin/devices/kiosk-test/pa", &headers, &too_long)
        .await;
    assert_eq!(
        resp.status,
        axum::http::StatusCode::BAD_REQUEST,
        "201 chars should be rejected"
    );
}

/// A long unbroken word wraps into a few chunks rather than producing one line
/// per character (and multibyte text must not be split mid-codepoint).
#[tokio::test]
async fn pa_long_word_wraps_into_chunks() {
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
    let headers = [("Authorization", "Bearer secret")];
    let body = serde_json::json!({"message": "A".repeat(100), "duration": 60}).to_string();
    let resp = app
        .post_json("/api/admin/devices/kiosk-test/pa", &headers, &body)
        .await;
    assert_eq!(resp.status, axum::http::StatusCode::OK);

    let resp = app.get("/k/image/test-token").await;
    assert_eq!(resp.status, axum::http::StatusCode::OK);
    let svg = String::from_utf8(resp.body).expect("SVG is valid UTF-8");
    let tspans = svg.matches("<tspan").count();
    assert!(
        (2..=12).contains(&tspans),
        "100-char word should wrap into a handful of lines, got {tspans} tspans"
    );

    // Multibyte characters must survive wrapping intact.
    let mb_body = serde_json::json!({"message": "é".repeat(100), "duration": 60}).to_string();
    let resp = app
        .post_json("/api/admin/devices/kiosk-test/pa", &headers, &mb_body)
        .await;
    assert_eq!(resp.status, axum::http::StatusCode::OK);
    let resp = app.get("/k/image/test-token").await;
    let svg = String::from_utf8(resp.body).expect("multibyte PA SVG is valid UTF-8");
    assert!(
        !svg.contains('\u{FFFD}'),
        "no replacement characters from split UTF-8"
    );
    let tspans = svg.matches("<tspan").count();
    assert!(
        (2..=12).contains(&tspans),
        "multibyte word wraps into a handful of lines, got {tspans}"
    );
}
