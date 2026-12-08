//! Integration tests for PA announcements.
mod common;
use axum::body::Body;
use axum::http::Request;
use common::app::TestApp;
use http_body_util::BodyExt;
use tower::ServiceExt;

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
