//! Clauth Tauri backend.
//!
//! Thin OS-facing layer over `clauth-core`: owns the encrypted vault file
//! in the platform app-data directory and the in-memory unlocked session.
//! No secret ever leaves this process except through the explicit,
//! on-demand `vault_reveal` / `totp_now` commands (the vault list sent to
//! the WebView is redacted).

use clauth_core::crypto::EncryptedVault;
use clauth_core::import::{import_csv, import_proton_zip, import_totp_text};
use clauth_core::totp::{parse_otpauth_uri, remaining, totp_code, TotpConfig};
use clauth_core::{
    generate_passphrase, generate_password, now_unix, PasswordOptions, VaultData, VaultSession,
};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::Manager;
use uuid::Uuid;

const VAULT_FILENAME: &str = "vault.clauth.json";

struct AppState {
    session: Mutex<Option<VaultSession>>,
    vault_path: Mutex<Option<PathBuf>>,
}

impl AppState {
    fn new() -> Self {
        Self {
            session: Mutex::new(None),
            vault_path: Mutex::new(None),
        }
    }

    fn path(&self) -> Result<PathBuf, String> {
        self.vault_path
            .lock()
            .map_err(|_| "internal state lock poisoned".to_string())?
            .clone()
            .ok_or_else(|| "vault path not initialised".to_string())
    }

    fn read_envelope(&self) -> Result<EncryptedVault, String> {
        let path = self.path()?;
        let raw = std::fs::read_to_string(&path)
            .map_err(|e| format!("could not read vault file: {e}"))?;
        serde_json::from_str(&raw).map_err(|e| format!("vault file is corrupted: {e}"))
    }

    fn write_envelope(&self, envelope: &EncryptedVault) -> Result<(), String> {
        let path = self.path()?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("could not create vault directory: {e}"))?;
        }
        let json = serde_json::to_string_pretty(envelope)
            .map_err(|e| format!("could not serialize vault: {e}"))?;
        // Write to a temp file in the same directory, then rename, so a
        // crash mid-save can never leave a half-written vault behind.
        let tmp = path.with_extension("clauth.json.tmp");
        std::fs::write(&tmp, json).map_err(|e| format!("could not write vault: {e}"))?;
        std::fs::rename(&tmp, &path).map_err(|e| format!("could not persist vault: {e}"))?;
        Ok(())
    }

    fn with_session<T>(
        &self,
        f: impl FnOnce(&mut VaultSession) -> Result<T, String>,
    ) -> Result<T, String> {
        let mut guard = self
            .session
            .lock()
            .map_err(|_| "internal state lock poisoned".to_string())?;
        let session = guard
            .as_mut()
            .ok_or_else(|| "vault is locked".to_string())?;
        f(session)
    }
}

type CmdResult<T> = Result<T, String>;

fn map_err(e: clauth_core::CoreError) -> String {
    match e {
        clauth_core::CoreError::InvalidCredentialsOrCorrupt => {
            "Invalid master password, or the vault file is corrupted.".to_string()
        }
        other => other.to_string(),
    }
}

#[derive(Serialize)]
pub struct VaultStatus {
    pub exists: bool,
    pub unlocked: bool,
    pub needs_new_password: bool,
    pub revision: Option<u64>,
}

#[derive(Serialize)]
pub struct CreateResult {
    /// Shown once — the user must store it somewhere safe (offline).
    pub recovery_code: String,
}

#[derive(Serialize)]
pub struct RevealResult {
    pub password: Option<String>,
    pub card_number: Option<String>,
    pub card_cvc: Option<String>,
    pub totp_secret: Option<String>,
}

#[derive(Serialize)]
pub struct TotpNow {
    pub code: String,
    pub remaining_secs: u64,
    pub period: u64,
    pub digits: u32,
}

#[tauri::command]
fn vault_status(state: tauri::State<'_, AppState>) -> CmdResult<VaultStatus> {
    let exists = state.path().map(|p| p.exists()).unwrap_or(false);
    let guard = state
        .session
        .lock()
        .map_err(|_| "internal state lock poisoned".to_string())?;
    let revision = guard.as_ref().map(|s| s.revision);
    Ok(VaultStatus {
        exists,
        unlocked: guard.is_some(),
        needs_new_password: guard
            .as_ref()
            .map(|s| s.needs_new_password())
            .unwrap_or(false),
        revision,
    })
}

#[tauri::command]
fn vault_create(state: tauri::State<'_, AppState>, password: String) -> CmdResult<CreateResult> {
    if state.path()?.exists() {
        return Err("a vault already exists on this device".to_string());
    }
    let (session, envelope, recovery_code) =
        VaultSession::create(&password, VaultData::default()).map_err(map_err)?;
    state.write_envelope(&envelope)?;
    *state
        .session
        .lock()
        .map_err(|_| "internal state lock poisoned".to_string())? = Some(session);
    Ok(CreateResult { recovery_code })
}

