//! Importers for external password vaults and 2FA accounts.
//!
//! Everything here is **parser-only**: functions take file bytes / text
//! (or a pasted URI) and return vault items. They never touch disk, so
//! plaintext secrets from a source file only ever live in memory on
//! their way into the encrypted vault (the app layer saves immediately
//! and offers a shred reminder for the source file).
//!
//! Supported inputs:
//! - Proton Pass **CSV** (current + legacy header variants; alias rows
//!   skipped, cards/identities decoded from the `note` JSON blob)
//! - Proton Pass **ZIP** (unencrypted `data.json`, or PGP-encrypted
//!   `data.pgp` armored message decrypted with the export passphrase —
//!   OpenPGP symmetric encryption, RFC 4880 / SEIPD)
//! - **Generic CSV** (Chrome/Edge/Firefox `name,url,username,password`,
//!   Bitwarden, 1Password, KeePass — auto-detected by header names)
//! - Google Authenticator **migration** URIs
//!   (`otpauth-migration://offline?data=…`, protobuf — hand-rolled
//!   wire-format decoder, no codegen) and plain `otpauth://` URIs
//! - Bare base32 TOTP secrets (one per line, optional `issuer:account`)

use crate::error::{CoreError, Result};
use crate::kdf::base64_decode;
use crate::totp::{parse_otpauth_uri, TotpAlgorithm, TotpConfig};
use crate::vault::{now_unix_at, ItemKind, VaultItem};
use serde_json::Value;
use std::collections::HashMap;
use std::io::Read;

#[derive(Debug, Clone, serde::Serialize)]
pub struct ImportReport {
    pub items: Vec<VaultItem>,
    pub warnings: Vec<String>,
    /// Source rows skipped (e.g. Proton aliases — they cannot exist
    /// outside a Proton account, Clauth keeps only the email).
    pub skipped: usize,
}

fn report(items: Vec<VaultItem>, warnings: Vec<String>, skipped: usize) -> ImportReport {
    ImportReport {
        items,
        warnings,
        skipped,
    }
}

fn item(kind: ItemKind, title: &str) -> VaultItem {
    VaultItem::new(
        kind,
        if title.trim().is_empty() {
            "Untitled"
        } else {
            title.trim()
        },
        now_unix_at(0),
    )
}

// ---------------------------------------------------------------------
// CSV
// ---------------------------------------------------------------------

/// Minimal RFC 4180 CSV parser: quoted fields, `""` escapes, CRLF/LF,
/// embedded newlines inside quotes.
pub fn parse_csv(text: &str) -> (Vec<String>, Vec<Vec<String>>) {
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut chars = text.chars().peekable();
    let mut field_started = false;

    while let Some(c) = chars.next() {
        if in_quotes {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    field.push('"');
                    chars.next();
                } else {
                    in_quotes = false;
                }
            } else {
                field.push(c);
            }
        } else if c == '"' && !field_started {
            in_quotes = true;
            field_started = true;
        } else if c == ',' {
            row.push(std::mem::take(&mut field));
            field_started = false;
        } else if c == '\r' {
            if chars.peek() == Some(&'\n') {
                chars.next();
            }
            row.push(std::mem::take(&mut field));
            field_started = false;
            rows.push(std::mem::take(&mut row));
        } else if c == '\n' {
            row.push(std::mem::take(&mut field));
            field_started = false;
            rows.push(std::mem::take(&mut row));
        } else {
            field.push(c);
            field_started = true;
        }
    }
    if field_started || !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    rows.retain(|r| r.iter().any(|f| !f.trim().is_empty()));

    let mut iter = rows.into_iter();
    let headers = iter.next().unwrap_or_default();
    let headers: Vec<String> = headers
        .iter()
        .map(|h| h.trim().trim_start_matches('\u{feff}').to_lowercase())
        .collect();
    (headers, iter.collect())
}

fn col_s<'a>(row: &'a [String], idx: &HashMap<&str, usize>, names: &[&str]) -> Option<&'a str> {
    for name in names {
        if let Some(&i) = idx.get(name) {
            if let Some(v) = row.get(i) {
                let v = v.trim();
                if !v.is_empty() {
                    return Some(v);
                }
            }
        }
    }
    None
}

fn header_map(headers: &[String]) -> HashMap<&str, usize> {
    headers
        .iter()
        .enumerate()
        .map(|(i, h)| (h.as_str(), i))
        .collect()
}

fn col(row: &[String], idx: &HashMap<&str, usize>, names: &[&str]) -> Option<String> {
    col_s(row, idx, names).map(str::to_string)
}

