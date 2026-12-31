//! Clauth Tauri backend.
//!
//! Thin OS-facing layer over `clauth-core`: owns the encrypted vault file
//! in the platform app-data directory and the in-memory unlocked session.
//! No secret ever leaves this process except through the explicit,
//! on-demand `vault_reveal` / `totp_now` commands (the vault list sent to
//! the WebView is redacted).
//!
//! Commands run off the main thread (`command(async)`) so key derivation
//! never freezes the window. The session mutex is held for the whole of
//! every mutation, disk write included, so writes cannot interleave.

mod autobackup;
mod biometric;
mod clipboard;
#[cfg(desktop)]
mod extension;
#[cfg(desktop)]
mod google;
mod pin;
#[cfg(desktop)]
mod quick;
mod storage;
#[cfg(desktop)]
mod updates;

use clauth_core::crypto::EncryptedVault;
use clauth_core::import::{import_csv, import_proton_zip, import_totp_text, ImportReport};
use clauth_core::totp::{parse_otpauth_uri, remaining, totp_code, TotpConfig};
use clauth_core::vault::dedupe_key;
use clauth_core::{
    generate_passphrase, generate_password, now_unix, PasswordOptions, VaultData, VaultSession,
};
use clipboard::SecretClipboard;
use serde::Serialize;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};
use tauri::Manager;
use uuid::Uuid;
use zeroize::Zeroizing;

const VAULT_FILENAME: &str = "vault.clauth.json";
/// Application identifier used before 0.2.
const LEGACY_IDENTIFIER: &str = "com.clauth.app";
/// Mirrors `MIN_MASTER_PASSWORD_LENGTH` in the frontend.
const MIN_MASTER_PASSWORD_LENGTH: usize = 12;

struct AppState {
    session: Mutex<Option<VaultSession>>,
    vault_path: Mutex<Option<PathBuf>>,
    pin: pin::PinState,
    #[cfg(desktop)]
    cloud: std::sync::Arc<google::Cloud>,
}

impl AppState {
    fn new() -> Self {
        Self {
            session: Mutex::new(None),
            vault_path: Mutex::new(None),
            pin: Default::default(),
            #[cfg(desktop)]
            cloud: Default::default(),
        }
    }

    fn path(&self) -> Result<PathBuf, String> {
        self.vault_path
            .lock()
            .map_err(|_| "internal state lock poisoned".to_string())?
            .clone()
            .ok_or_else(|| "vault path not initialised".to_string())
    }

    fn lock_session(&self) -> Result<MutexGuard<'_, Option<VaultSession>>, String> {
        self.session
            .lock()
            .map_err(|_| "internal state lock poisoned".to_string())
    }

    fn with_session<T>(
        &self,
        f: impl FnOnce(&mut VaultSession) -> Result<T, String>,
    ) -> Result<T, String> {
        let mut guard = self.lock_session()?;
        let session = guard
            .as_mut()
            .ok_or_else(|| "vault is locked".to_string())?;
        f(session)
    }

    /// Changes the vault data and persists it. If persisting fails, memory
    /// is rolled back so it keeps matching what is on disk.
    fn mutate(&self, f: impl FnOnce(&mut VaultData)) -> Result<u64, String> {
        let path = self.path()?;
        self.with_session(|s| {
            let before = s.data.clone();
            f(&mut s.data);
            let saved = s
                .save()
                .map_err(map_err)
                .and_then(|envelope| storage::save_vault(&path, &envelope).map(|()| envelope));
            match saved {
                Ok(envelope) => {
                    autobackup::run(&path, &envelope, now_unix());
                    #[cfg(desktop)]
                    google::Cloud::schedule(&self.cloud, &path, s.data.cloud.clone());
                    Ok(envelope.revision)
                }
                Err(e) => {
                    s.data = before;
                    Err(e)
                }
            }
        })
    }

    /// Persists a password or recovery-code change. If the write fails the
    /// session is dropped, so the change cannot be applied silently by a
    /// later save.
    fn persist_rekey(
        &self,
        guard: &mut Option<VaultSession>,
        envelope: &EncryptedVault,
    ) -> Result<(), String> {
        let path = self.path()?;
        biometric::disable(&path)?;
        self.pin.disarm();
        storage::save_vault_after_rekey(&path, envelope).inspect_err(|_| *guard = None)?;
        autobackup::run(&path, envelope, now_unix());
        #[cfg(desktop)]
        if let Some(session) = guard.as_ref() {
            google::Cloud::schedule(&self.cloud, &path, session.data.cloud.clone());
        }
        Ok(())
    }
}

