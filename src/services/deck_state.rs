//! Per-device deck (presentation) navigation state.
//!
//! In memory only: a restart resets all devices to slide 0. Decks are
//! ephemeral (presentations, not dashboards), so this is acceptable.

use std::collections::HashMap;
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
#[derive(Debug, Default)]
pub struct DeckRegistry {
    states: RwLock<HashMap<DeviceId, DeckState>>,
}

impl DeckRegistry {
    pub fn new() -> Self {
        Self {
            states: RwLock::new(HashMap::new()),
        }
    }

    /// Get or create the deck state for a device.
    /// `slides` is from the screen's meta.yaml.
    pub async fn get_or_init(&self, device: &DeviceId, slides: &[String]) -> DeckState {
        let mut guard = self.states.write().await;
        guard
            .entry(device.clone())
            .or_insert_with(|| DeckState::new(slides.to_vec()))
            .clone()
    }

    /// Navigate a device's deck. Returns the updated state, or None if the
    /// device has no deck state (screen isn't a deck).
    pub async fn navigate(&self, device: &DeviceId, dir: NavigateDir) -> Option<DeckState> {
        let mut guard = self.states.write().await;
        let state = guard.get_mut(device)?;
        match dir {
            NavigateDir::Next => state.next(),
            NavigateDir::Previous => state.previous(),
            NavigateDir::Beginning => state.beginning(),
            NavigateDir::End => state.end(),
        }
        Some(state.clone())
    }

    /// Read the current state without modifying.
    pub async fn get(&self, device: &DeviceId) -> Option<DeckState> {
        let guard = self.states.read().await;
        guard.get(device).cloned()
    }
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
}