/// Proton Pass CSV (any known schema variant). `type` values:
/// login / note / creditCard / identity / alias / sshKey.
pub fn import_proton_csv(text: &str) -> Result<ImportReport> {
    let (headers, rows) = parse_csv(text);
    let idx = header_map(&headers);
    let has_email = idx.contains_key("email");
    let has_username = idx.contains_key("username");

    let mut items = Vec::new();
    let mut warnings = Vec::new();
    let mut skipped = 0usize;

    for (n, row) in rows.iter().enumerate() {
        let line = n + 2;
        let ty = col(row, &idx, &["type"])
            .unwrap_or_else(|| "login".to_string())
            .to_lowercase();
        let title = col(row, &idx, &["name", "title"]).unwrap_or_else(|| "Untitled".to_string());
        let note = col(row, &idx, &["note", "notes"]);
        let vault = col(row, &idx, &["vault", "folder", "group"]);
        let created: u64 = col(row, &idx, &["createtime"])
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        let modified: u64 = col(row, &idx, &["modifytime"])
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        let ts = if created > 0 { created } else { modified };

        match ty.as_str() {
            "alias" => {
                // Mail aliases only exist inside a Proton account; keep
                // the address as a login username + note marker.
                skipped += 1;
                let mut it = item(ItemKind::Login, &title);
                it.username = col(row, &idx, &["email"]);
                it.notes = note;
                it.folder = vault;
                it.tags = vec!["proton-alias".into()];
                it.created_at = ts;
                it.updated_at = ts;
                items.push(it);
            }
            "creditcard" | "credit_card" | "card" => {
                let parsed = note
                    .as_ref()
                    .and_then(|n| serde_json::from_str::<Value>(n).ok());
                let get = |k: &str| -> String {
                    parsed
                        .as_ref()
                        .and_then(|v| v.get(k))
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string()
                };
                if note.is_some() && parsed.is_none() {
                    warnings.push(format!("Line {line}: card details could not be read."));
                }
                let mut it = item(ItemKind::Card, &title);
                it.cardholder_name = nonempty(get("cardholderName"));
                it.card_number = nonempty(get("number"));
                it.card_cvc = nonempty(get("verificationNumber"));
                it.card_expiry = nonempty(get("expirationDate"));
                let pin = get("pin");
                let mut notes = get("note");
                if !pin.is_empty() {
                    if !notes.is_empty() {
                        notes.push_str("\n\n");
                    }
                    notes.push_str(&format!("PIN: {pin}"));
                }
                it.notes = nonempty(notes);
                it.folder = vault;
                it.created_at = ts;
                it.updated_at = ts;
                items.push(it);
            }
            "identity" => {
                let parsed = note
                    .as_ref()
                    .and_then(|n| serde_json::from_str::<Value>(n).ok());
                let get = |k: &str| -> String {
                    parsed
                        .as_ref()
                        .and_then(|v| v.get(k))
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string()
                };
                let mut it = item(ItemKind::Note, &title);
                let mut lines = Vec::new();
                for (label, key) in [
                    ("Name", "fullName"),
                    ("Email", "email"),
                    ("Phone", "phoneNumber"),
                    ("Address", "streetAddress"),
                    ("City", "city"),
                    ("ZIP", "zipOrPostalCode"),
                    ("Country", "countryOrRegion"),
                    ("Company", "company"),
                    ("Website", "website"),
                ] {
                    let v = get(key);
                    if !v.is_empty() {
                        lines.push(format!("{label}: {v}"));
                    }
                }
                let extra = get("note");
                if !extra.is_empty() {
                    lines.push(extra);
                }
                it.notes = nonempty(lines.join("\n"));
                it.folder = vault;
                it.created_at = ts;
                it.updated_at = ts;
                items.push(it);
            }
            "note" => {
                let mut it = item(ItemKind::Note, &title);
                it.notes = note;
                it.folder = vault;
                it.created_at = ts;
                it.updated_at = ts;
                items.push(it);
            }
            "login" | "" => {
                let mut it = item(ItemKind::Login, &title);
                // Legacy files have no email column: username held the email.
                let email = if has_email {
                    col(row, &idx, &["email"])
                } else {
                    col(row, &idx, &["username"])
                };
                let username = if has_email || has_username {
                    col(row, &idx, &["username"])
                } else {
                    None
                };
                it.username = username.or(email);
                it.password = col(row, &idx, &["password"]);
                it.url = col(row, &idx, &["url"])
                    .map(|u| u.split(", ").next().unwrap_or(&u).to_string());
                it.notes = note;
                it.folder = vault;
                if let Some(raw_totp) = col(row, &idx, &["totp"]) {
                    match parse_otpauth_uri(&raw_totp) {
                        Ok(cfg) => it.totp = Some(cfg),
                        Err(e) => {
                            warnings.push(format!("Line {line}: 2FA could not be read ({e})."))
                        }
                    }
                }
                it.created_at = ts;
                it.updated_at = ts;
                items.push(it);
            }
            other => {
                warnings.push(format!(
                    "Line {line}: unsupported type “{other}”, imported as note."
                ));
                let mut it = item(ItemKind::Note, &title);
                it.notes = note;
                it.folder = vault;
                items.push(it);
            }
        }
    }
    Ok(report(items, warnings, skipped))
}

/// Generic CSV: detects Chrome/Edge/Firefox, Bitwarden, 1Password and
/// KeePass layouts by header names.
pub fn import_generic_csv(text: &str) -> Result<ImportReport> {
    let (headers, rows) = parse_csv(text);
    let idx = header_map(&headers);
    let mut items = Vec::new();
    let mut warnings = Vec::new();

    let is_bitwarden = idx.contains_key("folder") || idx.contains_key("favorite");

    for (n, row) in rows.iter().enumerate() {
        let line = n + 2;
        let title = col(row, &idx, &["name", "title", "login name"])
            .unwrap_or_else(|| "Untitled".to_string());
        let mut it = if is_bitwarden
            && col(row, &idx, &["type"]).unwrap_or_else(|| "login".to_string()) == "note"
        {
            item(ItemKind::Note, &title)
        } else {
            item(ItemKind::Login, &title)
        };
        it.username = col(
            row,
            &idx,
            &[
                "username",
                "login_username",
                "login username",
                "user name",
                "account",
            ],
        );
        it.password = col(row, &idx, &["password", "login_password"]);
        it.url = col(
            row,
            &idx,
            &["url", "login_uri", "login uri", "web site", "website"],
        );
        it.notes = col(row, &idx, &["notes", "note", "comments"]);
        it.folder = col(row, &idx, &["folder", "group"])
            .map(|f| f.rsplit('\\').next().unwrap_or(&f).to_string());
        if let Some(fav) = col(row, &idx, &["favorite"]) {
            it.favorite = fav.eq_ignore_ascii_case("true") || fav == "1";
        }
        if let Some(raw_totp) = col(row, &idx, &["totp", "otp", "otpauth", "2fa", "login_totp"]) {
            match parse_otpauth_uri(&raw_totp) {
                Ok(cfg) => it.totp = Some(cfg),
                Err(_) => warnings.push(format!("Line {line}: 2FA column could not be read.")),
            }
        }
        items.push(it);
    }
    Ok(report(items, warnings, 0))
}

