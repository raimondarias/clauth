//! Encrypted backups to the user's Google Drive.
//!
//! Signing in with Google does not replace the master password: what is
//! uploaded is the same encrypted envelope as on disk, one file per day and
//! installation, the newest [`KEPT`] of which are kept. All requests are made
//! here; tokens never reach the WebView.

mod drive;
mod oauth;

use crate::{autobackup, biometric, now_unix, storage, AppState};
use clauth_core::crypto::{check_envelope, EncryptedVault};
use clauth_core::vault::CloudLink;
use drive::DriveFile;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use tauri_plugin_opener::OpenerExt;
use zeroize::Zeroizing;

const KEPT: usize = 14;

/// A sign-in made before there was a vault to keep it in.
struct Restoring {
    email: String,
    access_token: Zeroizing<String>,
    refresh_token: Zeroizing<String>,
    /// Set once a backup has been written to disk.
    restored: bool,
}

#[derive(Default)]
pub struct Cloud {
    /// Held for the length of an upload, so uploads never overlap.
    uploading: Mutex<()>,
    /// An upload is already waiting and will pick up the latest file.
    queued: AtomicBool,
    cancelled: AtomicBool,
    signing_in: AtomicBool,
    restoring: Mutex<Option<Restoring>>,
}

/// Nothing secret: only what the settings page shows.
#[derive(Default, Serialize, Deserialize)]
struct Record {
    last_success: Option<u64>,
    last_error: Option<String>,
}

fn record_file(vault: &Path) -> PathBuf {
    vault.with_file_name("cloud-backup.json")
}

fn load_record(vault: &Path) -> Record {
    fs::read(record_file(vault))
        .ok()
        .and_then(|raw| serde_json::from_slice(&raw).ok())
        .unwrap_or_default()
}

fn store_record(vault: &Path, record: &Record) {
    if let Ok(json) = serde_json::to_vec(record) {
        let _ = storage::write_atomic(&record_file(vault), &json);
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    // Nothing guarded here can be left half-updated.
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn prefix(backup_id: &str) -> String {
    format!("clauth-{backup_id}-")
}

/// This installation's files beyond the newest `kept`.
fn expired<'a>(files: &'a [DriveFile], prefix: &str, kept: usize) -> Vec<&'a DriveFile> {
    let mut ours: Vec<&DriveFile> = files
        .iter()
        .filter(|f| f.name.starts_with(prefix))
        .collect();
    ours.sort_by(|a, b| b.name.cmp(&a.name));
    ours.into_iter().skip(kept).collect()
}

fn upload(vault: &Path, link: &CloudLink) -> Result<(), String> {
    let envelope = storage::read_envelope(vault)?;
    let content = serde_json::to_vec(&envelope).map_err(|e| e.to_string())?;
    let token = oauth::access_token(&link.refresh_token)?;
    let prefix = prefix(&link.backup_id);
    let name = format!("{prefix}{}.clauth.json", autobackup::date(now_unix()));
    let files = drive::list(&token)?;
    match files.iter().find(|f| f.name == name) {
        Some(today) => drive::update(&token, &today.id, &content)?,
        None => {
            drive::create(&token, &name, &content)?;
            // The listing predates today's file, which takes one slot.
            for old in expired(&files, &prefix, KEPT - 1) {
                let _ = drive::delete(&token, &old.id);
            }
        }
    }
    Ok(())
}

impl Cloud {
    fn upload_now(&self, vault: &Path, link: &CloudLink) -> Result<(), String> {
        let _uploading = lock(&self.uploading);
        self.queued.store(false, Ordering::SeqCst);
        let result = upload(vault, link);
        let mut record = load_record(vault);
        match &result {
            Ok(()) => {
                record.last_success = Some(now_unix());
                record.last_error = None;
            }
            Err(e) => record.last_error = Some(e.clone()),
        }
        store_record(vault, &record);
        result
    }

    /// Uploads in the background after a save. A failure never fails the
    /// save; it is recorded so the interface can say so.
    pub fn schedule(cloud: &Arc<Self>, vault: &Path, link: Option<CloudLink>) {
        let Some(link) = link else { return };
        if cloud.queued.swap(true, Ordering::SeqCst) {
            return;
        }
        let cloud = Arc::clone(cloud);
        let vault = vault.to_path_buf();
        std::thread::spawn(move || {
            let _ = cloud.upload_now(&vault, &link);
        });
    }

    fn sign_in(&self, app: &tauri::AppHandle) -> Result<oauth::SignIn, String> {
        if self.signing_in.swap(true, Ordering::SeqCst) {
            return Err("a sign-in is already open in your browser".to_string());
        }
        self.cancelled.store(false, Ordering::SeqCst);
        let result = oauth::sign_in(&self.cancelled, |url| {
            app.opener()
                .open_url(url, None::<&str>)
                .map_err(|e| format!("could not open the browser: {e}"))
        });
        self.signing_in.store(false, Ordering::SeqCst);
        result
    }
}

fn new_backup_id() -> Result<String, String> {
    oauth::random_token::<9>()
}

fn current_link(state: &AppState) -> Result<Option<CloudLink>, String> {
    state.with_session(|s| Ok(s.data.cloud.clone()))
}

/// Stores the sign-in used for a restore once the restored vault is unlocked.
pub fn link_after_restore(state: &AppState) {
    let Some(pending) = lock(&state.cloud.restoring).take_if(|r| r.restored) else {
        return;
    };
    // A new series: the device the backup came from keeps its own.
    let Ok(backup_id) = new_backup_id() else {
        return;
    };
    let link = CloudLink {
        email: pending.email,
        refresh_token: pending.refresh_token.to_string(),
        backup_id,
    };
    // Unlocking succeeded either way; the user can connect from Settings.
    let _ = state.mutate(|data| data.cloud = Some(link));
}

