//! Automatic encrypted backups to a folder the user picks (typically one that
//! iCloud Drive, Google Drive or Dropbox already syncs).
//!
//! One file per day, overwritten by later saves that day; the newest
//! [`KEPT`] days are kept. Only the encrypted envelope is ever written.

use crate::storage;
use clauth_core::crypto::EncryptedVault;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

const KEPT: usize = 14;
const PREFIX: &str = "clauth-auto-";
const SUFFIX: &str = ".clauth.json";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Settings {
    pub folder: Option<PathBuf>,
    /// Unix seconds of the last copy that succeeded.
    pub last_success: Option<u64>,
    /// Why the last attempt failed, if it did.
    pub last_error: Option<String>,
}

fn settings_file(vault: &Path) -> PathBuf {
    vault.with_file_name("auto-backup.json")
}

pub fn load(vault: &Path) -> Settings {
    fs::read(settings_file(vault))
        .ok()
        .and_then(|raw| serde_json::from_slice(&raw).ok())
        .unwrap_or_default()
}

fn store(vault: &Path, settings: &Settings) -> Result<(), String> {
    let json = serde_json::to_vec(settings).map_err(|e| e.to_string())?;
    storage::write_atomic(&settings_file(vault), &json)
        .map_err(|e| format!("could not save the backup settings: {e}"))
}

pub fn set_folder(vault: &Path, folder: Option<PathBuf>) -> Result<(), String> {
    if let Some(folder) = &folder {
        if !folder.is_dir() {
            return Err("choose an existing folder".to_string());
        }
    }
    store(
        vault,
        &Settings {
            folder,
            ..Settings::default()
        },
    )
}

/// Civil date (UTC) for a Unix timestamp, as `YYYY-MM-DD`.
pub(crate) fn date(unix: u64) -> String {
    // Howard Hinnant's days-to-civil algorithm.
    let days = unix / 86_400 + 719_468;
    let era = days / 146_097;
    let doe = days % 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + u64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

fn copy_to(folder: &Path, envelope: &EncryptedVault, now: u64) -> Result<(), String> {
    // Do not recreate a folder that went away (an unplugged drive).
    if !folder.is_dir() {
        return Err("the backup folder is not available".to_string());
    }
    let json = serde_json::to_vec_pretty(envelope).map_err(|e| e.to_string())?;
    storage::write_atomic(
        &folder.join(format!("{PREFIX}{}{SUFFIX}", date(now))),
        &json,
    )
    .map_err(|e| format!("could not write the backup: {e}"))?;

    let mut ours: Vec<PathBuf> = fs::read_dir(folder)
        .map_err(|e| e.to_string())?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with(PREFIX) && n.ends_with(SUFFIX))
        })
        .collect();
    ours.sort();
    let excess = ours.len().saturating_sub(KEPT);
    for old in ours.into_iter().take(excess) {
        let _ = fs::remove_file(old);
    }
    Ok(())
}

/// Called after every save. A failing backup never fails the save; it is
/// recorded so the interface can say so.
pub fn run(vault: &Path, envelope: &EncryptedVault, now: u64) {
    let mut settings = load(vault);
    let Some(folder) = settings.folder.clone() else {
        return;
    };
    match copy_to(&folder, envelope, now) {
        Ok(()) => {
            settings.last_success = Some(now);
            settings.last_error = None;
        }
        Err(e) => settings.last_error = Some(e),
    }
    let _ = store(vault, &settings);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_dates() {
        assert_eq!(date(0), "1970-01-01");
        assert_eq!(date(951_782_400), "2000-02-29");
        assert_eq!(date(1_798_675_200), "2026-12-31");
    }

    #[test]
    fn keeps_one_file_per_day_and_prunes() {
        let dir = std::env::temp_dir().join(format!("clauth-ab-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let (_, envelope, _) = clauth_core::VaultSession::create_with_kdf(
            "test-password-123",
            Default::default(),
            clauth_core::kdf::KdfParams::generate_fast_for_tests(),
        )
        .unwrap();
        fs::write(dir.join("unrelated.json"), "keep").unwrap();
        for day in 0..KEPT as u64 + 3 {
            copy_to(&dir, &envelope, day * 86_400).unwrap();
            copy_to(&dir, &envelope, day * 86_400 + 60).unwrap();
        }
        assert_eq!(fs::read_dir(&dir).unwrap().count(), KEPT + 1);
        assert!(dir.join("unrelated.json").exists());
        fs::remove_dir_all(&dir).unwrap();
    }
}
