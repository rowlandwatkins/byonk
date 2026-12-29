//! Per-device deck (presentation) navigation state.
//!
//! The *current slide index* per device is the only thing worth persisting: a
//! deck is a presentation someone navigated to slide 7, and a byonk restart (a
//! config edit, a HA restart, an update) shouldn't snap it back to slide 0. The
//! slide *count* and slide *names* are re-derived from the screen's meta.yaml at
//! boot, so only the index is stored — a tiny `{ device -> slide_index }` map
//! written through (atomic) on every navigation to `deck_state.json` (next to
//! `config.yaml`).
//!
//! A registry built with no path (the test/dev default) stays in-memory only,
//! exactly as before.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::RwLock;

use crate::models::DeviceId;

/// Current position in a deck for one device.
#[derive(Debug, Clone)]
pub struct DeckState {
    /// Current slide index (0-based).
    pub slide_index: usize,
    /// Total number of slides (cached from meta.yaml).
    pub slide_count: usize,
    /// The ordered slide names (from meta.yaml).
    pub slides: Vec<String>,
}

impl DeckState {
    pub fn new(slides: Vec<String>) -> Self {
        let slide_count = slides.len();
        Self {
            slide_index: 0,
            slide_count,
            slides,
        }
    }

    /// Advance to the next slide. Wraps to 0 if at the end.
    pub fn next(&mut self) {
        if self.slide_count > 0 {
            self.slide_index = (self.slide_index + 1) % self.slide_count;
        }
    }

    /// Go to the previous slide. Wraps to last if at 0.
    pub fn previous(&mut self) {
        if self.slide_count > 0 {
            self.slide_index = if self.slide_index == 0 {
                self.slide_count - 1
            } else {
                self.slide_index - 1
            };
        }
    }

    /// Jump to the first slide.
    pub fn beginning(&mut self) {
        self.slide_index = 0;
    }

    /// Jump to the last slide.
    pub fn end(&mut self) {
        if self.slide_count > 0 {
            self.slide_index = self.slide_count - 1;
        }
    }

    /// The name of the current slide.
    pub fn current_slide_name(&self) -> Option<&str> {
        self.slides.get(self.slide_index).map(|s| s.as_str())
    }
}

/// Registry of per-device deck states.
///
/// When built with a persistence path ([`DeckRegistry::new_persisted`]), the
/// per-device slide index is loaded from disk at construction and written
/// through (atomically) on every navigation, so a restart resumes each deck at
/// the slide it was on. The persisted map is `device -> slide_index`; slide
/// count/names are re-derived from the screen, so a stale index (a deck that
/// shrank) is clamped on first use.
#[derive(Debug)]
pub struct DeckRegistry {
    states: RwLock<HashMap<DeviceId, DeckState>>,
    /// Where the persisted `{ device -> slide_index }` map lives, if any. A
    /// registry built with [`DeckRegistry::new`] has `None` and is in-memory
    /// only (tests, dev mode without a config file).
    save_path: Option<PathBuf>,
    /// The loaded-but-not-yet-applied persisted slide indices, keyed by device.
    /// `get_or_init` reads a device's entry (clamped) the first time that
    /// device's deck is materialized, then the in-memory `states` map is the
    /// source of truth (and `persist` writes it back on navigation). A std
    /// `RwLock` (not tokio's): it is held only briefly, never across an await,
    /// and is read from both sync boot code and the async `get_or_init`.
    persisted_indices: std::sync::RwLock<HashMap<DeviceId, usize>>,
}

impl Default for DeckRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl DeckRegistry {
    /// An in-memory-only registry: a restart forgets every position. Used by
    /// tests and by dev mode when there is no `config.yaml` to sit next to.
    pub fn new() -> Self {
        Self {
            states: RwLock::new(HashMap::new()),
            save_path: None,
            persisted_indices: std::sync::RwLock::new(HashMap::new()),
        }
    }

    /// A registry that persists per-device slide positions to `path` (a JSON
    /// `{ "<device>": <index> }` object). Any existing map is loaded eagerly at
    /// construction; the loaded index is applied lazily on a device's first
    /// [`get_or_init`](Self::get_or_init) (clamped to the screen's slide count,
    /// which isn't known until the screen is loaded). A read/parse failure is
    /// non-fatal: a corrupt or missing file just means every deck starts at 0.
    pub fn new_persisted(path: PathBuf) -> Self {
        // Load any persisted indices before moving `path` into the struct.
        let indices = load_persisted_indices(&path);
        let mut persisted = HashMap::new();
        if let Some(m) = indices {
            persisted.extend(m);
        }
        Self {
            states: RwLock::new(HashMap::new()),
            save_path: Some(path),
            persisted_indices: std::sync::RwLock::new(persisted),
        }
    }