fn check_new_password(password: &str) -> Result<(), String> {
    if password.chars().count() < MIN_MASTER_PASSWORD_LENGTH {
        return Err(format!(
            "Use at least {MIN_MASTER_PASSWORD_LENGTH} characters for your master password."
        ));
    }
    Ok(())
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

#[tauri::command(async)]
fn vault_status(state: tauri::State<'_, AppState>) -> CmdResult<VaultStatus> {
    let exists = state.path().map(|p| p.exists()).unwrap_or(false);
    let guard = state.lock_session()?;
    Ok(VaultStatus {
        exists,
        unlocked: guard.is_some(),
        needs_new_password: guard.as_ref().is_some_and(VaultSession::needs_new_password),
        revision: guard.as_ref().map(|s| s.revision),
    })
}

#[tauri::command(async)]
fn vault_create(state: tauri::State<'_, AppState>, password: String) -> CmdResult<CreateResult> {
    let password = Zeroizing::new(password);
    check_new_password(&password)?;
    let path = state.path()?;
    let mut guard = state.lock_session()?;
    if path.exists() {
        return Err("a vault already exists on this device".to_string());
    }
    let (session, envelope, recovery_code) =
        VaultSession::create(&password, VaultData::default()).map_err(map_err)?;
    storage::save_vault(&path, &envelope)?;
    *guard = Some(session);
    Ok(CreateResult { recovery_code })
}

#[tauri::command(async)]
fn vault_unlock(state: tauri::State<'_, AppState>, password: String) -> CmdResult<()> {
    let password = Zeroizing::new(password);
    let path = state.path()?;
    let mut guard = state.lock_session()?;
    let envelope = storage::read_envelope(&path)?;
    *guard = Some(VaultSession::unlock_with_password(&envelope, &password).map_err(map_err)?);
    drop(guard);
    #[cfg(desktop)]
    google::link_after_restore(&state);
    Ok(())
}

#[tauri::command(async)]
fn vault_unlock_recovery(
    state: tauri::State<'_, AppState>,
    recovery_code: String,
) -> CmdResult<()> {
    let recovery_code = Zeroizing::new(recovery_code);
    let path = state.path()?;
    let mut guard = state.lock_session()?;
    let envelope = storage::read_envelope(&path)?;
    *guard = Some(VaultSession::unlock_with_recovery(&envelope, &recovery_code).map_err(map_err)?);
    drop(guard);
    #[cfg(desktop)]
    google::link_after_restore(&state);
    Ok(())
}

/// Whether closing the window hides it to the tray instead of quitting.
#[cfg(desktop)]
#[tauri::command]
fn set_close_to_tray(state: tauri::State<'_, quick::CloseToTray>, enabled: bool) {
    state.set(enabled);
}

#[cfg(mobile)]
#[tauri::command]
fn set_close_to_tray(_enabled: bool) {}

#[tauri::command(async)]
fn password_health(
    state: tauri::State<'_, AppState>,
) -> CmdResult<clauth_core::health::HealthReport> {
    state.with_session(|s| Ok(clauth_core::health::assess(&s.data)))
}

#[tauri::command(async)]
fn auto_backup_status(state: tauri::State<'_, AppState>) -> CmdResult<autobackup::Settings> {
    Ok(autobackup::load(&state.path()?))
}

/// Sets or clears the backup folder and, when set, writes a first copy.
#[tauri::command(async)]
fn auto_backup_set(
    state: tauri::State<'_, AppState>,
    folder: Option<PathBuf>,
) -> CmdResult<autobackup::Settings> {
    let path = state.path()?;
    // Unlocked only: otherwise anyone at the lock screen could redirect the
    // backups. The lock also keeps saves from interleaving.
    state.with_session(|_| {
        autobackup::set_folder(&path, folder)?;
        autobackup::run(&path, &storage::read_envelope(&path)?, now_unix());
        Ok(autobackup::load(&path))
    })
}

#[derive(Serialize)]
pub struct BiometricStatus {
    /// "Touch ID" or "Windows Hello".
    pub name: String,
    pub available: bool,
    pub enabled: bool,
}

#[tauri::command(async)]
fn biometric_status(state: tauri::State<'_, AppState>) -> CmdResult<BiometricStatus> {
    Ok(BiometricStatus {
        name: clauth_biometric::NAME.to_string(),
        available: clauth_biometric::is_available(),
        enabled: biometric::is_enabled(&state.path()?),
    })
}

/// Turning it on requires the master password: an unlocked, unattended
/// window must not be enough to enrol someone else's finger.
#[tauri::command(async)]
fn biometric_enable(state: tauri::State<'_, AppState>, password: String) -> CmdResult<()> {
    let password = Zeroizing::new(password);
    let path = state.path()?;
    state.with_session(|s| {
        s.verify_password(&password)
            .map_err(|_| "Master password is incorrect.".to_string())?;
        biometric::enable(&path, s)
    })
}

#[tauri::command(async)]
fn biometric_disable(state: tauri::State<'_, AppState>) -> CmdResult<()> {
    let _guard = state.lock_session()?;
    biometric::disable(&state.path()?)
}

#[tauri::command(async)]
fn vault_unlock_biometric(state: tauri::State<'_, AppState>) -> CmdResult<()> {
    let path = state.path()?;
    // The prompt can sit open for a while; do not hold the lock across it.
    let envelope = storage::read_envelope(&path)?;
    let session = biometric::unlock(&path, &envelope)?;
    let mut guard = state.lock_session()?;
    if guard.is_none() {
        *guard = Some(session);
    }
    Ok(())
}

/// Sets a new master password. The current one is required, except right
/// after a recovery-code unlock.
#[tauri::command(async)]
fn vault_set_password(
    state: tauri::State<'_, AppState>,
    current_password: Option<String>,
    new_password: String,
) -> CmdResult<()> {
    let current_password = current_password.map(Zeroizing::new);
    let new_password = Zeroizing::new(new_password);
    check_new_password(&new_password)?;
    let mut guard = state.lock_session()?;
    let session = guard.as_mut().ok_or("vault is locked")?;
    if !session.needs_new_password() {
        let current = current_password.ok_or("enter your current master password")?;
        session
            .verify_password(&current)
            .map_err(|_| "Current master password is incorrect.".to_string())?;
    }
    let envelope = session
        .set_master_password(&new_password)
        .map_err(map_err)?;
    state.persist_rekey(&mut guard, &envelope)
}

/// Issues a new recovery code (shown once) and invalidates the old one.
#[tauri::command(async)]
fn vault_new_recovery_code(
    state: tauri::State<'_, AppState>,
    password: String,
) -> CmdResult<CreateResult> {
    let password = Zeroizing::new(password);
    let mut guard = state.lock_session()?;
    let session = guard.as_mut().ok_or("vault is locked")?;
    session
        .verify_password(&password)
        .map_err(|_| "Master password is incorrect.".to_string())?;
    let (envelope, recovery_code) = session.rotate_recovery_code().map_err(map_err)?;
    state.persist_rekey(&mut guard, &envelope)?;
    Ok(CreateResult { recovery_code })
}

/// Writes the recovery code to a file the user picked in a save dialog.
#[tauri::command(async)]
fn recovery_code_save(destination: String, recovery_code: String) -> CmdResult<()> {
    let recovery_code = Zeroizing::new(recovery_code);
    // Only ever write something that really is a recovery code.
    clauth_core::crypto::parse_recovery_code(&recovery_code)
        .map_err(|_| "not a recovery code".to_string())?;
    let text = Zeroizing::new(format!(
        "CLAUTH RECOVERY CODE\n\n{}\n\nKeep this offline and secret. Anyone with this code and your vault \
         file can open your vault.\n",
        recovery_code.as_str()
    ));
    storage::write_atomic(destination.as_ref(), text.as_bytes())
        .map_err(|e| format!("could not save the recovery code: {e}"))
}

fn lock_now<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> CmdResult<()> {
    let state = app.state::<AppState>();
    let session = state.lock_session()?.take();
    if let Some(mut session) = session {
        state.pin.arm(&session);
        session.lock();
    }
    app.state::<SecretClipboard>().clear(app);
    Ok(())
}

#[tauri::command(async)]
fn vault_lock(app: tauri::AppHandle) -> CmdResult<()> {
    lock_now(&app)
}

#[tauri::command(async)]
fn clipboard_copy(
    app: tauri::AppHandle,
    clipboard: tauri::State<'_, SecretClipboard>,
    text: String,
    clear_after_secs: u64,
) -> CmdResult<()> {
    clipboard.copy(&app, text, clear_after_secs)
}

#[tauri::command]
fn vault_get(state: tauri::State<'_, AppState>) -> CmdResult<clauth_core::VaultDataView> {
    state.with_session(|s| Ok(s.data.redacted_view()))
}

/// Persists the full vault data sent by the frontend. Absent secret fields
/// (redacted saves) preserve the stored secrets; empty strings clear them.
#[tauri::command(async)]
fn vault_save(state: tauri::State<'_, AppState>, data: VaultData) -> CmdResult<u64> {
    state.mutate(|current| *current = current.merge_preserving_secrets(data))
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

/// Adds the parsed items that are not already in the vault and saves.
fn merge_import(state: &AppState, report: ImportReport) -> CmdResult<ImportFileResult> {
    let mut added = 0usize;
    let has_new = state.with_session(|s| {
        let existing: HashSet<String> = s.data.items.iter().map(dedupe_key).collect();
        Ok(report
            .items
            .iter()
            .any(|i| !existing.contains(&dedupe_key(i))))
    })?;
    let revision = if has_new {
        state.mutate(|data| {
            let existing: HashSet<String> = data.items.iter().map(dedupe_key).collect();
            for item in &report.items {
                if !existing.contains(&dedupe_key(item)) {
                    data.upsert(item.clone(), now_unix());
                    added += 1;
                }
            }
        })?
    } else {
        state.with_session(|s| Ok(s.revision))?
    };
    Ok(ImportFileResult {
        added,
        skipped: report.skipped,
        warnings: report.warnings,
        revision,
    })
}

/// Imports items from a file chosen by the user (CSV / Proton ZIP),
/// merging them into the unlocked vault and saving immediately.
/// File bytes never leave this process; parsing happens in Rust.
/// Rows whose content already exists in the vault are skipped.
#[tauri::command(async)]
fn import_file(
    state: tauri::State<'_, AppState>,
    source: String,
    passphrase: Option<String>,
) -> CmdResult<ImportFileResult> {
    // PGP passphrase is only used for decryption and wiped right after.
    let passphrase = passphrase.map(Zeroizing::new);
    check_file_size(&source)?;
    let bytes =
        Zeroizing::new(std::fs::read(&source).map_err(|e| format!("could not read file: {e}"))?);
    let report = if bytes.starts_with(b"PK\x03\x04") {
        import_proton_zip(&bytes, passphrase.as_deref().map(String::as_str)).map_err(map_err)?
    } else {
        let text = std::str::from_utf8(&bytes).map_err(|_| "file is not a text CSV".to_string())?;
        if text.contains('\u{0}') {
            return Err("file is not a text CSV".to_string());
        }
        import_csv(text).map_err(map_err)?
    };
    merge_import(&state, report)
}

fn check_file_size(path: &str) -> CmdResult<()> {
    let meta = std::fs::metadata(path).map_err(|e| format!("could not read file: {e}"))?;
    if !meta.is_file() || meta.len() > MAX_IMPORT_FILE_BYTES {
        return Err("file is too large to import".to_string());
    }
    Ok(())
}

/// Imports 2FA accounts from pasted text: `otpauth://` URIs,
/// Google Authenticator migration URIs, or bare base32 secrets.
#[tauri::command(async)]
fn import_totp_text_cmd(
    state: tauri::State<'_, AppState>,
    text: String,
) -> CmdResult<ImportFileResult> {
    let report = import_totp_text(&text).map_err(map_err)?;
    merge_import(&state, report)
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
#[tauri::command(async)]
fn vault_export_backup(state: tauri::State<'_, AppState>, destination: String) -> CmdResult<()> {
    let _guard = state.lock_session()?;
    storage::export_backup(&state.path()?, destination.as_ref())
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "lowercase")]
enum ExportFormat {
    Csv,
    Pgp,
}

/// Writes every item, secrets included, in a form other apps can read. The
/// master password is asked again so an unattended, unlocked app is not enough.
#[tauri::command(async)]
fn vault_export_plain(
    state: tauri::State<'_, AppState>,
    destination: String,
    format: ExportFormat,
    password: String,
    passphrase: Option<String>,
) -> CmdResult<()> {
    let password = Zeroizing::new(password);
    let passphrase = passphrase.map(Zeroizing::new);
    let content = state.with_session(|s| {
        s.verify_password(&password)
            .map_err(|_| "Wrong master password.".to_string())?;
        match format {
            ExportFormat::Csv => Ok(clauth_core::export::to_csv(&s.data)),
            ExportFormat::Pgp => {
                let passphrase = passphrase
                    .as_ref()
                    .filter(|p| p.chars().count() >= MIN_MASTER_PASSWORD_LENGTH)
                    .ok_or_else(|| {
                        format!("Use at least {MIN_MASTER_PASSWORD_LENGTH} characters for the passphrase.")
                    })?;
                clauth_core::export::to_pgp(&s.data, passphrase)
                    .map(Zeroizing::new)
                    .map_err(map_err)
            }
        }
    })?;
    storage::write_atomic(destination.as_ref(), content.as_bytes())
        .map_err(|e| format!("could not write the export: {e}"))
}

/// Replaces the local vault with an encrypted backup file. The vault being
/// replaced is preserved under `backups/`. The user still needs the master
/// password (or recovery code) of the imported vault to unlock it.
#[tauri::command(async)]
fn vault_import_backup(app: tauri::AppHandle, source: String) -> CmdResult<u64> {
    check_file_size(&source)?;
    lock_now(&app)?;
    let state = app.state::<AppState>();
    let _guard = state.lock_session()?;
    biometric::disable(&state.path()?)?;
    state.pin.disarm();
    let envelope = storage::import_backup(&state.path()?, source.as_ref(), now_unix())?;
    Ok(envelope.revision)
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

#[cfg(desktop)]
fn show_main_window(app: &tauri::AppHandle) {
    quick::show_window(app);
}

/// If a browser started this process for the extension, serves it and returns
/// `true`; the app itself must then not start.
#[cfg(desktop)]
pub fn run_as_native_host() -> bool {
    let arguments: Vec<String> = std::env::args().collect();
    let launched_by_browser = extension::is_native_host_launch(&arguments);
    if launched_by_browser {
        extension::run_native_host();
    }
    launched_by_browser
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();
    // Two instances would overwrite each other's saves. Must be the first
    // plugin registered.
    #[cfg(desktop)]
    let builder = builder
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            quick::show_window(app);
        }))
        .plugin(quick::shortcut_plugin())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(extension::Extension::default())
        .manage(quick::CloseToTray::default())
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if window.state::<quick::CloseToTray>().enabled() {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        });
    let app = builder
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(AppState::new())
        .manage(SecretClipboard::default())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;
            let vault_path = data_dir.join(VAULT_FILENAME);
            #[cfg(desktop)]
            if let Some(base) = data_dir.parent() {
                let legacy = base.join(LEGACY_IDENTIFIER).join(VAULT_FILENAME);
                storage::migrate_legacy_vault(&legacy, &vault_path)?;
            }
            #[cfg(desktop)]
            quick::setup(app.handle())?;
            *app.state::<AppState>()
                .vault_path
                .lock()
                .map_err(|_| "internal state lock poisoned")? = Some(vault_path);
            // Autofill is optional; the app must start without it.
            #[cfg(desktop)]
            if let Err(e) = extension::serve(app.handle()) {
                eprintln!("{e}");
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            vault_status,
            vault_create,
            vault_unlock,
            vault_unlock_recovery,
            vault_unlock_biometric,
            pin::pin_status,
            pin::pin_set,
            pin::vault_unlock_pin,
            biometric_status,
            password_health,
            set_close_to_tray,
            #[cfg(desktop)]
            extension::extension_status,
            #[cfg(desktop)]
            extension::extension_connect,
            #[cfg(desktop)]
            extension::extension_disconnect,
            #[cfg(desktop)]
            extension::extension_pair_decide,
            #[cfg(desktop)]
            extension::extension_set_full_access,
            auto_backup_status,
            auto_backup_set,
            #[cfg(desktop)]
            google::google_status,
            #[cfg(desktop)]
            google::google_connect,
            #[cfg(desktop)]
            google::google_cancel,
            #[cfg(desktop)]
            google::google_disconnect,
            #[cfg(desktop)]
            google::google_backup_now,
            #[cfg(desktop)]
            google::google_restore_list,
            #[cfg(desktop)]
            google::google_restore,
            biometric_enable,
            biometric_disable,
            vault_set_password,
            vault_new_recovery_code,
            recovery_code_save,
            vault_lock,
            vault_get,
            vault_save,
            vault_reveal,
            totp_now,
            totp_parse_uri,
            clipboard_copy,
            password_generate,
            passphrase_generate,
            password_entropy,
            import_file,
            import_totp_text_cmd,
            vault_export_backup,
            vault_export_plain,
            #[cfg(desktop)]
            updates::update_check,
            #[cfg(desktop)]
            updates::update_install,
            vault_import_backup,
            app_info,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Clauth");
    app.run(|app, event| match event {
        tauri::RunEvent::Exit => {
            let _ = lock_now(app);
        }
        // Clicking the Dock icon brings a hidden window back.
        #[cfg(target_os = "macos")]
        tauri::RunEvent::Reopen { .. } => quick::show_window(app),
        _ => {}
    });
}