#[tauri::command]
fn vault_unlock(state: tauri::State<'_, AppState>, password: String) -> CmdResult<()> {
    let envelope = state.read_envelope()?;
    let session = VaultSession::unlock_with_password(&envelope, &password).map_err(map_err)?;
    *state
        .session
        .lock()
        .map_err(|_| "internal state lock poisoned".to_string())? = Some(session);
    Ok(())
}

#[tauri::command]
fn vault_unlock_recovery(
    state: tauri::State<'_, AppState>,
    recovery_code: String,
) -> CmdResult<()> {
    let envelope = state.read_envelope()?;
    let session = VaultSession::unlock_with_recovery(&envelope, &recovery_code).map_err(map_err)?;
    *state
        .session
        .lock()
        .map_err(|_| "internal state lock poisoned".to_string())? = Some(session);
    Ok(())
}

/// Sets a new master password. Used both after recovery-unlock (mandatory)
/// and for a normal password change while unlocked.
#[tauri::command]
fn vault_set_password(state: tauri::State<'_, AppState>, new_password: String) -> CmdResult<()> {
    let envelope = state.with_session(|s| s.set_master_password(&new_password).map_err(map_err))?;
    state.write_envelope(&envelope)
}

#[tauri::command]
fn vault_lock(state: tauri::State<'_, AppState>) -> CmdResult<()> {
    let mut guard = state
        .session
        .lock()
        .map_err(|_| "internal state lock poisoned".to_string())?;
    if let Some(mut session) = guard.take() {
        session.lock();
    }
    Ok(())
}

#[tauri::command]
fn vault_get(state: tauri::State<'_, AppState>) -> CmdResult<clauth_core::VaultDataView> {
    state.with_session(|s| Ok(s.data.redacted_view()))
}

/// Persists the full vault data sent by the frontend. Secret fields that
/// arrive empty/absent (redacted saves) preserve the stored secrets.
#[tauri::command]
fn vault_save(state: tauri::State<'_, AppState>, data: VaultData) -> CmdResult<u64> {
    let envelope = state.with_session(|s| {
        s.data = s.data.merge_preserving_secrets(data);
        let envelope = s.save().map_err(map_err)?;
        Ok(envelope)
    })?;
    let revision = envelope.revision;
    state.write_envelope(&envelope)?;
    Ok(revision)
}

#[tauri::command]
fn vault_reveal(state: tauri::State<'_, AppState>, id: Uuid) -> CmdResult<RevealResult> {
    state.with_session(|s| {
        let item = s.data.get(id).ok_or_else(|| "item not found".to_string())?;
        Ok(RevealResult {
            password: item.password.clone(),
            card_number: item.card_number.clone(),
            card_cvc: item.card_cvc.clone(),
            totp_secret: item.totp.as_ref().map(|t| t.secret.clone()),
        })
    })
}

#[tauri::command]
fn totp_now(state: tauri::State<'_, AppState>, id: Uuid) -> CmdResult<TotpNow> {
    let now = now_unix();
    state.with_session(|s| {
        let item = s.data.get(id).ok_or_else(|| "item not found".to_string())?;
        let cfg = item
            .totp
            .as_ref()
            .ok_or_else(|| "item has no TOTP configuration".to_string())?;
        let code = totp_code(cfg, now).map_err(|e| e.to_string())?;
        let (remaining_secs, _) = remaining(cfg, now);
        Ok(TotpNow {
            code,
            remaining_secs,
            period: cfg.period,
            digits: cfg.digits,
        })
    })
}

#[tauri::command]
fn totp_parse_uri(uri: String) -> CmdResult<TotpConfig> {
    parse_otpauth_uri(&uri).map_err(|e| e.to_string())
}

#[derive(Serialize)]
pub struct ImportFileResult {
    pub added: usize,
    pub skipped: usize,
    pub warnings: Vec<String>,
    pub revision: u64,
}

/// Upper bound for import files (CSV / Proton ZIP) to avoid reading an
/// arbitrarily large file into memory.
const MAX_IMPORT_FILE_BYTES: u64 = 256 * 1024 * 1024;

/// Imports items from a file chosen by the user (CSV / Proton ZIP),
/// merging them into the unlocked vault and saving immediately.
/// File bytes never leave this process; parsing happens in Rust.
/// Rows whose content already exists in the vault are skipped.
#[tauri::command]
fn import_file(
    state: tauri::State<'_, AppState>,
    source: String,
    passphrase: Option<String>,
) -> CmdResult<ImportFileResult> {
    let meta = std::fs::metadata(&source).map_err(|e| format!("could not read file: {e}"))?;
    if meta.len() > MAX_IMPORT_FILE_BYTES {
        return Err("file is too large to import".to_string());
    }
    let bytes = std::fs::read(&source).map_err(|e| format!("could not read file: {e}"))?;
    // PGP passphrase is only used for decryption and wiped right after.
    let passphrase = passphrase.map(zeroize::Zeroizing::new);
    let report = if bytes.starts_with(b"PK\x03\x04") {
        import_proton_zip(&bytes, passphrase.as_deref().map(String::as_str)).map_err(map_err)?
    } else {
        let text = String::from_utf8(bytes).map_err(|_| "file is not a text CSV".to_string())?;
        if text.contains('\u{0}') {
            return Err("file is not a text CSV".to_string());
        }
        import_csv(&text).map_err(map_err)?
    };
    let (revision, added) = state.with_session(|s| {
        let existing: std::collections::HashSet<String> = s
            .data
            .items
            .iter()
            .map(clauth_core::vault::dedupe_key)
            .collect();
        let mut added = 0usize;
        for item in report.items.iter() {
            if existing.contains(&clauth_core::vault::dedupe_key(item)) {
                continue;
            }
            s.data.upsert(item.clone(), now_unix());
            added += 1;
        }
        if added == 0 {
            return Ok((s.revision, 0usize));
        }
        let envelope = s.save().map_err(map_err)?;
        Ok((envelope.revision, added))
    })?;
    Ok(ImportFileResult {
        added,
        skipped: report.skipped,
        warnings: report.warnings,
        revision,
    })
}