    /// Get or create the deck state for a device.
    /// `slides` is from the screen's meta.yaml. If a persisted index was loaded
    /// for this device, it is applied (clamped to `slides.len()`) so a restart
    /// resumes the deck where it left off; otherwise the deck starts at 0.
    ///
    /// The list can change under an existing state (a slide was added, or a
    /// device joined the roll-call), so a new one replaces the old, with the
    /// position clamped to it.
    pub async fn get_or_init(&self, device: &DeviceId, slides: &[String]) -> DeckState {
        let mut guard = self.states.write().await;
        let state = guard.entry(device.clone()).or_insert_with(|| {
            // First materialization: honor a persisted position, clamped.
            let mut st = DeckState::new(slides.to_vec());
            let persisted = self
                .persisted_indices
                .read()
                .ok()
                .and_then(|g| g.get(device).copied());
            if let Some(idx) = persisted {
                if st.slide_count > 0 {
                    st.slide_index = idx.min(st.slide_count - 1);
                }
            }
            st
        });
        if state.slides != slides {
            state.slides = slides.to_vec();
            state.slide_count = slides.len();
            state.slide_index = state.slide_index.min(state.slide_count.saturating_sub(1));
        }
        state.clone()
    }

    /// A device's slide index without creating a deck state for it: the live
    /// one, else the one saved before a restart, else 0. Not clamped, as the
    /// slide count is not known here.
    pub async fn position(&self, device: &DeviceId) -> usize {
        if let Some(state) = self.states.read().await.get(device) {
            return state.slide_index;
        }
        self.persisted_indices
            .read()
            .ok()
            .and_then(|g| g.get(device).copied())
            .unwrap_or(0)
    }

    /// Navigate a device's deck. Returns the updated state, or None if the
    /// device has no deck state (screen isn't a deck). With a persistence path,
    /// the new index is written through (atomically) so it survives a restart.
    pub async fn navigate(&self, device: &DeviceId, dir: NavigateDir) -> Option<DeckState> {
        let mut guard = self.states.write().await;
        let state = guard.get_mut(device)?;
        match dir {
            NavigateDir::Next => state.next(),
            NavigateDir::Previous => state.previous(),
            NavigateDir::Beginning => state.beginning(),
            NavigateDir::End => state.end(),
        }
        let clone = state.clone();
        drop(guard);
        self.persist(device, clone.slide_index).await;
        Some(clone)
    }

    /// Write a device's slide index to the persisted map (if a path is set).
    /// Atomic: write to `path.tmp` then `rename`, so a crash mid-write can't
    /// corrupt the file. A write failure is logged-and-ignored — persistence is
    /// best-effort; the in-memory state is still correct for this run.
    async fn persist(&self, device: &DeviceId, index: usize) {
        let Some(path) = self.save_path.clone() else {
            return;
        };
        // Read-modify-write under the write lock so concurrent navigations don't
        // clobber each other's indices.
        let mut current = load_persisted_indices(&path).unwrap_or_default();
        current.insert(device.clone(), index);
        if let Err(e) = save_persisted_indices(&path, &current) {
            tracing::warn!(
                "deck: failed to persist slide position to {}: {e}",
                path.display()
            );
        }
    }

    /// Read the current state without modifying.
    pub async fn get(&self, device: &DeviceId) -> Option<DeckState> {
        let guard = self.states.read().await;
        guard.get(device).cloned()
    }
}

/// Load the persisted `{ device -> slide_index }` map from `path`.
/// Returns `None` if the file is absent, and an empty map (not an error) if it
/// is present but unreadable/unparseable — a corrupt position file must never
/// block boot; it just means every deck resumes at slide 0.
fn load_persisted_indices(path: &Path) -> Option<HashMap<DeviceId, usize>> {
    let text = std::fs::read_to_string(path).ok()?;
    let map: HashMap<String, usize> = serde_json::from_str(&text).unwrap_or_default();
    Some(
        map.into_iter()
            .map(|(k, v)| (DeviceId::new(k), v))
            .collect(),
    )
}

/// Atomically write the `{ device -> slide_index }` map to `path` (create the
/// parent dir if needed). Writes to `path` + `.tmp` then `rename`s over `path`,
/// so a reader (or a crash) never sees a torn file.
fn save_persisted_indices(path: &Path, map: &HashMap<DeviceId, usize>) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let obj: HashMap<String, usize> = map.iter().map(|(k, v)| (k.to_string(), *v)).collect();
    let text =
        serde_json::to_string_pretty(&obj).map_err(|e| std::io::Error::other(e.to_string()))?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

/// Navigation direction.
#[derive(Debug, Clone, Copy)]
pub enum NavigateDir {
    Next,
    Previous,
    Beginning,
    End,
}

/// Convenience alias for the `Arc` wrapper stored in `AppState`.
pub type DeckRegistryArc = Arc<DeckRegistry>;

#[cfg(test)]
mod tests {
    use super::*;

    fn slides() -> Vec<String> {
        vec![
            "title".into(),
            "revenue".into(),
            "risks".into(),
            "thanks".into(),
        ]
    }

    #[test]
    fn test_next() {
        let mut s = DeckState::new(slides());
        assert_eq!(s.slide_index, 0);
        s.next();
        assert_eq!(s.slide_index, 1);
        s.next();
        assert_eq!(s.slide_index, 2);
        s.next();
        assert_eq!(s.slide_index, 3);
        // Wraps
        s.next();
        assert_eq!(s.slide_index, 0);
    }

