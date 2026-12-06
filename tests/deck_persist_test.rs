//! Integration test: a deck's position survives a byonk restart.
//!
//! The per-device slide index persists to `deck_state.json` next to
//! `config.yaml` (derived from the `CONFIG_FILE` env). These tests build a real
//! app with a deck, navigate it, "restart" (build a fresh `AppState` over the
//! same on-disk config), and assert the deck resumes at the slide it left off
//! on.
//!
//! Note on the `CONFIG_FILE` env var: it is process-global, so this file is the
//! *sole* test that sets it. Other deck/kiosk tests build their config via
//! `create_app_state_with_config` without setting `CONFIG_FILE`, in which case
//! the deck registry is in-memory (the old behavior) — so there is no
//! cross-test interference, even under parallel execution.

mod common;

use byonk::assets::AssetLoader;
use byonk::models::{AppConfig, DeviceId};
use byonk::server::{create_app_state_with_config, AppState};
use byonk::services::deck_state::NavigateDir;
use std::sync::Arc;

const KEY: &str = "AA:BB:CC:DD:EE:FF";

/// `CONFIG_FILE` is process-global, and both tests in this file set it to
/// *different* temp paths. The two tests must not interleave (test A's
/// `build_state` could read test B's `CONFIG_FILE`), so they serialize on this
/// lock: acquire it, set the var, run, release it.
static CONFIG_FILE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Write a `local` repo with a 3-slide deck and a config naming the deck device,
/// returning the config path (so the test can set `CONFIG_FILE` to it).
fn write_deck_config(dir: &std::path::Path) -> std::path::PathBuf {
    let screens_dir = dir.join("screens");
    let slides = screens_dir.join("q4").join("slides");
    std::fs::create_dir_all(&slides).expect("create slides dir");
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

    let config_path = dir.join("config.yaml");
    std::fs::write(
        &config_path,
        "admin:\n  token: secret\ndevices:\n  \"AA:BB:CC:DD:EE:FF\":\n    screen: local/q4\n",
    )
    .unwrap();
    config_path
}

/// Build a fresh `AppState` over the on-disk config at `config_path`, with
/// `CONFIG_FILE` pointed at it so the deck registry persists to the sibling
/// `deck_state.json`.
fn build_state(config_path: &std::path::Path) -> AppState {
    let screens_dir = config_path.parent().expect("parent").join("screens");
    let asset_loader = Arc::new(AssetLoader::new(
        Some(screens_dir),
        None,
        Some(config_path.to_path_buf()),
    ));
    asset_loader
        .seed_if_configured()
        .expect("seed local manifest");
    let config = AppConfig::load_from_assets(&asset_loader).expect("load config");
    create_app_state_with_config(asset_loader, config).expect("state")
}

/// The full story: navigate a deck to slide 2, "restart" (a fresh AppState over
/// the same config), and the deck is still on slide 2 — not back at 0.
///
/// `await_holding_lock`: the `CONFIG_FILE_LOCK` guard is *deliberately* held
/// across the `.await`s — the whole point is to keep the sibling test from
/// reading this test's `CONFIG_FILE` mid-run. It's a plain sync `Mutex` used
/// purely to serialize two tests, not a runtime lock, so the lint is a false
/// positive here.
#[allow(clippy::await_holding_lock)]
#[tokio::test]
async fn a_deck_position_survives_a_restart() {
    let _lock = CONFIG_FILE_LOCK.lock().expect("lock poisoned");
    let dir = tempfile::tempdir().expect("tempdir");
    let config_path = write_deck_config(dir.path());
    // Point CONFIG_FILE at this test's config so the registry persists to the
    // sibling deck_state.json.
    std::env::set_var("CONFIG_FILE", &config_path);
    let dev = DeviceId::new(KEY);
    let slides = vec![
        "title".to_string(),
        "revenue".to_string(),
        "thanks".to_string(),
    ];

    // Run 1: navigate to slide 2, then drop the state (the "restart").
    {
        let state = build_state(&config_path);
        state.deck_registry.get_or_init(&dev, &slides).await;
        for _ in 0..2 {
            state
                .deck_registry
                .navigate(&dev, NavigateDir::Next)
                .await
                .unwrap();
        }
        assert_eq!(
            state.deck_registry.get(&dev).await.unwrap().slide_index,
            2,
            "run 1: deck is on slide 2"
        );
    }
    // The persistence file exists next to the config.
    let state_file = config_path
        .parent()
        .expect("parent")
        .join("deck_state.json");
    assert!(
        state_file.is_file(),
        "deck_state.json was written next to config.yaml"
    );

    // Run 2: a fresh AppState over the same config resumes at slide 2.
    {
        let state = build_state(&config_path);
        let resumed = state.deck_registry.get_or_init(&dev, &slides).await;
        assert_eq!(
            resumed.slide_index, 2,
            "run 2: the deck resumes at slide 2, not back at 0"
        );
    }

    // Clean up the global env var so a later run of this file (or any test that
    // happens to read it) isn't surprised.
    std::env::remove_var("CONFIG_FILE");
}

