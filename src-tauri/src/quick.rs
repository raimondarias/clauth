//! Quick access: a tray / menu bar icon, a global shortcut that opens search,
//! and optionally staying in the tray when the window is closed.

use std::sync::atomic::{AtomicBool, Ordering};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_global_shortcut::{Code, Modifiers, Shortcut, ShortcutState};

/// Frontend event: open the quick search palette.
const QUICK_SEARCH: &str = "clauth://quick-search";
/// Frontend event: the backend locked the vault.
pub(crate) const LOCKED: &str = "clauth://locked";

#[derive(Default)]
pub struct CloseToTray(AtomicBool);

impl CloseToTray {
    pub fn set(&self, enabled: bool) {
        self.0.store(enabled, Ordering::Relaxed);
    }

    pub fn enabled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

pub fn show_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

fn quick_search(app: &AppHandle) {
    show_window(app);
    let _ = app.emit(QUICK_SEARCH, ());
}

/// Ctrl+Shift+Space, or Cmd+Shift+Space on macOS.
fn shortcut() -> Shortcut {
    let primary = if cfg!(target_os = "macos") {
        Modifiers::SUPER
    } else {
        Modifiers::CONTROL
    };
    Shortcut::new(Some(primary | Modifiers::SHIFT), Code::Space)
}

pub fn shortcut_plugin() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri_plugin_global_shortcut::Builder::new()
        .with_handler(|app, pressed, event| {
            if pressed == &shortcut() && event.state() == ShortcutState::Pressed {
                quick_search(app);
            }
        })
        .build()
}

pub fn setup(app: &AppHandle) -> tauri::Result<()> {
    use tauri_plugin_global_shortcut::GlobalShortcutExt;
    // Another application may own the combination; the app works without it.
    if let Err(e) = app.global_shortcut().register(shortcut()) {
        eprintln!("global shortcut unavailable: {e}");
    }

    let item = |id: &str, label: &str| MenuItem::with_id(app, id, label, true, None::<&str>);
    let menu = Menu::with_items(
        app,
        &[
            &item("open", "Open Clauth")?,
            &item("search", "Quick search")?,
            &item("lock", "Lock")?,
            &item("quit", "Quit")?,
        ],
    )?;
    let mut tray = TrayIconBuilder::with_id("main")
        .tooltip("Clauth")
        .menu(&menu)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => show_window(app),
            "search" => quick_search(app),
            "lock" => {
                let _ = crate::lock_now(app);
                let _ = app.emit(LOCKED, ());
            }
            "quit" => app.exit(0),
            _ => {}
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}
