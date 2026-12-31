//! Unlock with Touch ID or Windows Hello.
//!
//! `device-unlock.json` sits next to the vault and holds the vault key
//! wrapped under a random device key, plus that device key sealed by the
//! platform. It is never exported, and is deleted whenever the master
//! password or recovery code changes, or the vault is replaced.

use crate::storage;
use clauth_core::crypto::{EncryptedVault, WrappedKey};
use clauth_core::kdf::{base64_decode, base64_encode};
use clauth_core::VaultSession;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize)]
struct DeviceUnlock {
    sealed_key_b64: String,
    wrapped_dek: WrappedKey,
}

fn file(vault: &Path) -> PathBuf {
    vault.with_file_name("device-unlock.json")
}

pub fn is_enabled(vault: &Path) -> bool {
    file(vault).exists()
}

pub fn disable(vault: &Path) -> Result<(), String> {
    match fs::remove_file(file(vault)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            Err(format!("could not turn off biometric unlock: {e}"))
        }
        _ => {
            clauth_biometric::forget();
            Ok(())
        }
    }
}

/// The caller must have verified the master password.
pub fn enable(vault: &Path, session: &VaultSession) -> Result<(), String> {
    let (wrapped_dek, device_key) = session.wrap_for_device().map_err(|e| e.to_string())?;
    let sealed = clauth_biometric::seal(&device_key).map_err(|e| e.to_string())?;
    let json = serde_json::to_vec(&DeviceUnlock {
        sealed_key_b64: base64_encode(&sealed),
        wrapped_dek,
    })
    .map_err(|e| e.to_string())?;
    storage::write_atomic(&file(vault), &json)
        .map_err(|e| format!("could not turn on biometric unlock: {e}"))
}

/// Shows the biometric prompt and opens the vault.
pub fn unlock(vault: &Path, envelope: &EncryptedVault) -> Result<VaultSession, String> {
    let raw = fs::read(file(vault)).map_err(|_| "biometric unlock is not set up".to_string())?;
    let stored: DeviceUnlock =
        serde_json::from_slice(&raw).map_err(|_| "biometric unlock data is damaged".to_string())?;
    let sealed = base64_decode(&stored.sealed_key_b64).map_err(|e| e.to_string())?;
    let device_key =
        clauth_biometric::unseal(&sealed, "unlock your vault").map_err(|e| e.to_string())?;
    VaultSession::unlock_with_device_key(envelope, &stored.wrapped_dek, &device_key).map_err(|_| {
        "Biometric unlock no longer matches this vault. Use your master password.".to_string()
    })
}