/// Auto-detects Proton Pass CSV vs generic CSV (Chrome/Bitwarden/
/// 1Password/KeePass). Bitwarden and KeePass must be detected first:
/// they also carry a `type` column (and Bitwarden a `totp` one) but use
/// `login_*` / `group` column names, so routing by `type` alone would
/// silently drop their usernames and passwords.
pub fn import_csv(text: &str) -> Result<ImportReport> {
    let (headers, _) = parse_csv(text);
    let has = |name: &str| headers.iter().any(|h| h == name);
    let looks_bitwarden_or_keepass = has("login_uri")
        || has("login_username")
        || has("login_password")
        || has("login_totp")
        || has("group");
    let looks_proton = !looks_bitwarden_or_keepass
        && (has("vault")
            || has("createtime")
            || has("modifytime")
            || has("autofillurls")
            || (has("type") && has("name") && has("username") && has("password")));
    if looks_proton {
        import_proton_csv(text)
    } else {
        import_generic_csv(text)
    }
}

fn nonempty(s: String) -> Option<String> {
    if s.trim().is_empty() {
        None
    } else {
        Some(s)
    }
}

// ---------------------------------------------------------------------
// Proton Pass JSON export (inside ZIP, plain or PGP-decrypted)
// ---------------------------------------------------------------------

fn proton_json_value_to_items(data: &Value) -> Result<ImportReport> {
    let vaults_obj = data
        .get("vaults")
        .and_then(|v| v.as_object())
        .ok_or_else(|| CoreError::InvalidInput("not a Proton Pass export (no vaults)".into()))?;

    let mut items = Vec::new();
    let mut warnings = Vec::new();
    let mut skipped = 0usize;

    for (_vault_id, vault) in vaults_obj {
        let vault_name = vault.get("name").and_then(|v| v.as_str()).unwrap_or("");
        let folder_names: HashMap<&str, &str> = vault
            .get("folders")
            .and_then(|v| v.as_array())
            .map(|folders| {
                folders
                    .iter()
                    .filter_map(|f| Some((f.get("folderId")?.as_str()?, f.get("name")?.as_str()?)))
                    .collect()
            })
            .unwrap_or_default();

        let empty = Vec::new();
        for raw in vault
            .get("items")
            .and_then(|v| v.as_array())
            .unwrap_or(&empty)
        {
            let state = raw.get("state").and_then(|v| v.as_i64()).unwrap_or(1);
            let data = raw.get("data").unwrap_or(&Value::Null);
            let ty = data.get("type").and_then(|v| v.as_str()).unwrap_or("note");
            let meta = data.get("metadata").cloned().unwrap_or(Value::Null);
            let title = meta
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("Untitled");
            let meta_note = meta.get("note").and_then(|v| v.as_str()).unwrap_or("");
            let content = data.get("content").cloned().unwrap_or(Value::Null);
            let get = |k: &str| -> String {
                content
                    .get(k)
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string()
            };

            let folder = raw
                .get("folderId")
                .and_then(|v| v.as_str())
                .and_then(|id| folder_names.get(id).copied())
                .filter(|s| !s.is_empty())
                .map(|s| s.to_string())
                .or_else(|| nonempty(vault_name.to_string()));

            let created = raw.get("createTime").and_then(|v| v.as_u64()).unwrap_or(0);
            let modified = raw.get("modifyTime").and_then(|v| v.as_u64()).unwrap_or(0);
            let ts = if created > 0 { created } else { modified };

            let mut it = match ty {
                "login" => {
                    let mut it = item(ItemKind::Login, title);
                    let username = get("itemUsername");
                    let email = get("itemEmail");
                    let legacy = get("username");
                    it.username = nonempty(if !username.is_empty() {
                        username
                    } else if !email.is_empty() {
                        email
                    } else {
                        legacy
                    });
                    it.password = nonempty(get("password"));
                    let mut urls: Vec<String> = Vec::new();
                    if let Some(arr) = content.get("autofillUrls").and_then(|v| v.as_array()) {
                        for u in arr {
                            if let Some(s) = u.get("url").and_then(|v| v.as_str()) {
                                urls.push(s.to_string());
                            }
                        }
                    }
                    if urls.is_empty() {
                        if let Some(arr) = content.get("urls").and_then(|v| v.as_array()) {
                            for u in arr {
                                if let Some(s) = u.as_str() {
                                    urls.push(s.to_string());
                                }
                            }
                        }
                    }
                    it.url = urls.into_iter().next();
                    let totp_uri = get("totpUri");
                    if !totp_uri.is_empty() {
                        match parse_otpauth_uri(&totp_uri) {
                            Ok(cfg) => it.totp = Some(cfg),
                            Err(e) => {
                                warnings.push(format!("“{title}”: 2FA could not be read ({e})."))
                            }
                        }
                    }
                    if let Some(efs) = data.get("extraFields").and_then(|v| v.as_array()) {
                        for ef in efs {
                            if ef.get("type").and_then(|v| v.as_str()) == Some("totp") {
                                if let Some(uri) =
                                    ef.pointer("/data/totpUri").and_then(|v| v.as_str())
                                {
                                    if it.totp.is_none() {
                                        if let Ok(cfg) = parse_otpauth_uri(uri) {
                                            it.totp = Some(cfg);
                                        }
                                    }
                                }
                            }
                        }
                    }
                    it
                }
                "note" => {
                    let mut it = item(ItemKind::Note, title);
                    it.notes = nonempty(meta_note.to_string());
                    it
                }
                "creditCard" => {
                    let mut it = item(ItemKind::Card, title);
                    it.cardholder_name = nonempty(get("cardholderName"));
                    it.card_number = nonempty(get("number"));
                    it.card_cvc = nonempty(get("verificationNumber"));
                    it.card_expiry = nonempty(get("expirationDate"));
                    let pin = get("pin");
                    let mut notes = meta_note.to_string();
                    if !pin.is_empty() {
                        if !notes.is_empty() {
                            notes.push_str("\n\n");
                        }
                        notes.push_str(&format!("PIN: {pin}"));
                    }
                    it.notes = nonempty(notes);
                    it
                }
                "alias" => {
                    skipped += 1;
                    let mut it = item(ItemKind::Login, title);
                    it.username = raw
                        .get("aliasEmail")
                        .and_then(|v| v.as_str())
                        .filter(|s| !s.is_empty())
                        .map(str::to_string);
                    it.notes = nonempty(meta_note.to_string());
                    it.tags = vec!["proton-alias".into()];
                    it
                }
                "identity" => {
                    let mut it = item(ItemKind::Note, title);
                    let mut lines = Vec::new();
                    for (label, key) in [
                        ("Name", "fullName"),
                        ("Email", "email"),
                        ("Phone", "phoneNumber"),
                        ("Address", "streetAddress"),
                        ("City", "city"),
                        ("ZIP", "zipOrPostalCode"),
                        ("Country", "countryOrRegion"),
                        ("Company", "company"),
                        ("Website", "website"),
                    ] {
                        let v = get(key);
                        if !v.is_empty() {
                            lines.push(format!("{label}: {v}"));
                        }
                    }
                    if !meta_note.is_empty() {
                        lines.push(meta_note.to_string());
                    }
                    it.notes = nonempty(lines.join("\n"));
                    it
                }
                other => {
                    warnings.push(format!("“{title}”: type “{other}” imported as note."));
                    let mut it = item(ItemKind::Note, title);
                    it.notes = nonempty(meta_note.to_string());
                    it
                }
            };

            it.folder = folder;
            it.favorite = raw.get("pinned").and_then(|v| v.as_bool()).unwrap_or(false);
            it.created_at = ts;
            it.updated_at = ts;
            if state == 2 {
                it.deleted_at = Some(ts);
            }
            items.push(it);
        }
    }
    Ok(report(items, warnings, skipped))
}

