//! Exports meant to leave Clauth: CSV in the Proton Pass column layout (which
//! most managers can read), optionally sealed with a passphrase as OpenPGP.
//! Both carry every secret, so callers must re-authenticate the user first.
//!
//! Trashed items are left out. Favorites, tags and group colors have no
//! column and are not exported.

use crate::error::{CoreError, Result};
use crate::totp::{TotpAlgorithm, TotpConfig};
use crate::vault::{ItemKind, VaultData, VaultItem};
use pgp::composed::{ArmorOptions, MessageBuilder};
use pgp::crypto::hash::HashAlgorithm;
use pgp::crypto::sym::SymmetricKeyAlgorithm;
use pgp::types::{Password, StringToKey};
use zeroize::Zeroizing;

/// Highest iteration count OpenPGP can express (about 65 MB hashed). Argon2
/// is not used because widely installed GnuPG versions cannot read it.
const S2K_COUNT: u8 = 255;

fn field(out: &mut String, value: &str) {
    out.push('"');
    for c in value.chars() {
        if c == '"' {
            out.push('"');
        }
        out.push(c);
    }
    out.push('"');
}

fn encode(value: &str) -> String {
    value
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                char::from(b).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn otpauth_uri(totp: &TotpConfig, title: &str) -> String {
    let account = if totp.account.is_empty() {
        title
    } else {
        &totp.account
    };
    let label = if totp.issuer.is_empty() {
        encode(account)
    } else {
        format!("{}:{}", encode(&totp.issuer), encode(account))
    };
    let algorithm = match totp.algorithm {
        TotpAlgorithm::Sha1 => "SHA1",
        TotpAlgorithm::Sha256 => "SHA256",
        TotpAlgorithm::Sha512 => "SHA512",
    };
    let secret: String = totp.secret.chars().filter(|c| !c.is_whitespace()).collect();
    let mut uri = format!(
        "otpauth://totp/{label}?secret={}&algorithm={algorithm}&digits={}&period={}",
        encode(&secret),
        totp.digits,
        totp.period
    );
    if !totp.issuer.is_empty() {
        uri.push_str("&issuer=");
        uri.push_str(&encode(&totp.issuer));
    }
    uri
}

fn row(out: &mut String, item: &VaultItem) {
    let text = |v: &Option<String>| v.clone().unwrap_or_default();
    let (kind, note) = match item.kind {
        ItemKind::Card => (
            "creditCard",
            serde_json::json!({
                "cardholderName": text(&item.cardholder_name),
                "number": text(&item.card_number),
                "verificationNumber": text(&item.card_cvc),
                "expirationDate": text(&item.card_expiry),
                "note": text(&item.notes),
            })
            .to_string(),
        ),
        ItemKind::Note => ("note", text(&item.notes)),
        _ => ("login", text(&item.notes)),
    };
    let totp = item
        .totp
        .as_ref()
        .map(|t| otpauth_uri(t, &item.title))
        .unwrap_or_default();
    let columns = [
        kind,
        &item.title,
        &text(&item.url),
        "",
        &text(&item.username),
        &text(&item.password),
        &note,
        &totp,
        &item.created_at.to_string(),
        &item.updated_at.to_string(),
        &text(&item.folder),
    ];
    for (i, value) in columns.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        field(out, value);
    }
    out.push_str("\r\n");
}

/// Every live item as plaintext CSV.
pub fn to_csv(data: &VaultData) -> Zeroizing<String> {
    let mut out = Zeroizing::new(String::from(
        "type,name,url,email,username,password,note,totp,createTime,modifyTime,vault\r\n",
    ));
    for item in data.items.iter().filter(|i| i.deleted_at.is_none()) {
        row(&mut out, item);
    }
    out
}

/// The CSV as an armored, passphrase-encrypted OpenPGP message.
pub fn to_pgp(data: &VaultData, passphrase: &str) -> Result<String> {
    let failed = |_| CoreError::InvalidInput("could not encrypt the export".into());
    let mut rng = rand_pgp::rng();
    let csv = to_csv(data);
    let s2k = StringToKey::new_iterated(&mut rng, HashAlgorithm::Sha256, S2K_COUNT);
    let mut builder = MessageBuilder::from_bytes("clauth-export.csv", csv.as_bytes().to_vec())
        .seipd_v1(&mut rng, SymmetricKeyAlgorithm::AES256);
    builder
        .encrypt_with_password(s2k, &Password::from(passphrase))
        .map_err(failed)?;
    builder
        .to_armored_string(&mut rng, ArmorOptions::default())
        .map_err(failed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::import::{decrypt_pgp_symmetric, import_csv};

    fn sample() -> VaultData {
        let mut login = VaultItem::new(ItemKind::Login, "Git, \"Hub\"", 10);
        login.username = Some("octo".into());
        login.password = Some("p,a\"ss\nword ñ".into());
        login.url = Some("https://github.com".into());
        login.folder = Some("Work".into());
        login.totp = Some(TotpConfig {
            secret: "JBSWY3DPEHPK3PXP".into(),
            issuer: "Git Hub".into(),
            account: "a&b@example.com".into(),
            digits: 8,
            period: 60,
            algorithm: TotpAlgorithm::Sha256,
        });
        let mut card = VaultItem::new(ItemKind::Card, "Visa", 10);
        card.card_number = Some("4242424242424242".into());
        card.card_cvc = Some("123".into());
        card.cardholder_name = Some("Jane".into());
        card.card_expiry = Some("12/28".into());
        card.notes = Some("travel".into());
        let mut trashed = VaultItem::new(ItemKind::Login, "Gone", 10);
        trashed.deleted_at = Some(20);
        VaultData {
            items: vec![login, card, trashed],
            ..VaultData::default()
        }
    }

    #[test]
    fn csv_round_trips_through_the_importer() {
        let data = sample();
        let back = import_csv(&to_csv(&data)).unwrap().items;
        assert_eq!(back.len(), 2);
        for (a, b) in data.items.iter().zip(&back) {
            assert_eq!(a.title, b.title);
            assert_eq!(a.username, b.username);
            assert_eq!(a.password, b.password);
            assert_eq!(a.url, b.url);
            assert_eq!(a.folder, b.folder);
            assert_eq!(a.notes, b.notes);
            assert_eq!(a.card_number, b.card_number);
            assert_eq!(a.card_cvc, b.card_cvc);
            assert_eq!(a.cardholder_name, b.cardholder_name);
            assert_eq!(a.card_expiry, b.card_expiry);
        }
        let (a, b) = (
            data.items[0].totp.as_ref().unwrap(),
            back[0].totp.as_ref().unwrap(),
        );
        assert_eq!(a.secret, b.secret);
        assert_eq!(a.issuer, b.issuer);
        assert_eq!(a.account, b.account);
        assert_eq!((a.digits, a.period), (b.digits, b.period));
    }

    #[test]
    fn pgp_opens_only_with_the_passphrase() {
        let data = sample();
        let armored = to_pgp(&data, "correct horse battery").unwrap();
        assert!(armored.starts_with("-----BEGIN PGP MESSAGE-----"));
        assert!(!armored.contains("octo"));
        let plain = decrypt_pgp_symmetric(&armored, "correct horse battery").unwrap();
        assert_eq!(plain, to_csv(&data).as_bytes());
        assert!(decrypt_pgp_symmetric(&armored, "wrong passphrase").is_err());
    }
}
