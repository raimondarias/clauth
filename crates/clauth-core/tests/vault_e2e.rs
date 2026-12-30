//! End-to-end tests over the on-disk envelope format: exactly what the
//! Tauri layer writes to `vault.clauth.json` and what a cloud backup
//! contains. Proves that no plaintext secret ever appears in the file.

use clauth_core::crypto::{EncryptedVault, VaultSession};
use clauth_core::kdf::KdfParams;
use clauth_core::vault::{VaultData, VaultItem};
use clauth_core::{ItemKind, TotpConfig};

fn fast_params() -> KdfParams {
    KdfParams::generate_fast_for_tests()
}

fn sample_vault() -> VaultData {
    let mut data = VaultData::default();
    let mut login = VaultItem::new(ItemKind::Login, "GitHub", 1_700_000_000);
    login.username = Some("octocat@example.com".into());
    login.password = Some("super-secret-password-123!".into());
    login.url = Some("https://github.com".into());
    login.totp = Some(TotpConfig {
        secret: "JBSWY3DPEHPK3PXP".into(),
        issuer: "GitHub".into(),
        account: "octocat@example.com".into(),
        digits: 6,
        period: 30,
        algorithm: Default::default(),
    });
    data.upsert(login, 1_700_000_000);

    let mut note = VaultItem::new(ItemKind::Note, "Diary", 1_700_000_100);
    note.notes = Some("Meet at the old pier at midnight. Code word: swordfish.".into());
    data.upsert(note, 1_700_000_100);
    data
}

#[test]
fn envelope_file_contains_no_plaintext_secrets() {
    let (mut session, envelope, _recovery) =
        VaultSession::create_with_kdf("my-master-password", sample_vault(), fast_params()).unwrap();

    // Serialize exactly like the Tauri layer does when writing the file.
    let file_json = serde_json::to_string_pretty(&envelope).unwrap();

    for secret in [
        "super-secret-password-123!",
        "JBSWY3DPEHPK3PXP",
        "swordfish",
        "octocat@example.com",
        "Meet at the old pier",
    ] {
        assert!(
            !file_json.contains(secret),
            "plaintext secret leaked into vault file: {secret}"
        );
    }
    // Format sanity: it really is our envelope.
    assert!(file_json.contains("clauth-vault"));
    assert!(file_json.contains("wrapped_dek_master"));

    // Mutations + saves keep working on the same session.
    let mut edited = session.data.items[0].clone();
    edited.title = "GitHub (work)".into();
    session.data.upsert(edited, 1_700_000_200);
    let envelope2 = session.save().unwrap();
    assert_eq!(envelope2.revision, envelope.revision + 1);

    // The file roundtrip (parse from JSON text) unlocks identically.
    let text = serde_json::to_string(&envelope2).unwrap();
    let parsed: EncryptedVault = serde_json::from_str(&text).unwrap();
    let unlocked = VaultSession::unlock_with_password(&parsed, "my-master-password").unwrap();
    let login = &unlocked.data.items[0];
    assert_eq!(login.title, "GitHub (work)");
    assert_eq!(
        login.password.as_deref(),
        Some("super-secret-password-123!")
    );
    assert_eq!(login.totp.as_ref().unwrap().secret, "JBSWY3DPEHPK3PXP");

    // Wrong password: same opaque failure as corruption.
    assert!(VaultSession::unlock_with_password(&parsed, "nope-nope-nope").is_err());
}

#[test]
fn recovery_unlock_full_flow() {
    let (_, envelope, recovery) =
        VaultSession::create_with_kdf("original-password", sample_vault(), fast_params()).unwrap();

    // 1) Recovery unlock works and flags needs-new-password.
    let mut session = VaultSession::unlock_with_recovery(&envelope, &recovery).unwrap();
    assert!(session.needs_new_password());
    assert_eq!(session.data.items.len(), 2);

    // 2) Saves are refused until a new password is set.
    assert!(session.save().is_err());

    // 3) Set a new password: old one dies, new one + recovery code work.
    let envelope2 = session
        .set_master_password_with_params("brand-new-master-password", fast_params())
        .unwrap();
    assert!(!session.needs_new_password());
    assert!(VaultSession::unlock_with_password(&envelope2, "original-password").is_err());
    assert!(VaultSession::unlock_with_password(&envelope2, "brand-new-master-password").is_ok());
    assert!(VaultSession::unlock_with_recovery(&envelope2, &recovery).is_ok());

    // 4) Data survived the whole flow.
    let again =
        VaultSession::unlock_with_password(&envelope2, "brand-new-master-password").unwrap();
    assert_eq!(again.data.items[1].title, "Diary");
}