/// Proton Pass ZIP export. Unencrypted archives contain
/// `Proton Pass/data.json`; encrypted ones contain
/// `Proton Pass/data.pgp` (armored, symmetrically encrypted with the
/// export passphrase). `passphrase` is required only for the latter.
pub fn import_proton_zip(zip_bytes: &[u8], passphrase: Option<&str>) -> Result<ImportReport> {
    let cursor = std::io::Cursor::new(zip_bytes);
    let mut archive = zip::ZipArchive::new(cursor)
        .map_err(|e| CoreError::InvalidInput(format!("could not read ZIP archive: {e}")))?;

    let mut json_text: Option<String> = None;
    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| CoreError::InvalidInput(format!("could not read ZIP entry: {e}")))?;
        let name = entry.name().to_string();
        let lower = name.to_lowercase();
        // Guard against zip bombs: refuse entries that claim a huge
        // uncompressed size before allocating anything.
        const MAX_ENTRY_BYTES: u64 = 64 * 1024 * 1024;
        if (lower.ends_with("data.json") || lower.ends_with("data.pgp"))
            && entry.size() > MAX_ENTRY_BYTES
        {
            return Err(CoreError::InvalidInput("export entry is too large".into()));
        }
        if lower.ends_with("data.json") {
            let mut s = String::new();
            entry
                .read_to_string(&mut s)
                .map_err(|e| CoreError::InvalidInput(format!("could not read data.json: {e}")))?;
            if s.len() as u64 > MAX_ENTRY_BYTES {
                return Err(CoreError::InvalidInput("export entry is too large".into()));
            }
            json_text = Some(s);
            break;
        }
        if lower.ends_with("data.pgp") {
            let passphrase = passphrase.ok_or_else(|| {
                CoreError::InvalidInput(
                    "this export is PGP-encrypted — enter the export passphrase".into(),
                )
            })?;
            let mut armored = String::new();
            entry
                .read_to_string(&mut armored)
                .map_err(|e| CoreError::InvalidInput(format!("could not read data.pgp: {e}")))?;
            let plain = decrypt_pgp_symmetric(&armored, passphrase)?;
            json_text =
                Some(String::from_utf8(plain).map_err(|_| {
                    CoreError::InvalidInput("decrypted export is not UTF-8".into())
                })?);
            break;
        }
    }

    let json_text = json_text.ok_or_else(|| {
        CoreError::InvalidInput("no Proton Pass/data.json or data.pgp found in archive".into())
    })?;
    let value: Value = serde_json::from_str(&json_text)
        .map_err(|e| CoreError::InvalidInput(format!("invalid Proton Pass JSON export: {e}")))?;
    proton_json_value_to_items(&value)
}

/// Decrypts an armored OpenPGP message encrypted symmetrically with a
/// passphrase (Proton Pass export format). Uses the `pgp` crate with
/// symmetric + AES + SHA-2 features only.
pub fn decrypt_pgp_symmetric(armored: &str, passphrase: &str) -> Result<Vec<u8>> {
    use pgp::composed::Deserializable;
    use pgp::Message;
    use std::io::Cursor;

    let trimmed = armored.trim();
    let (parsed, _headers) = Message::from_armor_single(Cursor::new(trimmed.as_bytes()))
        .map_err(|_| CoreError::InvalidInput("could not read PGP message".into()))?;

    let pw = passphrase.to_string();
    let decrypter = parsed.decrypt_with_password(|| pw.clone()).map_err(|_| {
        CoreError::InvalidInput("could not decrypt PGP export — wrong passphrase?".into())
    })?;

    // MessageDecrypter yields Result<Message> chunks; collect the literal.
    let mut plain = Vec::new();
    for chunk in decrypter {
        let msg = chunk.map_err(|_| {
            CoreError::InvalidInput("could not decrypt PGP export — wrong passphrase?".into())
        })?;
        let decompressed = msg.decompress().map_err(|_| {
            CoreError::InvalidInput("decrypted PGP export could not be read".into())
        })?;
        match decompressed {
            Message::Literal(data) => plain.extend_from_slice(data.data()),
            Message::Compressed(_) => {
                if let Some(content) = decompressed.get_content().map_err(|_| {
                    CoreError::InvalidInput("decrypted PGP export could not be read".into())
                })? {
                    plain.extend_from_slice(&content);
                }
            }
            _ => {}
        }
    }
    if plain.is_empty() {
        return Err(CoreError::InvalidInput(
            "decrypted PGP export is empty".into(),
        ));
    }
    Ok(plain)
}

