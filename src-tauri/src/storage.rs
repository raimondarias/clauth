//! Vault file persistence.
//!
//! Every write is atomic and durable (temp file, fsync, rename), and the
//! file being replaced is kept next to the vault so that a bad save or a
//! wrong backup import can be undone by hand:
//!
//! - `vault.clauth.json.bak` is the version before the last save.
//! - `backups/pre-import-*.clauth.json` are vaults replaced by an import.
//!
//! All of these are encrypted envelopes; no plaintext is ever written.

use clauth_core::crypto::{check_envelope, EncryptedVault};
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// How many replaced vaults are kept after backup imports.
const KEPT_IMPORT_BACKUPS: usize = 5;
const IMPORT_BACKUP_PREFIX: &str = "pre-import-";

fn sibling(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(suffix);
    path.with_file_name(name)
}

/// Writes `bytes` to `path` so that a crash leaves either the old file or
/// the new one, never a mix. The file is readable by its owner only.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let parent = path.parent().filter(|p| !p.as_os_str().is_empty());
    if let Some(parent) = parent {
        fs::create_dir_all(parent)?;
    }
    let tmp = sibling(path, ".tmp");
    // A stale temp file would keep its old permissions.
    match fs::remove_file(&tmp) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(&tmp)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    fs::rename(&tmp, path)?;
    // Make the rename itself durable. Not possible on Windows.
    #[cfg(unix)]
    if let Some(parent) = parent {
        fs::File::open(parent)?.sync_all()?;
    }
    Ok(())
}

pub fn read_envelope(path: &Path) -> Result<EncryptedVault, String> {
    let raw = fs::read_to_string(path).map_err(|e| format!("could not read vault file: {e}"))?;
    serde_json::from_str(&raw).map_err(|e| format!("vault file is corrupted: {e}"))
}

fn to_json(envelope: &EncryptedVault) -> Result<String, String> {
    serde_json::to_string_pretty(envelope).map_err(|e| format!("could not serialize vault: {e}"))
}

/// Saves the vault, keeping the previous version as `.bak`.
pub fn save_vault(path: &Path, envelope: &EncryptedVault) -> Result<(), String> {
    let json = to_json(envelope)?;
    if path.exists() {
        let previous = fs::read(path).map_err(|e| format!("could not read vault: {e}"))?;
        write_atomic(&sibling(path, ".bak"), &previous)
            .map_err(|e| format!("could not keep the previous vault: {e}"))?;
    }
    write_atomic(path, json.as_bytes()).map_err(|e| format!("could not write vault: {e}"))
}

/// Saves after a credential change. The `.bak` copy is overwritten too, so
/// the replaced password or recovery code does not linger on disk.
pub fn save_vault_after_rekey(path: &Path, envelope: &EncryptedVault) -> Result<(), String> {
    let json = to_json(envelope)?;
    write_atomic(path, json.as_bytes()).map_err(|e| format!("could not write vault: {e}"))?;
    write_atomic(&sibling(path, ".bak"), json.as_bytes())
        .map_err(|e| format!("saved, but the old copy could not be replaced: {e}"))
}

pub fn export_backup(path: &Path, destination: &Path) -> Result<(), String> {
    let json = to_json(&read_envelope(path)?)?;
    write_atomic(destination, json.as_bytes())
        .map_err(|e| format!("could not write backup file: {e}"))
}

/// Replaces the local vault with a backup file, after validating it and
/// preserving the current vault under `backups/`.
pub fn import_backup(path: &Path, source: &Path, now: u64) -> Result<EncryptedVault, String> {
    let raw = fs::read_to_string(source).map_err(|e| format!("could not read file: {e}"))?;
    let envelope: EncryptedVault =
        serde_json::from_str(&raw).map_err(|e| format!("not a Clauth backup file: {e}"))?;
    check_envelope(&envelope).map_err(|_| "not a supported Clauth backup file".to_string())?;
    replace_vault(path, &envelope, now)?;
    Ok(envelope)
}