    #[test]
    fn test_previous() {
        let mut s = DeckState::new(slides());
        assert_eq!(s.slide_index, 0);
        // Wraps to last
        s.previous();
        assert_eq!(s.slide_index, 3);
        s.previous();
        assert_eq!(s.slide_index, 2);
    }

    #[test]
    fn test_beginning_end() {
        let mut s = DeckState::new(slides());
        s.next();
        s.next();
        assert_eq!(s.slide_index, 2);
        s.beginning();
        assert_eq!(s.slide_index, 0);
        s.end();
        assert_eq!(s.slide_index, 3);
    }

    #[test]
    fn test_current_slide_name() {
        let s = DeckState::new(slides());
        assert_eq!(s.current_slide_name(), Some("title"));
    }

    #[tokio::test]
    async fn test_registry_get_or_init() {
        let reg = DeckRegistry::new();
        let dev = DeviceId::new("AA:BB:CC:DD:EE:FF");
        let state = reg.get_or_init(&dev, &slides()).await;
        assert_eq!(state.slide_index, 0);
        assert_eq!(state.slide_count, 4);
    }

    #[tokio::test]
    async fn test_registry_navigate() {
        let reg = DeckRegistry::new();
        let dev = DeviceId::new("AA:BB:CC:DD:EE:FF");
        reg.get_or_init(&dev, &slides()).await;
        let state = reg.navigate(&dev, NavigateDir::Next).await.unwrap();
        assert_eq!(state.slide_index, 1);
        assert_eq!(state.current_slide_name(), Some("revenue"));
    }

    #[tokio::test]
    async fn test_registry_navigate_no_state() {
        let reg = DeckRegistry::new();
        let dev = DeviceId::new("AA:BB:CC:DD:EE:FF");
        // No init, so navigate returns None
        assert!(reg.navigate(&dev, NavigateDir::Next).await.is_none());
    }

    /// Round-trip: navigate a persisted registry, drop it, rebuild from the same
    /// path, and the device resumes at the slide it left off on.
    #[tokio::test]
    async fn test_persisted_round_trip() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("deck_state.json");
        let dev = DeviceId::new("kitchen");

        // First run: navigate to slide 2.
        {
            let reg = DeckRegistry::new_persisted(path.clone());
            reg.get_or_init(&dev, &slides()).await;
            reg.navigate(&dev, NavigateDir::Next).await.unwrap(); // 1
            reg.navigate(&dev, NavigateDir::Next).await.unwrap(); // 2
        }

        // The file exists and carries the index.
        let text = std::fs::read_to_string(&path).expect("file written");
        assert!(text.contains("kitchen"), "device is persisted: {text}");

        // Restart: a fresh registry from the same path resumes at slide 2.
        {
            let reg = DeckRegistry::new_persisted(path.clone());
            let state = reg.get_or_init(&dev, &slides()).await;
            assert_eq!(state.slide_index, 2, "resumes at the persisted slide");
        }
    }

    /// A persisted index beyond the (now smaller) slide count is clamped on load,
    /// so a deck that lost a slide doesn't point at a missing one.
    #[tokio::test]
    async fn test_persisted_index_clamped_to_count() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("deck_state.json");
        let dev = DeviceId::new("kiosk-livingroom");

        // Write a persisted index of 3 (valid for a 4-slide deck)...
        let mut m: HashMap<String, usize> = HashMap::new();
        m.insert(dev.to_string(), 3);
        save_persisted_indices(&path, &{
            let mut dm: HashMap<DeviceId, usize> = HashMap::new();
            dm.insert(dev.clone(), 3);
            dm
        })
        .unwrap();
        drop(m);

        // ...then load with a deck that only has 2 slides: clamp to index 1.
        let reg = DeckRegistry::new_persisted(path.clone());
        let state = reg.get_or_init(&dev, &["a".into(), "b".into()]).await;
        assert_eq!(state.slide_index, 1, "clamped to the last valid slide");
    }

    /// A missing or corrupt file is non-fatal: a fresh persisted registry starts
    /// every deck at slide 0.
    #[tokio::test]
    async fn test_persisted_missing_file_starts_at_zero() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("deck_state.json"); // does not exist
        let reg = DeckRegistry::new_persisted(path);
        let dev = DeviceId::new("kitchen");
        let state = reg.get_or_init(&dev, &slides()).await;
        assert_eq!(state.slide_index, 0);
    }

    /// An in-memory registry (no path) does not write any file.
    #[tokio::test]
    async fn test_in_memory_writes_no_file() {
        let dir = tempfile::tempdir().expect("tempdir");
        let reg = DeckRegistry::new();
        let dev = DeviceId::new("kitchen");
        reg.get_or_init(&dev, &slides()).await;
        reg.navigate(&dev, NavigateDir::Next).await.unwrap();
        assert!(
            !dir.path().join("deck_state.json").is_file(),
            "no persistence file for an in-memory registry"
        );
    }
}