// ---------------------------------------------------------------------
// Google Authenticator migration (otpauth-migration://offline?data=…)
// ---------------------------------------------------------------------

/// Decodes one or more Google Authenticator export QR payloads into
/// standalone TOTP items. Hand-rolled protobuf wire decoding:
///
/// ```text
/// MigrationPayload { repeated OtpParameters otp_parameters = 1;
///                    int32 version = 2; int32 batch_size = 3; int32 batch_index = 4; }
/// OtpParameters    { bytes secret = 1; string name = 2; string issuer = 3;
///                    Algorithm algorithm = 4; DigitCount digits = 5;
///                    OtpType type = 6; int64 counter = 7; }
/// Algorithm: UNSPECIFIED=0 SHA1=1 SHA256=2 SHA512=3 MD5=4
/// DigitCount: SIX=1 EIGHT=2   OtpType: UNSPECIFIED=0 HOTP=1 TOTP=2
/// ```
pub fn import_google_migration(input: &str) -> Result<ImportReport> {
    let trimmed = input.trim();
    let b64 = if let Some(rest) = trimmed.strip_prefix("otpauth-migration://") {
        let query = rest.split_once('?').map(|(_, q)| q).unwrap_or(rest);
        query
            .split('&')
            .find_map(|p| p.strip_prefix("data="))
            .ok_or_else(|| CoreError::InvalidInput("migration URI has no data parameter".into()))?
    } else {
        trimmed
    };
    let url_decoded = percent_decode_str(b64);
    let bytes = base64_decode(url_decoded.trim())
        .map_err(|_| CoreError::InvalidInput("migration data is not valid base64".into()))?;

    let params_list = decode_migration_payload(&bytes)?;
    if params_list.is_empty() {
        return Err(CoreError::InvalidInput(
            "no accounts found in migration data".into(),
        ));
    }

    let mut items = Vec::new();
    let mut warnings = Vec::new();
    for p in &params_list {
        let name = p.name.trim();
        let issuer = p.issuer.trim();
        let account = if issuer.is_empty() || name.starts_with(issuer) {
            name.to_string()
        } else {
            format!("{issuer}:{name}")
        };
        let title = if !issuer.is_empty() {
            issuer.to_string()
        } else if !name.is_empty() {
            name.to_string()
        } else {
            "Authenticator".to_string()
        };
        let mut it = item(ItemKind::Totp, &title);
        it.totp = Some(TotpConfig {
            secret: crate::totp::base32_encode(&p.secret),
            issuer: issuer.to_string(),
            account,
            digits: p.digits,
            period: 30,
            algorithm: p.algorithm,
        });
        items.push(it);
    }
    let _ = &mut warnings;
    Ok(report(items, warnings, 0))
}

pub struct MigrationAccount {
    pub secret: Vec<u8>,
    pub name: String,
    pub issuer: String,
    pub algorithm: TotpAlgorithm,
    pub digits: u32,
}

fn decode_migration_payload(bytes: &[u8]) -> Result<Vec<MigrationAccount>> {
    let mut out = Vec::new();
    for (field, value) in decode_protobuf_fields(bytes)? {
        if field == 1 {
            if let PbValue::Bytes(b) = value {
                out.push(decode_otp_parameters(&b)?);
            }
        }
    }
    Ok(out)
}

fn decode_otp_parameters(bytes: &[u8]) -> Result<MigrationAccount> {
    let mut secret = Vec::new();
    let mut name = String::new();
    let mut issuer = String::new();
    let mut algorithm = TotpAlgorithm::Sha1;
    let mut digits: u32 = 6;
    for (field, value) in decode_protobuf_fields(bytes)? {
        match (field, value) {
            (1, PbValue::Bytes(b)) => secret = b,
            (2, PbValue::Bytes(b)) => name = String::from_utf8_lossy(&b).into_owned(),
            (3, PbValue::Bytes(b)) => issuer = String::from_utf8_lossy(&b).into_owned(),
            (4, PbValue::Varint(v)) => {
                algorithm = match v {
                    2 => TotpAlgorithm::Sha256,
                    3 => TotpAlgorithm::Sha512,
                    _ => TotpAlgorithm::Sha1,
                }
            }
            (5, PbValue::Varint(v)) => {
                digits = if v == 2 { 8 } else { 6 };
            }
            _ => {}
        }
    }
    if secret.is_empty() {
        return Err(CoreError::InvalidInput(
            "migration account has no secret".into(),
        ));
    }
    Ok(MigrationAccount {
        secret,
        name,
        issuer,
        algorithm,
        digits,
    })
}

#[derive(Debug)]
enum PbValue {
    Varint(u64),
    Bytes(Vec<u8>),
}