/// Imports 2FA accounts from pasted text: `otpauth://` URIs,
/// Google Authenticator migration URIs, or bare base32 secrets.
#[tauri::command]
fn import_totp_text_cmd(
    state: tauri::State<'_, AppState>,
    text: String,
) -> CmdResult<ImportFileResult> {
    let report = import_totp_text(&text).map_err(map_err)?;
    let (revision, added) = state.with_session(|s| {
        let existing: std::collections::HashSet<String> = s
            .data
            .items
            .iter()
            .map(clauth_core::vault::dedupe_key)
            .collect();
        let mut added = 0usize;
        for item in report.items.iter() {
            if existing.contains(&clauth_core::vault::dedupe_key(item)) {
                continue;
            }
            s.data.upsert(item.clone(), now_unix());
            added += 1;
        }
        if added == 0 {
            return Ok((s.revision, 0usize));
        }
        let envelope = s.save().map_err(map_err)?;
        Ok((envelope.revision, added))
    })?;
    Ok(ImportFileResult {
        added,
        skipped: report.skipped,
        warnings: report.warnings,
        revision,
    })
}

#[tauri::command]
fn password_generate(options: PasswordOptions) -> String {
    generate_password(&options)
}

#[tauri::command]
fn passphrase_generate(words: usize, separator: String) -> String {
    generate_passphrase(words, &separator)
}

#[tauri::command]
fn password_entropy(password: String) -> f64 {
    clauth_core::generator::estimate_entropy_bits(&password)
}

/// Exports the *encrypted* envelope (and nothing else) to a user-chosen
/// backup file. Safe to store in any cloud drive.
#[tauri::command]
fn vault_export_backup(state: tauri::State<'_, AppState>, destination: String) -> CmdResult<()> {
    let envelope = state.read_envelope()?;
    let json = serde_json::to_string_pretty(&envelope)
        .map_err(|e| format!("could not serialize backup: {e}"))?;
    std::fs::write(&destination, json).map_err(|e| format!("could not write backup file: {e}"))?;
    Ok(())
}

/// Imports an encrypted envelope file (e.g. from a cloud backup) as the
/// local vault. Replaces any existing local vault file — the frontend
/// confirms with the user first. The user still needs the master
/// password (or recovery code) of *that* vault to unlock it.
#[tauri::command]
fn vault_import_backup(state: tauri::State<'_, AppState>, source: String) -> CmdResult<u64> {
    let meta = std::fs::metadata(&source).map_err(|e| format!("could not read file: {e}"))?;
    if meta.len() > MAX_IMPORT_FILE_BYTES {
        return Err("file is too large".to_string());
    }
    let raw = std::fs::read_to_string(&source).map_err(|e| format!("could not read file: {e}"))?;
    let envelope: EncryptedVault =
        serde_json::from_str(&raw).map_err(|e| format!("not a Clauth backup file: {e}"))?;
    // Validate shape by attempting a decryption-free structural check:
    // format/version are verified again on unlock.
    if envelope.format != clauth_core::crypto::FORMAT_NAME {
        return Err("not a Clauth backup file".to_string());
    }
    let revision = envelope.revision;
    // Drop any current session before replacing the vault file.
    let _ = vault_lock(state.clone());
    state.write_envelope(&envelope)?;
    Ok(revision)
}

#[derive(Serialize)]
pub struct AppInfo {
    pub version: String,
    pub platform: String,
}

#[tauri::command]
fn app_info() -> AppInfo {
    AppInfo {
        version: env!("CARGO_PKG_VERSION").to_string(),
        platform: std::env::consts::OS.to_string(),
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState::new())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;
            let state = app.state::<AppState>();
            *state
                .vault_path
                .lock()
                .map_err(|_| "internal state lock poisoned")? = Some(data_dir.join(VAULT_FILENAME));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            vault_status,
            vault_create,
            vault_unlock,
            vault_unlock_recovery,
            vault_set_password,
            vault_lock,
            vault_get,
            vault_save,
            vault_reveal,
            totp_now,
            totp_parse_uri,
            password_generate,
            passphrase_generate,
            password_entropy,
            import_file,
            import_totp_text_cmd,
            vault_export_backup,
            vault_import_backup,
            app_info,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Clauth");
}
