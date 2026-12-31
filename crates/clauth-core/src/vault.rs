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
    /// Kept at the top of lists.
    #[serde(default)]
    pub pinned: bool,
    /// Unix seconds. Trash is a soft delete so undo stays possible.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deleted_at: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub totp: Option<TotpConfig>,
    /// Frontend hint: deserialized from saves but never persisted
    /// (`skip_serializing`). Distinguishes a *redacted* save (secret
    /// omitted because the WebView never saw it → preserve) from an
    /// *explicit* removal (caller says no secret is stored → clear).
    #[serde(default, rename = "has_password", skip_serializing)]
    pub has_password_hint: Option<bool>,
    #[serde(default, rename = "has_totp", skip_serializing)]
    pub has_totp_hint: Option<bool>,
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
            pinned: false,
            deleted_at: None,
            totp: None,
            has_password_hint: None,
            has_totp_hint: None,
            created_at: now_unix,
            updated_at: now_unix,
        }
    }

    /// An empty string is how a caller clears a field (`None` means
    /// "preserve"). Call after merging so blanks are not persisted.
    fn drop_empty_fields(&mut self) {
        for field in [
            &mut self.password,
            &mut self.cardholder_name,
            &mut self.card_number,
            &mut self.card_cvc,
        ] {
            if field.as_deref() == Some("") {
                *field = None;
            }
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

/// Appearance of a group. Items join a group through `VaultItem::folder`,
/// which holds the group name. Kept inside the encrypted payload because
/// group names are private too.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Group {
    pub name: String,
    #[serde(default)]
    pub color: String,
    #[serde(default)]
    pub icon: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultDataView {
    pub version: u32,
    pub items: Vec<VaultItemView>,
    pub groups: Vec<Group>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultData {
    pub version: u32,
    #[serde(default)]
    pub items: Vec<VaultItem>,
    /// `None` in an incoming save means "leave the groups as they are".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub groups: Option<Vec<Group>>,
    /// Owned by the backend: never taken from an incoming save and never
    /// part of [`VaultDataView`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cloud: Option<CloudLink>,
    /// The quick-unlock PIN, kept so it can be re-armed after the master
    /// password was entered. Owned by the backend, like `cloud`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quick_pin: Option<QuickPin>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct QuickPin(pub String);

impl std::fmt::Debug for QuickPin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("QuickPin(redacted)")
    }
}

/// Link to the cloud account that receives encrypted backups. It lives in the
/// vault so the token is encrypted at rest like any other secret.
#[derive(Clone, Serialize, Deserialize)]
pub struct CloudLink {
    pub email: String,
    pub refresh_token: String,
    /// Names this installation's backup files, so two installations never
    /// overwrite each other's copies.
    pub backup_id: String,
}

impl std::fmt::Debug for CloudLink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("CloudLink(redacted)")
    }
}

impl Default for VaultData {
    fn default() -> Self {
        Self {
            version: VAULT_DATA_VERSION,
            items: Vec::new(),
            groups: None,
            cloud: None,
            quick_pin: None,
        }
    }
}

