//! Desktop updates from the project's GitHub releases. The updater only
//! installs packages signed with the key whose public half is in
//! `tauri.conf.json`. Nothing is installed unless the user asks.

use serde::Serialize;
use tauri_plugin_updater::UpdaterExt;

#[derive(Serialize)]
pub struct AvailableUpdate {
    version: String,
    notes: Option<String>,
}

const UNREACHABLE: &str = "Could not check for updates. Try again later.";

#[tauri::command]
pub async fn update_check(app: tauri::AppHandle) -> Result<Option<AvailableUpdate>, String> {
    let update = app
        .updater()
        .map_err(|_| UNREACHABLE.to_string())?
        .check()
        .await
        .map_err(|_| UNREACHABLE.to_string())?;
    Ok(update.map(|u| AvailableUpdate {
        version: u.version,
        notes: u.body,
    }))
}

/// Downloads, verifies and installs the newest version, then restarts.
#[tauri::command]
pub async fn update_install(app: tauri::AppHandle) -> Result<(), String> {
    let update = app
        .updater()
        .map_err(|_| UNREACHABLE.to_string())?
        .check()
        .await
        .map_err(|_| UNREACHABLE.to_string())?
        .ok_or_else(|| "Clauth is already up to date.".to_string())?;
    update
        .download_and_install(|_, _| {}, || {})
        .await
        .map_err(|e| format!("Could not install the update: {e}"))?;
    // Wipes the session and the clipboard before the process is replaced.
    let _ = crate::lock_now(&app);
    app.restart()
}
