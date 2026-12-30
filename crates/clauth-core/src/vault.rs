//! Plaintext vault data model.
//!
//! This structure only ever exists **in memory, while unlocked**. On disk it
//! is always serialized inside an encrypted envelope (see `crypto`).
//! The frontend receives a *redacted* copy (see [`VaultItem::redacted`]) so
//! passwords and TOTP secrets are not sitting in the WebView DOM/state.

use crate::totp::TotpConfig;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const VAULT_DATA_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ItemKind {
    #[default]
    Login,
    Note,
    Card,
    Totp,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultItem {
    pub id: Uuid,
    pub kind: ItemKind,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub username: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// Card-only fields.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cardholder_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card_number: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card_expiry: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card_cvc: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
    #[serde(default)]
    pub favorite: bool,
    /// Unix seconds. Trash is a soft delete so undo stays possible.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deleted_at: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub totp: Option<TotpConfig>,
    pub created_at: u64,
    pub updated_at: u64,
}

impl VaultItem {
    pub fn new(kind: ItemKind, title: impl Into<String>, now_unix: u64) -> Self {
        Self {
            id: Uuid::new_v4(),
            kind,
            title: title.into(),
            username: None,
            password: None,
            url: None,
            cardholder_name: None,
            card_number: None,
            card_expiry: None,
            card_cvc: None,
            notes: None,
            tags: Vec::new(),
            folder: None,
            favorite: false,
            deleted_at: None,
            totp: None,
            created_at: now_unix,
            updated_at: now_unix,
        }
    }

    pub fn is_trashed(&self) -> bool {
        self.deleted_at.is_some()
    }

    /// Copy safe to send to the frontend list/detail UI: secrets removed,
    /// presence flags kept so the UI can show "••••" and an eye/reveal button
    /// that asks the backend for the secret on demand.
    pub fn redacted(&self) -> VaultItem {
        let mut clone = self.clone();
        clone.password = None;
        clone.card_number = None;
        clone.card_cvc = None;
        if let Some(totp) = &mut clone.totp {
            totp.secret = String::new();
        }
        clone
    }

    pub fn has_password(&self) -> bool {
        self.password.as_deref().is_some_and(|p| !p.is_empty())
            || self.card_number.as_deref().is_some_and(|p| !p.is_empty())
    }

    pub fn has_totp_secret(&self) -> bool {
        self.totp
            .as_ref()
            .is_some_and(|t| !t.secret.trim().is_empty())
    }
}

/// Frontend-safe item view: redacted item plus presence flags so the UI
/// can render "••••" and a reveal button without seeing secret material.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultItemView {
    #[serde(flatten)]
    pub item: VaultItem,
    pub has_password: bool,
    pub has_totp: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultDataView {
    pub version: u32,
    pub items: Vec<VaultItemView>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultData {
    pub version: u32,
    #[serde(default)]
    pub items: Vec<VaultItem>,
}

impl Default for VaultData {
    fn default() -> Self {
        Self {
            version: VAULT_DATA_VERSION,
            items: Vec::new(),
        }
    }
}

impl VaultData {
    pub fn upsert(&mut self, mut item: VaultItem, now_unix: u64) {
        item.updated_at = now_unix;
        if let Some(existing) = self.items.iter_mut().find(|i| i.id == item.id) {
            // Redacted saves (secret fields empty) must not wipe real secrets.
            if item.password.is_none() {
                item.password = existing.password.take();
            }
            if item.card_number.is_none() {
                item.card_number = existing.card_number.take();
            }
            if item.cardholder_name.is_none() {
                item.cardholder_name = existing.cardholder_name.take();
            }
            if item.card_cvc.is_none() {
                item.card_cvc = existing.card_cvc.take();
            }
            if let (Some(new_totp), Some(old_totp)) = (item.totp.as_mut(), existing.totp.as_mut()) {
                if new_totp.secret.trim().is_empty() {
                    new_totp.secret = old_totp.secret.clone();
                }
            }
            if item.totp.is_none() {
                item.totp = existing.totp.take();
            }
            // Preserve creation time on edits.
            item.created_at = existing.created_at;
            *existing = item;
        } else {
            self.items.push(item);
        }
    }

    pub fn trash(&mut self, id: Uuid, now_unix: u64) -> bool {
        match self.items.iter_mut().find(|i| i.id == id) {
            Some(item) => {
                item.deleted_at = Some(now_unix);
                item.updated_at = now_unix;
                true
            }
            None => false,
        }
    }

    pub fn restore(&mut self, id: Uuid, now_unix: u64) -> bool {
        match self.items.iter_mut().find(|i| i.id == id) {
            Some(item) => {
                item.deleted_at = None;
                item.updated_at = now_unix;
                true
            }
            None => false,
        }
    }

    pub fn purge(&mut self, id: Uuid) -> bool {
        let before = self.items.len();
        self.items.retain(|i| i.id != id);
        self.items.len() != before
    }

    pub fn get(&self, id: Uuid) -> Option<&VaultItem> {
        self.items.iter().find(|i| i.id == id)
    }

    pub fn redacted_view(&self) -> VaultDataView {
        VaultDataView {
            version: self.version,
            items: self
                .items
                .iter()
                .map(|item| VaultItemView {
                    has_password: item.has_password(),
                    has_totp: item.has_totp_secret(),
                    item: item.redacted(),
                })
                .collect(),
        }
    }

    /// Replaces stored data with `incoming` (which may be a redacted view
    /// re-serialized by the frontend) while preserving any secret fields
    /// the incoming copy does not carry. Items missing from `incoming`
    /// are genuinely deleted (purge); trashed items travel via
    /// `deleted_at` instead.
    pub fn merge_preserving_secrets(&self, incoming: VaultData) -> VaultData {
        let mut merged = VaultData {
            version: incoming.version,
            items: Vec::with_capacity(incoming.items.len()),
        };
        for mut item in incoming.items {
            if let Some(old) = self.get(item.id) {
                if item.password.is_none() {
                    item.password = old.password.clone();
                }
                if item.card_number.is_none() {
                    item.card_number = old.card_number.clone();
                }
                if item.cardholder_name.is_none() {
                    item.cardholder_name = old.cardholder_name.clone();
                }
                if item.card_cvc.is_none() {
                    item.card_cvc = old.card_cvc.clone();
                }
                match (&mut item.totp, &old.totp) {
                    (Some(new_totp), Some(old_totp)) => {
                        if new_totp.secret.trim().is_empty() {
                            new_totp.secret = old_totp.secret.clone();
                        }
                    }
                    (None, Some(old_totp)) => {
                        item.totp = Some(old_totp.clone());
                    }
                    _ => {}
                }
                item.created_at = old.created_at;
            }
            merged.items.push(item);
        }
        merged
    }
}

pub fn now_unix() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// `now`, or `fallback` when the system clock reads 0 (tests).
pub fn now_unix_at(fallback: u64) -> u64 {
    let now = now_unix();
    if now == 0 {
        fallback
    } else {
        now
    }
}

/// Case-insensitive substring search over non-secret metadata only.
pub fn matches_query(item: &VaultItem, query: &str) -> bool {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return true;
    }
    let haystack = [
        item.title.clone(),
        item.username.clone().unwrap_or_default(),
        item.url.clone().unwrap_or_default(),
        item.folder.clone().unwrap_or_default(),
        item.tags.join(" "),
        item.totp
            .as_ref()
            .map(|t| t.issuer.clone())
            .unwrap_or_default(),
    ]
    .join(" ")
    .to_lowercase();
    haystack.contains(&q)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacted_removes_secrets_but_keeps_flags() {
        let mut item = VaultItem::new(ItemKind::Login, "GitHub", 100);
        item.password = Some("hunter2".into());
        item.username = Some("octocat".into());
        let r = item.redacted();
        assert!(r.password.is_none());
        assert!(!r.has_password()); // redacted copy has no secret material
        assert!(item.has_password());
        assert_eq!(r.username.as_deref(), Some("octocat"));
    }

    #[test]
    fn upsert_preserves_secret_on_redacted_save() {
        let mut data = VaultData::default();
        let mut item = VaultItem::new(ItemKind::Login, "GitHub", 100);
        item.password = Some("s3cret".into());
        let id = item.id;
        data.upsert(item.clone(), 100);
        let mut edited = item.redacted();
        edited.title = "GitHub 2".into();
        data.upsert(edited, 200);
        let stored = data.get(id).unwrap();
        assert_eq!(stored.title, "GitHub 2");
        assert_eq!(stored.password.as_deref(), Some("s3cret"));
        assert_eq!(stored.created_at, 100);
        assert_eq!(stored.updated_at, 200);
    }

    #[test]
    fn trash_restore_purge() {
        let mut data = VaultData::default();
        let item = VaultItem::new(ItemKind::Note, "n", 1);
        let id = item.id;
        data.upsert(item, 1);
        assert!(data.trash(id, 2));
        assert!(data.get(id).unwrap().is_trashed());
        assert!(data.restore(id, 3));
        assert!(!data.get(id).unwrap().is_trashed());
        assert!(data.purge(id));
        assert!(data.get(id).is_none());
    }

    #[test]
    fn matches_query_metadata() {
        let mut item = VaultItem::new(ItemKind::Login, "Proton Mail", 1);
        item.tags = vec!["email".into()];
        assert!(matches_query(&item, "proton"));
        assert!(matches_query(&item, "EMAIL"));
        assert!(!matches_query(&item, "bank"));
        assert!(matches_query(&item, ""));
    }
}