impl VaultData {
    pub fn upsert(&mut self, mut item: VaultItem, now_unix: u64) {
        item.updated_at = now_unix;
        if let Some(existing) = self.items.iter_mut().find(|i| i.id == item.id) {
            // Redacted saves (secret fields empty) must not wipe real
            // secrets — but an explicit "no secret stored" hint wins.
            if item.password.is_none() && item.has_password_hint.unwrap_or(true) {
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
            let keep_totp = item.has_totp_hint.unwrap_or(true);
            if let (Some(new_totp), Some(old_totp)) = (item.totp.as_mut(), existing.totp.as_mut()) {
                if new_totp.secret.trim().is_empty() && keep_totp {
                    new_totp.secret = old_totp.secret.clone();
                }
            }
            if item.totp.is_none() && keep_totp {
                item.totp = existing.totp.take();
            }
            item.drop_empty_fields();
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
            groups: self.groups.clone().unwrap_or_default(),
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
            groups: incoming.groups.or_else(|| self.groups.clone()),
            cloud: self.cloud.clone(),
            quick_pin: self.quick_pin.clone(),
        };
        for mut item in incoming.items {
            if let Some(old) = self.get(item.id) {
                if item.password.is_none() && item.has_password_hint.unwrap_or(true) {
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
                let keep_totp = item.has_totp_hint.unwrap_or(true);
                match (&mut item.totp, &old.totp) {
                    (Some(new_totp), Some(old_totp)) => {
                        if new_totp.secret.trim().is_empty() && keep_totp {
                            new_totp.secret = old_totp.secret.clone();
                        }
                    }
                    (None, Some(old_totp)) if keep_totp => {
                        item.totp = Some(old_totp.clone());
                    }
                    _ => {}
                }
                item.created_at = old.created_at;
            }
            item.drop_empty_fields();
            merged.items.push(item);
        }
        merged
    }
}

/// Content fingerprint used to skip re-importing the same row twice
/// (importing one Proton export twice must not duplicate the vault).
pub fn dedupe_key(item: &VaultItem) -> String {
    let kind = match item.kind {
        ItemKind::Login => "login",
        ItemKind::Note => "note",
        ItemKind::Card => "card",
        ItemKind::Totp => "totp",
    };
    let totp = item
        .totp
        .as_ref()
        .map(|t| t.secret.trim().to_uppercase())
        .unwrap_or_default();
    format!(
        "{kind}|{}|{}|{}|{}|{totp}",
        item.title.trim().to_lowercase(),
        item.username.as_deref().unwrap_or("").trim().to_lowercase(),
        item.url.as_deref().unwrap_or("").trim().to_lowercase(),
        item.password.as_deref().unwrap_or(""),
    )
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

    fn item_with_totp() -> VaultData {
        let mut data = VaultData::default();
        let mut item = VaultItem::new(ItemKind::Login, "GitHub", 100);
        item.password = Some("pw".into());
        item.totp = Some(crate::totp::TotpConfig {
            secret: "JBSWY3DPEHPK3PXP".into(),
            issuer: "GitHub".into(),
            account: "octo".into(),
            digits: 6,
            period: 30,
            algorithm: Default::default(),
        });
        let id = item.id;
        data.upsert(item, 100);
        let _ = id;
        data
    }

    #[test]
    fn redacted_save_preserves_totp_but_explicit_removal_clears_it() {
        let old = item_with_totp();
        let id = old.items[0].id;

        // Redacted save: caller does not carry the secret (hint true /
        // absent) → secret is preserved.
        let mut redacted = old.items[0].redacted();
        redacted.has_totp_hint = Some(true);
        let mut incoming = old.clone();
        incoming.items = vec![redacted];
        let merged = old.merge_preserving_secrets(incoming);
        assert!(merged.items[0].totp.as_ref().unwrap().secret == "JBSWY3DPEHPK3PXP");

        // Explicit removal: caller says "no secret stored" → cleared.
        let mut removed = old.items[0].redacted();
        removed.totp = None;
        removed.has_totp_hint = Some(false);
        let mut incoming = old.clone();
        incoming.items = vec![removed];
        let merged = old.merge_preserving_secrets(incoming);
        assert!(merged.items[0].totp.is_none(), "TOTP must be removed");
        let _ = id;
    }

    #[test]
    fn redacted_save_preserves_password_but_explicit_clear_keeps_it_safe() {
        let old = item_with_totp();
        // Redacted (no hint) → password preserved.
        let mut redacted = old.items[0].redacted();
        redacted.has_password_hint = Some(true);
        let mut incoming = old.clone();
        incoming.items = vec![redacted];
        let merged = old.merge_preserving_secrets(incoming);
        assert_eq!(merged.items[0].password.as_deref(), Some("pw"));

        // Hint false but password present (non-empty) → explicit value wins.
        let mut cleared = old.items[0].redacted();
        cleared.password = Some("new-pw".into());
        cleared.has_password_hint = Some(false);
        let mut incoming = old.clone();
        incoming.items = vec![cleared];
        let merged = old.merge_preserving_secrets(incoming);
        assert_eq!(merged.items[0].password.as_deref(), Some("new-pw"));
    }

    #[test]
    fn empty_string_clears_a_secret() {
        let mut data = VaultData::default();
        let mut item = VaultItem::new(ItemKind::Card, "Visa", 1);
        item.card_number = Some("4111111111111111".into());
        item.card_cvc = Some("123".into());
        data.upsert(item.clone(), 1);

        let mut edited = item.redacted();
        edited.card_cvc = Some(String::new());
        let mut incoming = data.clone();
        incoming.items = vec![edited];
        let merged = data.merge_preserving_secrets(incoming);
        assert_eq!(merged.items[0].card_cvc, None);
        assert_eq!(
            merged.items[0].card_number.as_deref(),
            Some("4111111111111111")
        );
    }

    #[test]
    fn groups_survive_saves_that_do_not_mention_them() {
        let group = Group {
            name: "Work".into(),
            color: "blue".into(),
            icon: "briefcase".into(),
        };
        let data = VaultData {
            groups: Some(vec![group.clone()]),
            ..VaultData::default()
        };

        let merged = data.merge_preserving_secrets(VaultData::default());
        assert_eq!(merged.redacted_view().groups, vec![group]);

        let cleared = data.merge_preserving_secrets(VaultData {
            groups: Some(Vec::new()),
            ..VaultData::default()
        });
        assert!(cleared.redacted_view().groups.is_empty());
    }

    #[test]
    fn payload_without_groups_still_loads() {
        let data: VaultData = serde_json::from_str(r#"{"version":1,"items":[]}"#).unwrap();
        assert!(data.groups.is_none());
    }

    #[test]
    fn dedupe_key_is_stable_and_content_sensitive() {
        let a = {
            let mut i = VaultItem::new(ItemKind::Login, "GitHub", 1);
            i.username = Some("octo@example.com".into());
            i.password = Some("secret".into());
            i
        };
        let mut b = a.clone();
        assert_eq!(dedupe_key(&a), dedupe_key(&b), "same content = same key");

        b.password = Some("other".into());
        assert_ne!(dedupe_key(&a), dedupe_key(&b), "different password");

        let mut c = a.clone();
        c.username = Some("someone-else@example.com".into());
        assert_ne!(dedupe_key(&a), dedupe_key(&c), "different username");

        let mut d = a.clone();
        d.url = Some("https://github.com".into());
        assert_ne!(dedupe_key(&a), dedupe_key(&d), "different url");
    }

    #[test]
    fn incoming_saves_cannot_set_or_drop_the_cloud_link() {
        let link = |token: &str| CloudLink {
            email: "a@example.com".into(),
            refresh_token: token.into(),
            backup_id: "1".into(),
        };
        let stored = VaultData {
            cloud: Some(link("kept")),
            ..VaultData::default()
        };
        for incoming in [None, Some(link("injected"))] {
            let merged = stored.merge_preserving_secrets(VaultData {
                cloud: incoming,
                ..VaultData::default()
            });
            assert_eq!(merged.cloud.unwrap().refresh_token, "kept");
        }
    }

    #[test]
    fn pinned_survives_a_save_and_defaults_off() {
        let mut item = VaultItem::new(ItemKind::Login, "a", 1);
        item.pinned = true;
        let stored = VaultData::default();
        let merged = stored.merge_preserving_secrets(VaultData {
            items: vec![item],
            ..VaultData::default()
        });
        let mut json = serde_json::to_value(&merged.items[0]).unwrap();
        assert_eq!(json["pinned"], true);
        // Vaults written before pinning existed.
        json.as_object_mut().unwrap().remove("pinned");
        assert!(!serde_json::from_value::<VaultItem>(json).unwrap().pinned);
    }
}
