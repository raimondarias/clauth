//! Tells installed browsers where the native messaging host is. The host is
//! this same executable; browsers only start it for our extension's id.

use crate::storage;
use serde_json::json;
use std::path::{Path, PathBuf};

pub const HOST_NAME: &str = "io.github.raimondarias.clauth";
/// Fixed by the `key` in the extension manifest.
pub const CHROMIUM_EXTENSION_ID: &str = "jepaihodihbmomdagnhdommndlonphkf";
pub const FIREFOX_EXTENSION_ID: &str = "clauth@raimondarias.github.io";

fn manifest(executable: &Path, firefox: bool) -> Result<Vec<u8>, String> {
    let mut manifest = json!({
        "name": HOST_NAME,
        "description": "Clauth password manager",
        "path": executable,
        "type": "stdio",
    });
    if firefox {
        manifest["allowed_extensions"] = json!([FIREFOX_EXTENSION_ID]);
    } else {
        manifest["allowed_origins"] =
            json!([format!("chrome-extension://{CHROMIUM_EXTENSION_ID}/")]);
    }
    serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())
}

/// An AppImage runs from a temporary mount; the file to launch is the image.
fn executable() -> Result<PathBuf, String> {
    if let Some(image) = std::env::var_os("APPIMAGE") {
        return Ok(image.into());
    }
    std::env::current_exe().map_err(|e| e.to_string())
}

/// `(name, profile root, manifest directory, is firefox)`, relative to home.
#[cfg(target_os = "macos")]
const BROWSERS: &[(&str, &str, &str, bool)] = &[
    (
        "Chrome",
        "Library/Application Support/Google/Chrome",
        "NativeMessagingHosts",
        false,
    ),
    (
        "Brave",
        "Library/Application Support/BraveSoftware/Brave-Browser",
        "NativeMessagingHosts",
        false,
    ),
    (
        "Edge",
        "Library/Application Support/Microsoft Edge",
        "NativeMessagingHosts",
        false,
    ),
    (
        "Chromium",
        "Library/Application Support/Chromium",
        "NativeMessagingHosts",
        false,
    ),
    (
        "Vivaldi",
        "Library/Application Support/Vivaldi",
        "NativeMessagingHosts",
        false,
    ),
    (
        "Firefox",
        "Library/Application Support/Mozilla",
        "NativeMessagingHosts",
        true,
    ),
];

#[cfg(all(unix, not(target_os = "macos")))]
const BROWSERS: &[(&str, &str, &str, bool)] = &[
    (
        "Chrome",
        ".config/google-chrome",
        "NativeMessagingHosts",
        false,
    ),
    (
        "Brave",
        ".config/BraveSoftware/Brave-Browser",
        "NativeMessagingHosts",
        false,
    ),
    (
        "Edge",
        ".config/microsoft-edge",
        "NativeMessagingHosts",
        false,
    ),
    (
        "Chromium",
        ".config/chromium",
        "NativeMessagingHosts",
        false,
    ),
    ("Vivaldi", ".config/vivaldi", "NativeMessagingHosts", false),
    ("Firefox", ".mozilla", "native-messaging-hosts", true),
];

/// Registers the host with each browser found. Returns their names.
#[cfg(unix)]
pub fn install(_data_dir: &Path) -> Result<Vec<String>, String> {
    let home = PathBuf::from(std::env::var_os("HOME").ok_or("no home directory")?);
    let executable = executable()?;
    let mut done = Vec::new();
    for (name, root, directory, firefox) in BROWSERS {
        let root = home.join(root);
        if !root.is_dir() {
            continue;
        }
        let file = root.join(directory).join(format!("{HOST_NAME}.json"));
        storage::write_atomic(&file, &manifest(&executable, *firefox)?)
            .map_err(|e| format!("could not set up {name}: {e}"))?;
        done.push((*name).to_string());
    }
    Ok(done)
}

#[cfg(unix)]
pub fn uninstall(_data_dir: &Path) {
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
        return;
    };
    for (_, root, directory, _) in BROWSERS {
        let file = home
            .join(root)
            .join(directory)
            .join(format!("{HOST_NAME}.json"));
        let _ = std::fs::remove_file(file);
    }
}

/// On Windows the manifest location is published in the user's registry.
#[cfg(windows)]
const REGISTRY: &[(&str, &str, bool)] = &[
    ("Chrome", r"HKCU\Software\Google\Chrome", false),
    ("Brave", r"HKCU\Software\BraveSoftware\Brave-Browser", false),
    ("Edge", r"HKCU\Software\Microsoft\Edge", false),
    ("Chromium", r"HKCU\Software\Chromium", false),
    ("Firefox", r"HKCU\Software\Mozilla", true),
];

#[cfg(windows)]
fn reg(arguments: &[&str]) -> bool {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    std::process::Command::new("reg")
        .args(arguments)
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .is_ok_and(|s| s.success())
}

#[cfg(windows)]
pub fn install(data_dir: &Path) -> Result<Vec<String>, String> {
    let executable = executable()?;
    let mut done = Vec::new();
    for (name, key, firefox) in REGISTRY {
        let kind = if *firefox { "firefox" } else { "chromium" };
        let file = data_dir.join(format!("native-host-{kind}.json"));
        storage::write_atomic(&file, &manifest(&executable, *firefox)?)
            .map_err(|e| format!("could not set up {name}: {e}"))?;
        let key = format!(r"{key}\NativeMessagingHosts\{HOST_NAME}");
        let file = file.to_string_lossy();
        if reg(&["add", &key, "/ve", "/t", "REG_SZ", "/d", &file, "/f"]) {
            done.push((*name).to_string());
        }
    }
    Ok(done)
}

#[cfg(windows)]
pub fn uninstall(_data_dir: &Path) {
    for (_, key, _) in REGISTRY {
        let key = format!(r"{key}\NativeMessagingHosts\{HOST_NAME}");
        reg(&["delete", &key, "/f"]);
    }
}