fn decode_protobuf_fields(bytes: &[u8]) -> Result<Vec<(u32, PbValue)>> {
    let mut fields = Vec::new();
    let mut pos = 0usize;
    while pos < bytes.len() {
        let (key, n) = read_varint(&bytes[pos..])?;
        pos += n;
        let field = (key >> 3) as u32;
        let wire = (key & 0x7) as u32;
        match wire {
            0 => {
                let (v, n) = read_varint(&bytes[pos..])?;
                pos += n;
                fields.push((field, PbValue::Varint(v)));
            }
            2 => {
                let (len, n) = read_varint(&bytes[pos..])?;
                pos += n;
                let len = len as usize;
                if pos + len > bytes.len() {
                    return Err(CoreError::InvalidInput("truncated migration data".into()));
                }
                fields.push((field, PbValue::Bytes(bytes[pos..pos + len].to_vec())));
                pos += len;
            }
            1 => {
                if pos + 8 > bytes.len() {
                    return Err(CoreError::InvalidInput("truncated migration data".into()));
                }
                pos += 8;
            }
            5 => {
                if pos + 4 > bytes.len() {
                    return Err(CoreError::InvalidInput("truncated migration data".into()));
                }
                pos += 4;
            }
            _ => {
                return Err(CoreError::InvalidInput(
                    "unsupported protobuf wire type".into(),
                ))
            }
        }
    }
    Ok(fields)
}

fn read_varint(bytes: &[u8]) -> Result<(u64, usize)> {
    let mut value: u64 = 0;
    let mut shift = 0u32;
    for (i, &b) in bytes.iter().enumerate() {
        value |= ((b & 0x7f) as u64) << shift;
        if b & 0x80 == 0 {
            return Ok((value, i + 1));
        }
        shift += 7;
        if shift >= 64 {
            break;
        }
    }
    Err(CoreError::InvalidInput(
        "invalid varint in migration data".into(),
    ))
}

