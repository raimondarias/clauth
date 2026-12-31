//! Clipboard handling for secrets.
//!
//! Copying and clearing happen in Rust: WebView timers are throttled while
//! the window is hidden (exactly when a user is pasting elsewhere), and
//! the WebView then needs no clipboard permission at all. On desktop the
//! copy is also flagged so clipboard history tools skip it.

use std::sync::{Arc, Mutex};
use std::time::Duration;
use zeroize::Zeroizing;

#[derive(Default)]
struct Pending {
    /// What we put on the clipboard and have not cleared yet.
    value: Option<Zeroizing<String>>,
    /// Bumped on every copy so an older timer cannot clear a newer value.
    generation: u64,
}

#[derive(Clone, Default)]
pub struct SecretClipboard {
    pending: Arc<Mutex<Pending>>,
    #[cfg(desktop)]
    handle: Arc<Mutex<Option<arboard::Clipboard>>>,
}

#[cfg(desktop)]
impl SecretClipboard {
    /// The handle is kept alive: on Linux the clipboard contents vanish
    /// when the owning handle is dropped.
    fn with_handle<T>(
        &self,
        f: impl FnOnce(&mut arboard::Clipboard) -> Result<T, arboard::Error>,
    ) -> Result<T, String> {
        let mut guard = self
            .handle
            .lock()
            .map_err(|_| "clipboard state poisoned".to_string())?;
        if guard.is_none() {
            *guard = Some(arboard::Clipboard::new().map_err(|e| e.to_string())?);
        }
        let clipboard = guard.as_mut().ok_or("clipboard unavailable")?;
        f(clipboard).map_err(|e| e.to_string())
    }

    fn write<R: tauri::Runtime>(
        &self,
        _app: &tauri::AppHandle<R>,
        text: &str,
    ) -> Result<(), String> {
        #[cfg(target_os = "macos")]
        use arboard::SetExtApple as _;
        #[cfg(target_os = "linux")]
        use arboard::SetExtLinux as _;
        #[cfg(windows)]
        use arboard::SetExtWindows as _;

        self.with_handle(|c| c.set().exclude_from_history().text(text.to_string()))
    }

    fn read<R: tauri::Runtime>(&self, _app: &tauri::AppHandle<R>) -> Option<String> {
        self.with_handle(|c| c.get_text()).ok()
    }

    fn erase<R: tauri::Runtime>(&self, _app: &tauri::AppHandle<R>) {
        let _ = self.with_handle(|c| c.clear());
    }
}

#[cfg(mobile)]
impl SecretClipboard {
    fn write<R: tauri::Runtime>(
        &self,
        app: &tauri::AppHandle<R>,
        text: &str,
    ) -> Result<(), String> {
        use tauri_plugin_clipboard_manager::ClipboardExt;
        app.clipboard().write_text(text).map_err(|e| e.to_string())
    }

    fn read<R: tauri::Runtime>(&self, app: &tauri::AppHandle<R>) -> Option<String> {
        use tauri_plugin_clipboard_manager::ClipboardExt;
        app.clipboard().read_text().ok()
    }

    fn erase<R: tauri::Runtime>(&self, app: &tauri::AppHandle<R>) {
        let _ = self.write(app, "");
    }
}

impl SecretClipboard {
    /// Copies `text` and, if `clear_after_secs` is non-zero, clears it later.
    pub fn copy<R: tauri::Runtime>(
        &self,
        app: &tauri::AppHandle<R>,
        text: String,
        clear_after_secs: u64,
    ) -> Result<(), String> {
        let text = Zeroizing::new(text);
        self.write(app, &text)?;
        let generation = {
            let mut pending = self
                .pending
                .lock()
                .map_err(|_| "clipboard state poisoned".to_string())?;
            pending.generation += 1;
            pending.value = Some(text);
            pending.generation
        };
        if clear_after_secs > 0 {
            let this = self.clone();
            let app = app.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_secs(clear_after_secs));
                this.clear_if(&app, Some(generation));
            });
        }
        Ok(())
    }

    /// Clears the clipboard if it still holds our last copy.
    pub fn clear<R: tauri::Runtime>(&self, app: &tauri::AppHandle<R>) {
        self.clear_if(app, None);
    }

    fn clear_if<R: tauri::Runtime>(&self, app: &tauri::AppHandle<R>, generation: Option<u64>) {
        let Ok(mut pending) = self.pending.lock() else {
            return;
        };
        if generation.is_some_and(|g| g != pending.generation) {
            return;
        }
        let Some(ours) = pending.value.take() else {
            return;
        };
        // Leave alone anything the user copied in the meantime. If the
        // clipboard cannot be read, err on the side of clearing it.
        if self.read(app).is_none_or(|current| current == *ours) {
            self.erase(app);
        }
    }
}