#[derive(Serialize)]
pub struct GoogleStatus {
    configured: bool,
    email: Option<String>,
    last_success: Option<u64>,
    last_error: Option<String>,
    syncing: bool,
}

fn status(state: &AppState) -> Result<GoogleStatus, String> {
    let link = current_link(state).ok().flatten();
    let record = load_record(&state.path()?);
    let idle = state.cloud.uploading.try_lock().is_ok();
    Ok(GoogleStatus {
        configured: oauth::CLIENT_ID.is_some(),
        email: link.map(|l| l.email),
        last_success: record.last_success,
        last_error: record.last_error,
        syncing: !idle || state.cloud.queued.load(Ordering::SeqCst),
    })
}

#[tauri::command(async)]
pub fn google_status(state: tauri::State<'_, AppState>) -> Result<GoogleStatus, String> {
    status(&state)
}

#[tauri::command(async)]
pub fn google_connect(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<GoogleStatus, String> {
    let previous = current_link(&state)?;
    // The session is not locked while the user is in the browser.
    let signed_in = state.cloud.sign_in(&app)?;
    let link = CloudLink {
        email: signed_in.email,
        refresh_token: signed_in.refresh_token.to_string(),
        backup_id: match previous {
            Some(previous) => previous.backup_id,
            None => new_backup_id()?,
        },
    };
    store_record(&state.path()?, &Record::default());
    state.mutate(|data| data.cloud = Some(link))?;
    status(&state)
}

#[tauri::command]
pub fn google_cancel(state: tauri::State<'_, AppState>) {
    state.cloud.cancelled.store(true, Ordering::SeqCst);
}

#[tauri::command(async)]
pub fn google_disconnect(state: tauri::State<'_, AppState>) -> Result<GoogleStatus, String> {
    let link = current_link(&state)?;
    state.mutate(|data| data.cloud = None)?;
    store_record(&state.path()?, &Record::default());
    if let Some(link) = link {
        oauth::revoke(&link.refresh_token);
    }
    status(&state)
}

#[tauri::command(async)]
pub fn google_backup_now(state: tauri::State<'_, AppState>) -> Result<GoogleStatus, String> {
    let link = current_link(&state)?.ok_or_else(|| "Google is not connected".to_string())?;
    state.cloud.upload_now(&state.path()?, &link)?;
    status(&state)
}

#[derive(Serialize)]
pub struct RestoreList {
    email: String,
    backups: Vec<DriveFile>,
}

/// Lists what can be restored. A device without a vault signs in first; one
/// with a vault uses its own link, so it must be unlocked.
#[tauri::command(async)]
pub fn google_restore_list(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<RestoreList, String> {
    let signed_in = if state.path()?.exists() {
        let link = current_link(&state)?.ok_or_else(|| "Google is not connected".to_string())?;
        oauth::SignIn {
            access_token: oauth::access_token(&link.refresh_token)?,
            refresh_token: Zeroizing::new(link.refresh_token),
            email: link.email,
        }
    } else {
        state.cloud.sign_in(&app)?
    };
    let mut backups = drive::list(&signed_in.access_token)?;
    backups.retain(|f| f.name.starts_with("clauth-"));
    let email = signed_in.email.clone();
    *lock(&state.cloud.restoring) = Some(Restoring {
        email: signed_in.email,
        access_token: signed_in.access_token,
        refresh_token: signed_in.refresh_token,
        restored: false,
    });
    Ok(RestoreList { email, backups })
}

/// Writes the chosen backup as this device's vault. It still opens only with
/// its own master password or recovery code. A vault being replaced must be
/// unlocked, and is preserved under `backups/`.
#[tauri::command(async)]
pub fn google_restore(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    id: String,
) -> Result<(), String> {
    let token = lock(&state.cloud.restoring)
        .as_ref()
        .map(|r| r.access_token.clone())
        .ok_or_else(|| "sign in with Google first".to_string())?;
    let raw = drive::download(&token, &id)?;
    let envelope: EncryptedVault =
        serde_json::from_slice(&raw).map_err(|_| "that file is not a Clauth backup".to_string())?;
    check_envelope(&envelope).map_err(|_| "not a supported Clauth backup".to_string())?;

    let path = state.path()?;
    let replacing = path.exists();
    if replacing {
        // Fails while locked.
        current_link(&state)?.ok_or_else(|| "Google is not connected".to_string())?;
        crate::lock_now(&app)?;
    }
    let _guard = state.lock_session()?;
    if path.exists() != replacing {
        return Err("a vault already exists on this device".to_string());
    }
    biometric::disable(&path)?;
    state.pin.disarm();
    storage::replace_vault(&path, &envelope, now_unix())?;
    if let Some(restoring) = lock(&state.cloud.restoring).as_mut() {
        restoring.restored = true;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expires_only_this_installations_oldest_files() {
        let file = |name: String| DriveFile {
            id: name.clone(),
            name,
            modified_time: String::new(),
        };
        let mut files: Vec<DriveFile> = (1..=KEPT + 2)
            .map(|day| file(format!("{}2026-01-{day:02}.clauth.json", prefix("a"))))
            .collect();
        files.push(file(format!("{}2020-01-01.clauth.json", prefix("b"))));
        let old: Vec<&str> = expired(&files, &prefix("a"), KEPT)
            .iter()
            .map(|f| f.name.as_str())
            .collect();
        assert_eq!(
            old,
            [
                "clauth-a-2026-01-02.clauth.json",
                "clauth-a-2026-01-01.clauth.json"
            ]
        );
    }
}
