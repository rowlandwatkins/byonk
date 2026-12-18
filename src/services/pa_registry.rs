//! PA (Public Address) announcement overrides.
//!
//! When an operator triggers a PA announcement, the device's display is
//! temporarily replaced with the PA content (a text message on a branded
//! background) for a set duration. After the duration expires, the device
//! reverts to its normal screen/deck on the next poll.
//!
//! The override is in-memory only: a restart clears all active PAs.

use std::collections::HashMap;
use tokio::sync::RwLock;

use crate::models::DeviceId;

/// A single PA announcement for a device.
#[derive(Debug, Clone)]
pub struct PaAnnouncement {
    /// The message text to display.
    pub message: String,
    /// When the announcement was triggered (UTC).
    pub started_at: chrono::DateTime<chrono::Utc>,
    /// How long the announcement lasts (seconds).
    pub duration_secs: u64,
}

impl PaAnnouncement {
    /// Create a new PA announcement with the given message and duration.
    pub fn new(message: String, duration_secs: u64) -> Self {
        Self {
            message,
            started_at: chrono::Utc::now(),
            duration_secs,
        }
    }

    /// The end time of this announcement.
    pub fn end_time(&self) -> chrono::DateTime<chrono::Utc> {
        self.started_at + chrono::Duration::seconds(self.duration_secs as i64)
    }

    /// Check if this announcement has expired.
    pub fn is_expired(&self) -> bool {
        chrono::Utc::now() >= self.end_time()
    }

    /// The remaining time in seconds (0 if expired).
    pub fn remaining_secs(&self) -> u64 {
        let now = chrono::Utc::now();
        if now >= self.end_time() {
            0
        } else {
            (self.end_time() - now).num_seconds().max(0) as u64
        }
    }
}

/// Per-device PA announcements, keyed by device key.
#[derive(Default)]
pub struct PaRegistry {
    overrides: RwLock<HashMap<String, PaAnnouncement>>,
}

/// The identifiers a PA announcement for a device may have been filed under,
/// ordered canonical-first and deduplicated.
///
/// The admin API stores a PA under whatever key the operator addressed (a
/// config key, a MAC, or either spelling of a registration code), while the
/// poll / render paths know the device by different identifiers. Looking up
/// every valid spelling lets a PA triggered under one spelling reach a device
/// that identifies itself with another.
///
/// `mac` is the identifier the poll/render path started from (usually the
/// firmware MAC, but for a config-only device or kiosk it may be the config
/// key); `config_key` is the resolved `devices:` entry key, if any; and
/// `registration_code` is the code derived from the device's API/identity key,
/// if known. Every written form of the code (raw and hyphenated, upper and as
/// given) is appended after the primary identifiers.
pub fn lookup_candidates(
    mac: Option<&str>,
    config_key: Option<&str>,
    registration_code: Option<&str>,
) -> Vec<DeviceId> {
    let mut out: Vec<DeviceId> = Vec::new();
    if let Some(mac) = mac.filter(|s| !s.is_empty()) {
        out.push(DeviceId::new(mac));
    }
    if let Some(key) = config_key.filter(|s| !s.is_empty()) {
        let id = DeviceId::new(key);
        if !out.contains(&id) {
            out.push(id);
        }
    }
    if let Some(code) = registration_code.filter(|s| !s.is_empty()) {
        for id in crate::services::recovery::spellings_of(code) {
            if !out.contains(&id) {
                out.push(id);
            }
        }
    }
    out
}