/// Saves `envelope` over the current vault, preserving the latter.
pub fn replace_vault(path: &Path, envelope: &EncryptedVault, now: u64) -> Result<(), String> {
    if path.exists() {
        let current = fs::read(path).map_err(|e| format!("could not read vault: {e}"))?;
        let dir = path.with_file_name("backups");
        let mut kept = dir.join(format!("{IMPORT_BACKUP_PREFIX}{now:020}.clauth.json"));
        let mut n = 1;
        while kept.exists() {
            kept = dir.join(format!("{IMPORT_BACKUP_PREFIX}{now:020}-{n}.clauth.json"));
            n += 1;
        }
        write_atomic(&kept, &current)
            .map_err(|e| format!("could not preserve the current vault: {e}"))?;
        prune_import_backups(&dir);
    }
    save_vault(path, envelope)
}

/// Best effort: failing to delete an old copy must not fail the import.
fn prune_import_backups(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut names: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with(IMPORT_BACKUP_PREFIX))
        })
        .collect();
    names.sort();
    let excess = names.len().saturating_sub(KEPT_IMPORT_BACKUPS);
    for old in names.into_iter().take(excess) {
        let _ = fs::remove_file(old);
    }
}

/// Copies a vault created under an earlier application identifier into
/// the current data directory. The original is left in place.
pub fn migrate_legacy_vault(legacy: &Path, current: &Path) -> io::Result<()> {
    if current.exists() || !legacy.exists() {
        return Ok(());
    }
    write_atomic(current, &fs::read(legacy)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use clauth_core::kdf::KdfParams;
    use clauth_core::{VaultData, VaultSession};

    struct TempDir(PathBuf);

    impl TempDir {
        fn new() -> Self {
            let dir = std::env::temp_dir().join(format!("clauth-test-{}", uuid::Uuid::new_v4()));
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn envelope() -> (VaultSession, EncryptedVault) {
        let (session, envelope, _) = VaultSession::create_with_kdf(
            "test-password-123",
            VaultData::default(),
            KdfParams::generate_fast_for_tests(),
        )
        .unwrap();
        (session, envelope)
    }

    #[test]
    fn save_keeps_previous_version() {
        let dir = TempDir::new();
        let path = dir.0.join("vault.clauth.json");
        let (mut session, first) = envelope();
        save_vault(&path, &first).unwrap();
        save_vault(&path, &session.save().unwrap()).unwrap();

        assert_eq!(read_envelope(&path).unwrap().revision, 2);
        assert_eq!(read_envelope(&sibling(&path, ".bak")).unwrap().revision, 1);
    }

    #[cfg(unix)]
    #[test]
    fn vault_is_owner_readable_only() {
        use std::os::unix::fs::PermissionsExt;
        let dir = TempDir::new();
        let path = dir.0.join("vault.clauth.json");
        save_vault(&path, &envelope().1).unwrap();
        let mode = fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[test]
    fn import_preserves_replaced_vault_and_prunes() {
        let dir = TempDir::new();
        let path = dir.0.join("vault.clauth.json");
        let source = dir.0.join("backup.json");
        let original = envelope().1;
        save_vault(&path, &original).unwrap();
        export_backup(&path, &source).unwrap();

        for _ in 0..KEPT_IMPORT_BACKUPS + 2 {
            import_backup(&path, &source, 42).unwrap();
        }
        let kept = fs::read_dir(dir.0.join("backups")).unwrap().count();
        assert_eq!(kept, KEPT_IMPORT_BACKUPS);
    }

    #[test]
    fn rejected_import_leaves_vault_untouched() {
        let dir = TempDir::new();
        let path = dir.0.join("vault.clauth.json");
        let source = dir.0.join("bad.json");
        save_vault(&path, &envelope().1).unwrap();
        let before = fs::read(&path).unwrap();

        let mut bad = envelope().1;
        bad.version = 99;
        fs::write(&source, serde_json::to_string(&bad).unwrap()).unwrap();
        assert!(import_backup(&path, &source, 1).is_err());
        assert_eq!(fs::read(&path).unwrap(), before);
        assert!(!dir.0.join("backups").exists());
    }
}