/// A kiosk (token) deck and a physical deck each persist their own position:
/// two devices, one file, independent indices.
///
/// `await_holding_lock`: see `a_deck_position_survives_a_restart` — the guard is
/// held across the `.await`s on purpose (to serialize against the sibling test
/// that shares `CONFIG_FILE`).
#[allow(clippy::await_holding_lock)]
#[tokio::test]
async fn multiple_devices_persist_independent_positions() {
    let _lock = CONFIG_FILE_LOCK.lock().expect("lock poisoned");
    let dir = tempfile::tempdir().expect("tempdir");
    // A config with two deck devices.
    let screens_dir = dir.path().join("screens");
    let slides = screens_dir.join("q4").join("slides");
    std::fs::create_dir_all(&slides).unwrap();
    std::fs::write(
        screens_dir.join("byonk-screens.yaml"),
        "name: t\ndescription: d\nauthor: a\nlicense: MIT\n",
    )
    .unwrap();
    std::fs::write(
        screens_dir.join("q4").join("meta.yaml"),
        "title: Q4\ndescription: d\nbyonk: \"0.20\"\ntype: deck\nslides:\n  - title\n  - revenue\n  - thanks\n  - bonus\n",
    )
    .unwrap();
    std::fs::write(
        screens_dir.join("q4").join("script.lua"),
        "return { data = { s = params.slide } }\n",
    )
    .unwrap();
    for s in ["title", "revenue", "thanks", "bonus"] {
        std::fs::write(slides.join(format!("{s}.svg")), "<svg/>").unwrap();
    }
    let config_path = dir.path().join("config.yaml");
    std::fs::write(
        &config_path,
        "admin:\n  token: secret\ndevices:\n  \"AA:BB:CC:DD:EE:FF\":\n    screen: local/q4\n  kiosk-livingroom:\n    kind: kiosk\n    token: livingroom\n    screen: local/q4\n",
    )
    .unwrap();
    std::env::set_var("CONFIG_FILE", &config_path);

    let dev_a = DeviceId::new("AA:BB:CC:DD:EE:FF");
    let dev_b = DeviceId::new("kiosk-livingroom");
    let slides = vec![
        "title".to_string(),
        "revenue".to_string(),
        "thanks".to_string(),
        "bonus".to_string(),
    ];

    {
        let state = build_state(&config_path);
        // A → slide 1, B → slide 3.
        state.deck_registry.get_or_init(&dev_a, &slides).await;
        state
            .deck_registry
            .navigate(&dev_a, NavigateDir::Next)
            .await
            .unwrap();
        state.deck_registry.get_or_init(&dev_b, &slides).await;
        for _ in 0..3 {
            state
                .deck_registry
                .navigate(&dev_b, NavigateDir::Next)
                .await
                .unwrap();
        }
        assert_eq!(
            state.deck_registry.get(&dev_a).await.unwrap().slide_index,
            1
        );
        assert_eq!(
            state.deck_registry.get(&dev_b).await.unwrap().slide_index,
            3
        );
    }

    {
        let state = build_state(&config_path);
        assert_eq!(
            state
                .deck_registry
                .get_or_init(&dev_a, &slides)
                .await
                .slide_index,
            1,
            "device A resumes at its own slide"
        );
        assert_eq!(
            state
                .deck_registry
                .get_or_init(&dev_b, &slides)
                .await
                .slide_index,
            3,
            "device B resumes at its own slide"
        );
    }
    std::env::remove_var("CONFIG_FILE");
}
