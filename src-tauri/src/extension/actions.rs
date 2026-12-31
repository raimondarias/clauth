//! What a paired browser may ask for beyond filling the current page.
//!
//! Secrets still only reach the browser through `fill`, for a matching page.
//! Anything copied from the rest of the vault is put on the clipboard by the
//! app itself, which also clears it.

use super::matching;
use clauth_core::totp::totp_code;
use clauth_core::{now_unix, ItemKind, VaultItem, VaultSession};
use serde::Deserialize;
use serde_json::{json, Value};
use url::Url;

/// Keeps replies well under the frame limit.
const MAX_RESULTS: usize = 50;
const MAX_LABEL: usize = 120;

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Field {
    Username,
    Password,
    Totp,
}

fn label(text: &str) -> String {
    text.chars().take(MAX_LABEL).collect()
}

fn usable(item: &VaultItem) -> bool {
    !item.is_trashed() && matches!(item.kind, ItemKind::Login | ItemKind::Totp)
}

fn belongs_to(item: &VaultItem, url: &str) -> bool {
    item.url
        .as_deref()
        .is_some_and(|saved| matching::matches(saved, url))
}

/// Names only; no secret is ever part of a result.
pub fn search(session: &VaultSession, query: &str) -> Value {
    let query = query.trim().to_lowercase();
    let mut found: Vec<&VaultItem> = session
        .data
        .items
        .iter()
        .filter(|i| usable(i))
        .filter(|i| {
            [Some(&i.title), i.username.as_ref(), i.url.as_ref()]
                .into_iter()
                .flatten()
                .any(|text| text.to_lowercase().contains(&query))
        })
        .collect();
    found.sort_by_cached_key(|i| (!i.pinned, !i.favorite, i.title.to_lowercase()));
    let items: Vec<Value> = found
        .into_iter()
        .take(MAX_RESULTS)
        .map(|i| {
            json!({
                "id": i.id,
                "title": label(&i.title),
                "username": i.username.as_deref().map(label),
                "hasPassword": i.password.as_deref().is_some_and(|p| !p.is_empty()),
                "hasTotp": i.has_totp_secret(),
            })
        })
        .collect();
    json!({ "ok": true, "items": items })
}

/// The value to copy, if this browser may have it. Without full access only
/// logins of the current page qualify.
pub fn secret_to_copy(
    session: &VaultSession,
    id: uuid::Uuid,
    field: Field,
    url: Option<&str>,
    full_access: bool,
) -> Option<String> {
    let item = session.data.get(id).filter(|i| usable(i))?;
    if !full_access && !url.is_some_and(|url| belongs_to(item, url)) {
        return None;
    }
    match field {
        Field::Username => item.username.clone(),
        Field::Password => item.password.clone(),
        Field::Totp => item
            .totp
            .as_ref()
            .and_then(|c| totp_code(c, now_unix()).ok()),
    }
    .filter(|value| !value.is_empty())
}

/// A new login for a web page. It never changes an existing item.
pub fn new_login(url: &str, title: &str, username: &str, password: &str) -> Option<VaultItem> {
    let url = Url::parse(url).ok()?;
    if !matches!(url.scheme(), "https" | "http") {
        return None;
    }
    let host = url.host_str()?;
    if password.is_empty() || password.len() > 1000 || username.len() > 500 {
        return None;
    }
    let title = title.trim();
    let title = if title.is_empty() { host } else { title };
    let mut item = VaultItem::new(ItemKind::Login, label(title), now_unix());
    item.url = Some(url.origin().ascii_serialization());
    item.username = Some(username.to_string()).filter(|u| !u.is_empty());
    item.password = Some(password.to_string());
    Some(item)
}

#[cfg(test)]
mod tests {
    use super::new_login;

    #[test]
    fn a_saved_login_keeps_only_the_origin() {
        let item = new_login("https://example.com:8443/a?token=1", " ", "ana", "pw").unwrap();
        assert_eq!(item.url.as_deref(), Some("https://example.com:8443"));
        assert_eq!(item.title, "example.com");
    }

    #[test]
    fn rejects_pages_that_are_not_web_pages_and_empty_passwords() {
        assert!(new_login("chrome://extensions", "x", "a", "pw").is_none());
        assert!(new_login("file:///etc/passwd", "x", "a", "pw").is_none());
        assert!(new_login("https://example.com", "x", "a", "").is_none());
    }
}
