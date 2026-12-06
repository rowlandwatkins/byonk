//! Per-device render status (Phase 2 of the Fleet screen,
//! `docs/fleet-design.md`).
//!
//! A device's poll (`/api/display`) either renders its screen or fails. The
//! failure — a script error, a missing template, a panel error — is what makes
//! a panel show its error screen, but it was only ever logged to the server.
//! The Fleet screen needs it on the device so a broken device is obvious at a
//! glance and can be re-rendered.
//!
//! This registry records, per device, the **last render error** and when it
//! happened. It is cleared the next time the device renders successfully. In
//! memory only, like [`crate::services::RecoveryRegistry`] and the
//! [`crate::services::deck_state::DeckRegistry`]: a byonk restart forgets
//! every recorded error, which is fine — the device will re-record it on its
//! next failed poll, and a device that is fine simply has no entry.

use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;

use crate::models::DeviceId;

/// The most recent render error for one device, and when it happened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderStatus {
    pub error: String,
    pub at: chrono::DateTime<chrono::Utc>,
}

/// In-memory store of the last render error per device, plus the last time the
/// device was seen (polled / rendered).
#[derive(Default)]
pub struct RenderStatusRegistry {
    statuses: Arc<RwLock<HashMap<DeviceId, RenderStatus>>>,
    seen: Arc<RwLock<HashMap<DeviceId, chrono::DateTime<chrono::Utc>>>>,
}

impl RenderStatusRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Record a render error for a device, replacing any earlier one.
    pub async fn record_error(&self, device_id: &DeviceId, error: impl Into<String>) {
        self.statuses.write().await.insert(
            device_id.clone(),
            RenderStatus {
                error: error.into(),
                at: chrono::Utc::now(),
            },
        );
    }

    /// Clear a device's recorded error (a successful render). A no-op when the
    /// device has none.
    pub async fn clear(&self, device_id: &DeviceId) {
        self.statuses.write().await.remove(device_id);
    }

    /// The device's last render error, if it has one.
    pub async fn get(&self, device_id: &DeviceId) -> Option<RenderStatus> {
        self.statuses.read().await.get(device_id).cloned()
    }

    /// Every recorded error, keyed by device. The Fleet screen reads this to
    /// annotate its device list; it is an in-memory read, so it is cheap on the
    /// 5 s device-list cadence.
    pub async fn list(&self) -> HashMap<DeviceId, RenderStatus> {
        self.statuses.read().await.clone()
    }

    // ── Liveness (last-seen) ────────────────────────────────────────────────

    /// Record that a device was just seen (polled its image, or rendered). Used
    /// by the kiosk poll, which is the only signal a *virtual* device is live —
    /// a kiosk is config-only, so it has no `InMemoryRegistry` entry and no
    /// firmware `last_seen`. Without this, every kiosk would show offline in
    /// the Fleet pane even while actively polling.
    pub async fn mark_seen(&self, device_id: &DeviceId) {
        self.seen
            .write()
            .await
            .insert(device_id.clone(), chrono::Utc::now());
    }

    /// The last time a device was seen, if ever.
    pub async fn seen(&self, device_id: &DeviceId) -> Option<chrono::DateTime<chrono::Utc>> {
        self.seen.read().await.get(device_id).copied()
    }

    /// Every last-seen timestamp, keyed by device. The Fleet device list reads
    /// this to compute the online count for config-only (kiosk) devices.
    pub async fn seen_list(&self) -> HashMap<DeviceId, chrono::DateTime<chrono::Utc>> {
        self.seen.read().await.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dev() -> DeviceId {
        DeviceId::new("AA:BB:CC:DD:EE:FF")
    }

    #[tokio::test]
    async fn record_then_get_round_trips() {
        let reg = RenderStatusRegistry::new();
        assert!(reg.get(&dev()).await.is_none());
        reg.record_error(&dev(), "boom").await;
        let got = reg.get(&dev()).await.unwrap();
        assert_eq!(got.error, "boom");
    }

    #[tokio::test]
    async fn a_new_error_replaces_the_previous_one() {
        let reg = RenderStatusRegistry::new();
        reg.record_error(&dev(), "first").await;
        reg.record_error(&dev(), "second").await;
        assert_eq!(reg.get(&dev()).await.unwrap().error, "second");
        // Still a single entry, not two.
        assert_eq!(reg.list().await.len(), 1);
    }

    #[tokio::test]
    async fn clear_removes_the_status() {
        let reg = RenderStatusRegistry::new();
        reg.record_error(&dev(), "boom").await;
        reg.clear(&dev()).await;
        assert!(reg.get(&dev()).await.is_none());
        // Clearing a device that has no status is a no-op, not an error.
        reg.clear(&dev()).await;
        assert!(reg.get(&dev()).await.is_none());
    }

    #[tokio::test]
    async fn statuses_are_per_device() {
        let reg = RenderStatusRegistry::new();
        let a = DeviceId::new("AA:AA:AA:AA:AA:AA");
        let b = DeviceId::new("BB:BB:BB:BB:BB:BB");
        reg.record_error(&a, "a").await;
        reg.record_error(&b, "b").await;
        assert_eq!(reg.get(&a).await.unwrap().error, "a");
        assert_eq!(reg.get(&b).await.unwrap().error, "b");
        assert_eq!(reg.list().await.len(), 2);
    }

    #[tokio::test]
    async fn clear_one_leaves_the_other() {
        let reg = RenderStatusRegistry::new();
        let a = DeviceId::new("AA:AA:AA:AA:AA:AA");
        let b = DeviceId::new("BB:BB:BB:BB:BB:BB");
        reg.record_error(&a, "a").await;
        reg.record_error(&b, "b").await;
        reg.clear(&a).await;
        assert!(reg.get(&a).await.is_none());
        assert_eq!(reg.get(&b).await.unwrap().error, "b");
    }
}