fn percent_decode_str(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(v) = u8::from_radix_helper(hex) {
                    out.push(v);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

trait RadixHelper {
    fn from_radix_helper(s: &str) -> std::result::Result<u8, std::num::ParseIntError>;
}
impl RadixHelper for u8 {
    fn from_radix_helper(s: &str) -> std::result::Result<u8, std::num::ParseIntError> {
        u8::from_str_radix(s, 16)
    }
}

// ---------------------------------------------------------------------
// Text import: otpauth URIs / migration URIs / bare secrets
// ---------------------------------------------------------------------

/// Imports 2FA accounts from pasted text. Each non-empty line may be an
/// `otpauth://` URI, an `otpauth-migration://` URI, or a bare base32
/// secret optionally prefixed with `Issuer:account`.
pub fn import_totp_text(input: &str) -> Result<ImportReport> {
    let mut items = Vec::new();
    let mut warnings = Vec::new();

    for (n, raw_line) in input.lines().enumerate() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let line_no = n + 1;

        if line.starts_with("otpauth-migration://") {
            match import_google_migration(line) {
                Ok(r) => {
                    items.extend(r.items);
                    warnings.extend(r.warnings);
                }
                Err(e) => warnings.push(format!("Line {line_no}: {e}")),
            }
            continue;
        }
        if line.starts_with("otpauth://") {
            match parse_otpauth_uri(line) {
                Ok(cfg) => {
                    let title = if !cfg.issuer.trim().is_empty() {
                        cfg.issuer.clone()
                    } else {
                        "Authenticator".to_string()
                    };
                    let mut it = item(ItemKind::Totp, &title);
                    it.totp = Some(cfg);
                    items.push(it);
                }
                Err(e) => warnings.push(format!("Line {line_no}: {e}")),
            }
            continue;
        }
        // Bare secret, optionally "Issuer: account secret" / "Issuer:account|SECRET"
        let (issuer, account, secret_part) = split_secret_line(line);
        match crate::totp::normalize_base32_secret(secret_part) {
            Ok(secret) => {
                let title = if !issuer.is_empty() {
                    issuer.clone()
                } else {
                    "Authenticator".to_string()
                };
                let mut it = item(ItemKind::Totp, &title);
                it.totp = Some(TotpConfig {
                    secret,
                    issuer,
                    account,
                    digits: 6,
                    period: 30,
                    algorithm: TotpAlgorithm::Sha1,
                });
                items.push(it);
            }
            Err(e) => warnings.push(format!("Line {line_no}: {e}")),
        }
    }
    Ok(report(items, warnings, 0))
}

fn split_secret_line(line: &str) -> (String, String, &str) {
    // "Issuer: account SECRET" or "Issuer:account|SECRET" or bare secret
    if let Some(sep) = line.find('|') {
        let (left, right) = line.split_at(sep);
        let secret = right.trim_start_matches('|').trim();
        if let Some((issuer, account)) = left.split_once(':') {
            return (issuer.trim().into(), account.trim().into(), secret);
        }
        return (String::new(), String::new(), secret);
    }
    if let Some(colon) = line.find(':') {
        let candidate = &line[..colon];
        // Only treat as issuer label if the rest contains a plausible secret
        if !candidate.chars().any(|c| c.is_whitespace()) && candidate.len() <= 40 {
            let rest = line[colon + 1..].trim();
            // Take the last whitespace-separated token as the secret.
            if let Some(secret) = rest.split_whitespace().next_back() {
                let account = rest[..rest.len() - secret.len()]
                    .trim()
                    .trim_matches(':')
                    .trim();
                let account = if account.is_empty() {
                    candidate.trim()
                } else {
                    account
                };
                return (candidate.trim().into(), account.into(), secret);
            }
        }
    }
    (String::new(), String::new(), line)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROTON_CSV: &str = "type,name,url,email,username,password,note,totp,createTime,modifyTime,vault\n\
note,note title,,,,,this is my note,,1706621831,1707735222,Personal\n\
login,login title,\"https://example.com/, https://proton.me/\",example@example.com,john,password123,login note,otpauth://totp/login%20title:example@example.com?issuer=login%20title&secret=JBSWY3DPEHPK3PXP&algorithm=SHA1&digits=6&period=30,1707735320,1707735349,Personal\n\
alias,alias title,,aliastitle.skipping290@passdevpremium.com,,,alias note,,1707735363,1707735363,Personal\n\
creditCard,credit card title,,,,,\"{\"\"cardholderName\"\":\"\"John Doe\"\",\"\"number\"\":\"\"4242424242424242\"\",\"\"verificationNumber\"\":\"\"123\"\",\"\"expirationDate\"\":\"\"2024-02\"\",\"\"pin\"\":\"\"1234\"\",\"\"note\"\":\"\"cc note\"\"}\",,1707735447,1707735447,Second vault\n";

    #[test]
    fn proton_csv_current_schema() {
        let r = import_proton_csv(PROTON_CSV).unwrap();
        assert_eq!(r.items.len(), 4);
        // login
        let login = &r.items[1];
        assert_eq!(login.kind, ItemKind::Login);
        assert_eq!(login.username.as_deref(), Some("john"));
        assert_eq!(login.password.as_deref(), Some("password123"));
        assert_eq!(login.url.as_deref(), Some("https://example.com/"));
        assert_eq!(login.folder.as_deref(), Some("Personal"));
        assert!(login.totp.is_some());
        // alias kept as login with tag
        assert!(r.items[2].tags.contains(&"proton-alias".to_string()));
        // card from JSON note, pin folded into notes
        let card = &r.items[3];
        assert_eq!(card.kind, ItemKind::Card);
        assert_eq!(card.card_number.as_deref(), Some("4242424242424242"));
        assert!(card.notes.as_deref().unwrap_or("").contains("PIN: 1234"));
        // note
        assert_eq!(r.items[0].notes.as_deref(), Some("this is my note"));
    }

    #[test]
    fn proton_csv_legacy_without_email_column() {
        let legacy = "type,name,url,username,password,note,totp,createTime,modifyTime,vault\n\
login,login title,https://example.com/,example@example.com,password123,login note,,1707735320,1707735349,Personal\n";
        let r = import_proton_csv(legacy).unwrap();
        assert_eq!(r.items[0].username.as_deref(), Some("example@example.com"));
    }

    #[test]
    fn generic_csv_chrome_and_bitwarden() {
        let chrome = "name,url,username,password\nGitHub,https://github.com,octocat,secret1\n";
        let r = import_generic_csv(chrome).unwrap();
        assert_eq!(r.items[0].username.as_deref(), Some("octocat"));

        let bw = "folder,favorite,type,name,notes,fields,reprompt,login_uri,login_username,login_password,login_totp\n\
Personal,false,login,Example,note,,0,https://example.com,user1,pw1,\n";
        let r2 = import_generic_csv(bw).unwrap();
        assert_eq!(r2.items[0].folder.as_deref(), Some("Personal"));
        assert_eq!(r2.items[0].password.as_deref(), Some("pw1"));
    }

    #[test]
    fn import_csv_routes_by_layout_not_by_totp_column() {
        // Bitwarden also has `type` and `totp`-like columns; routing it
        // as Proton CSV would drop username/password entirely.
        let bw = "folder,favorite,type,name,notes,fields,reprompt,login_uri,login_username,login_password,login_totp\n\
Personal,false,login,Example,note,,0,https://example.com,user1,pw1,otpauth://totp/Example:user1?secret=JBSWY3DPEHPK3PXP\n";
        let r = import_csv(bw).unwrap();
        assert_eq!(r.items[0].username.as_deref(), Some("user1"));
        assert_eq!(r.items[0].password.as_deref(), Some("pw1"));
        assert!(r.items[0].totp.is_some(), "Bitwarden totp column parsed");

        // KeePass export (Group/Title/.../OTP) → generic, folder from Group.
        let kp = "Group,Title,Username,Password,URL,Notes,OTP\n\
Work\\\\GitHub,github,octo,pw2,https://github.com,,otpauth://totp/GitHub:octo?secret=JBSWY3DPEHPK3PXP\n";
        let r2 = import_csv(kp).unwrap();
        assert_eq!(r2.items[0].username.as_deref(), Some("octo"));
        assert_eq!(r2.items[0].folder.as_deref(), Some("GitHub"));
        assert!(r2.items[0].totp.is_some());

        // Proton CSV still routes to the Proton parser.
        let proton =
            "type,name,url,email,username,password,note,totp,createTime,modifyTime,vault\n\
login,login title,https://example.com,a@b.c,john,pw3,note,,1707735320,1707735349,Personal\n";
        let r3 = import_csv(proton).unwrap();
        assert_eq!(r3.items[0].username.as_deref(), Some("john"));
        assert_eq!(r3.items[0].folder.as_deref(), Some("Personal"));
    }

    #[test]
    fn csv_quoted_commas_and_newlines() {
        let csv =
            "name,url,username,password\n\"Last, First\",https://x.test,u,\"p,\"\"w\"\"\nline2\"\n";
        let (headers, rows) = parse_csv(csv);
        assert_eq!(headers.len(), 4);
        assert_eq!(rows[0][0], "Last, First");
        assert!(rows[0][3].contains("line2"));
    }

    fn migration_payload_fixture() -> Vec<u8> {
        // MigrationPayload { otp_parameters: [ { secret: b"Hello!\xde\xad\xbe\xef",
        //   name: "user@example.com", issuer: "GitHub", algorithm: SHA256(2), digits: EIGHT(2) } ] }
        fn len_field(out: &mut Vec<u8>, key: u8, bytes: &[u8]) {
            out.push(key);
            out.push(bytes.len() as u8);
            out.extend_from_slice(bytes);
        }
        let secret: &[u8] = b"Hello!\xde\xad\xbe\xef";
        let mut param = Vec::new();
        len_field(&mut param, 0x0A, secret); // field 1: secret
        len_field(&mut param, 0x12, b"user@example.com"); // field 2: name (16 bytes)
        len_field(&mut param, 0x1A, b"GitHub"); // field 3: issuer
        param.extend_from_slice(&[0x20, 2]); // field 4: SHA256
        param.extend_from_slice(&[0x28, 2]); // field 5: EIGHT digits
        let mut p = Vec::new();
        len_field(&mut p, 0x0A, &param); // field 1: otp_parameters
        p
    }

    #[test]
    fn google_migration_protobuf_decode() {
        use crate::kdf::base64_encode;
        let payload = migration_payload_fixture();
        let uri = format!(
            "otpauth-migration://offline?data={}",
            base64_encode(&payload)
        );
        let r = import_google_migration(&uri).unwrap();
        assert_eq!(r.items.len(), 1);
        let totp = r.items[0].totp.as_ref().unwrap();
        assert_eq!(totp.issuer, "GitHub");
        assert_eq!(totp.digits, 8);
        assert_eq!(totp.algorithm, TotpAlgorithm::Sha256);
        assert_eq!(
            crate::totp::base32_decode(&totp.secret).unwrap(),
            b"Hello!\xde\xad\xbe\xef".to_vec()
        );
    }

    #[test]
    fn totp_text_mixed_lines() {
        let text = "otpauth://totp/GitHub:octocat?secret=JBSWY3DPEHPK3PXP&issuer=GitHub\n\
JBSWY3DPEHPK3PXQ\n\
GitHub: user@example.com JBSWY3DPEHPK3PXP\n";
        let r = import_totp_text(text).unwrap();
        assert_eq!(r.items.len(), 3);
        assert_eq!(r.items[0].totp.as_ref().unwrap().issuer, "GitHub");
        assert_eq!(r.items[2].totp.as_ref().unwrap().issuer, "GitHub");
    }

    fn make_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
        use std::io::Write;
        use zip::write::SimpleFileOptions;
        let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (name, data) in entries {
            writer
                .start_file(*name, SimpleFileOptions::default())
                .unwrap();
            writer.write_all(data).unwrap();
        }
        writer.finish().unwrap().into_inner()
    }

    const PROTON_JSON_EXPORT: &str = r#"{
      "userId": "u1", "version": "1.20.0",
      "vaults": { "v1": { "name": "Personal", "folders": [], "items": [
        {"state": 1, "pinned": false, "createTime": 1700000000, "modifyTime": 1700000000,
         "data": {"type": "login", "metadata": {"name": "GitHub", "note": ""},
                  "content": {"itemEmail": "octo@example.com", "password": "pw123",
                              "urls": ["https://github.com"],
                              "totpUri": "otpauth://totp/GitHub:octo?secret=JBSWY3DPEHPK3PXP&issuer=GitHub"}}}
      ] } }
    }"#;

    #[test]
    fn proton_zip_plain_and_pgp() {
        // Plain ZIP with Proton Pass/data.json
        let plain = make_zip(&[("Proton Pass/data.json", PROTON_JSON_EXPORT.as_bytes())]);
        let r = import_proton_zip(&plain, None).unwrap();
        assert_eq!(r.items.len(), 1);
        assert_eq!(r.items[0].username.as_deref(), Some("octo@example.com"));
        assert!(r.items[0].totp.is_some());

        // PGP-encrypted ZIP (fixture encrypted with passphrase p4ssphr4se)
        let armored = include_bytes!("../tests/fixtures/proton-export.pgp.asc");
        let encrypted = make_zip(&[("Proton Pass/data.pgp", armored.as_slice())]);
        // Missing passphrase → clear error
        assert!(import_proton_zip(&encrypted, None).is_err());
        // Wrong passphrase → clear error
        assert!(import_proton_zip(&encrypted, Some("nope")).is_err());
        // Correct passphrase → imported items
        let ok = import_proton_zip(&encrypted, Some("p4ssphr4se")).unwrap();
        assert_eq!(ok.items.len(), 1);
        assert_eq!(ok.items[0].title, "GitHub");
        assert_eq!(ok.items[0].password.as_deref(), Some("pw123"));
        assert!(ok.items[0].totp.is_some());
    }

    #[test]
    fn proton_plain_json_items() {
        let json = r#"{
          "userId": "u1", "version": "1.20.0",
          "vaults": { "v1": { "name": "Personal",
            "folders": [{"folderId": "f1", "parentFolderId": null, "name": "Work"}],
            "items": [
              {"state": 1, "pinned": true, "folderId": "f1", "createTime": 1700000000, "modifyTime": 1700000100,
               "data": {"type": "login", "metadata": {"name": "GitHub", "note": ""},
                        "content": {"itemEmail": "a@b.c", "itemUsername": "octo", "password": "pw123",
                                    "urls": ["https://github.com"],
                                    "totpUri": "otpauth://totp/GitHub:octo?secret=JBSWY3DPEHPK3PXP&issuer=GitHub"}}},
             {"state": 1, "createTime": 1700000000, "modifyTime": 1700000000,
               "data": {"type": "creditCard", "metadata": {"name": "Visa", "note": "n"},
                        "content": {"cardholderName": "J Doe", "number": "4242424242424242",
                                    "verificationNumber": "123", "expirationDate": "2028-12", "pin": "9999"}}}
            ] } }
        }"#;
        let value: Value = serde_json::from_str(json).unwrap();
        let r = proton_json_value_to_items(&value).unwrap();
        assert_eq!(r.items.len(), 2);
        assert!(r.items[0].favorite);
        assert_eq!(r.items[0].folder.as_deref(), Some("Work"));
        assert!(r.items[0].totp.is_some());
        assert_eq!(r.items[1].kind, ItemKind::Card);
        assert!(r.items[1]
            .notes
            .as_deref()
            .unwrap_or("")
            .contains("PIN: 9999"));
    }
}