impl PaRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Set a PA announcement for a device.
    pub async fn set(&self, device_key: &str, announcement: PaAnnouncement) {
        let mut map = self.overrides.write().await;
        map.insert(device_key.to_string(), announcement);
    }

    /// Get the active PA announcement for a device (if any and not expired).
    /// If the announcement has expired, it is cleared and None is returned.
    ///
    /// The common non-expired case only takes the read lock; a write lock is
    /// taken solely when an expired entry actually needs pruning. (The poll
    /// path calls this on every request, so a write lock there serialised all
    /// concurrent device polls.)
    pub async fn get(&self, device_key: &str) -> Option<PaAnnouncement> {
        let map = self.overrides.read().await;
        let ann = map.get(device_key)?;
        if !ann.is_expired() {
            return Some(ann.clone());
        }
        drop(map);

        // Re-check under the write lock: another task may have replaced the
        // expired entry with a fresh announcement while we upgraded.
        let mut map = self.overrides.write().await;
        if let Some(ann) = map.get(device_key) {
            if ann.is_expired() {
                map.remove(device_key);
                None
            } else {
                Some(ann.clone())
            }
        } else {
            None
        }
    }

    /// Get the active PA announcement under any of the device's candidate
    /// identifiers (see [`lookup_candidates`]). First match wins.
    pub async fn get_by_candidates(&self, candidates: &[DeviceId]) -> Option<PaAnnouncement> {
        for candidate in candidates {
            if let Some(ann) = self.get(&candidate.to_string()).await {
                return Some(ann);
            }
        }
        None
    }

    /// Clear a PA announcement for a device.
    pub async fn clear(&self, device_key: &str) {
        let mut map = self.overrides.write().await;
        map.remove(device_key);
    }

    /// Check if a device has an active (non-expired) PA announcement.
    pub async fn has(&self, device_key: &str) -> bool {
        self.get(device_key).await.is_some()
    }

    /// Set the **same** announcement for many devices at once (a broadcast).
    ///
    /// A broadcast is the fleet-wide version of `set`: one `PaAnnouncement`
    /// (so every device's `started_at` and expiry are identical — they all
    /// revert together) applied to each of `device_keys`. The announcement is
    /// written under a single lock acquisition, so it is atomic across the set
    /// (a poll mid-write cannot observe a half-populated broadcast).
    pub async fn set_many(&self, device_keys: &[String], announcement: PaAnnouncement) {
        let mut map = self.overrides.write().await;
        for key in device_keys {
            map.insert(key.clone(), announcement.clone());
        }
    }

    /// Clear **every** active PA announcement (the fleet-wide version of
    /// `clear`). A broadcast sets a PA on all devices; clearing a broadcast
    /// should remove them all at once rather than one per-device `DELETE`.
    pub async fn clear_all(&self) {
        let mut map = self.overrides.write().await;
        map.clear();
    }

    /// List all active (non-expired) PA announcements as a map of device key
    /// to `(message, remaining_secs)`. Expired entries are pruned. Used by
    /// the device list endpoint so the Fleet UI can show a PA banner per
    /// device.
    pub async fn list_active(&self) -> HashMap<String, (String, u64)> {
        let mut map = self.overrides.write().await;
        let mut out = HashMap::new();
        let mut stale = Vec::new();
        for (key, ann) in map.iter() {
            if ann.is_expired() {
                stale.push(key.clone());
            } else {
                out.insert(key.clone(), (ann.message.clone(), ann.remaining_secs()));
            }
        }
        for key in stale {
            map.remove(&key);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn set_and_get_announcement() {
        let reg = PaRegistry::new();
        let ann = PaAnnouncement::new("Test message".to_string(), 10);
        reg.set("device-1", ann).await;

        let got = reg.get("device-1").await;
        assert!(got.is_some());
        assert_eq!(got.unwrap().message, "Test message");
    }

    #[tokio::test]
    async fn expired_announcement_is_cleared() {
        let reg = PaRegistry::new();
        // Create an announcement that expired 1 second ago
        let ann = PaAnnouncement {
            message: "Expired".to_string(),
            started_at: chrono::Utc::now() - chrono::Duration::seconds(11),
            duration_secs: 10,
        };
        reg.set("device-1", ann).await;

        let got = reg.get("device-1").await;
        assert!(got.is_none(), "expired announcement should be cleared");
    }

    #[tokio::test]
    async fn clear_announcement() {
        let reg = PaRegistry::new();
        let ann = PaAnnouncement::new("Test".to_string(), 10);
        reg.set("device-1", ann).await;
        reg.clear("device-1").await;

        assert!(reg.get("device-1").await.is_none());
    }

    #[tokio::test]
    async fn candidate_lookup_finds_alternate_code_spelling() {
        // A registration code can be filed raw or hyphenated (and in either
        // case); lookup_candidates yields every written form so a PA filed
        // under one spelling reaches a poll/render path that knows another.
        let candidates = lookup_candidates(
            Some("AA:BB:CC:DD:EE:FF"),
            Some("ABCDE-FGHJK"),
            Some("ABCDEFGHJK"),
        );
        let rendered: Vec<String> = candidates.iter().map(|c| c.to_string()).collect();
        assert_eq!(rendered[0], "AA:BB:CC:DD:EE:FF");
        assert!(rendered.contains(&"ABCDE-FGHJK".to_string()));
        assert!(rendered.contains(&"ABCDEFGHJK".to_string()));
        // Deduplicated.
        let mut unique = rendered.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), rendered.len());

        let reg = PaRegistry::new();
        reg.set("ABCDE-FGHJK", PaAnnouncement::new("Gate".into(), 60))
            .await;
        let got = reg.get_by_candidates(&candidates).await;
        assert_eq!(got.expect("found under hyphenated code").message, "Gate");
    }

    #[tokio::test]
    async fn remaining_secs_counts_down() {
        let ann = PaAnnouncement::new("Test".to_string(), 10);
        assert!((8..=10).contains(&ann.remaining_secs()));

        // Create one that's halfway through
        let ann2 = PaAnnouncement {
            message: "Half".to_string(),
            started_at: chrono::Utc::now() - chrono::Duration::seconds(5),
            duration_secs: 10,
        };
        assert!((4..=6).contains(&ann2.remaining_secs()));
    }
}
