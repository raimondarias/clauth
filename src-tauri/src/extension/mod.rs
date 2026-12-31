//! Browser extension support.
//!
//! The browser starts this executable as a native messaging host. That process
//! holds no secrets: it relays frames between the browser and the running app
//! over a local socket (no network port). The app answers only paired
//! browsers, only while unlocked, and releases a password only for a page that
//! matches the saved website (see [`matching`]).

mod actions;
mod clients;
mod install;
mod matching;
mod wire;

use crate::clipboard::SecretClipboard;
use crate::AppState;
use clauth_core::generator::{generate_password, PasswordOptions};
use clauth_core::totp::totp_code;
use clauth_core::{now_unix, ItemKind, VaultSession};
use interprocess::local_socket::{prelude::*, ListenerOptions, Name, Stream};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager};

const APP_IDENTIFIER: &str = "io.github.raimondarias.clauth";
/// Frontend event carrying a [`PairRequest`].
const PAIR_REQUEST: &str = "clauth://pair-request";
const PAIRING_TIMEOUT_SECS: u64 = 120;
/// Frontend event: a browser added an item.
const VAULT_CHANGED: &str = "clauth://vault-changed";
/// Lets the extension tell an older app apart.
const PROTOCOL: u32 = 2;

#[derive(Debug, Clone, Serialize)]
pub struct PairRequest {
    pub browser: String,
    pub code: String,
}

struct Pending {
    request: PairRequest,
    token_hash: String,
    expires: u64,
}

#[derive(Default)]
pub struct Extension {
    pending: Mutex<Option<Pending>>,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum Request {
    Status {
        token: String,
    },
    Pair {
        token: String,
        browser: String,
    },
    Find {
        token: String,
        url: String,
    },
    Fill {
        token: String,
        url: String,
        id: uuid::Uuid,
    },
    Search {
        token: String,
        query: String,
    },
    Copy {
        token: String,
        id: uuid::Uuid,
        field: actions::Field,
        url: Option<String>,
        clear_after: u64,
    },
    Generate {
        token: String,
        options: PasswordOptions,
    },
    Save {
        token: String,
        url: String,
        title: String,
        username: String,
        password: String,
    },
    Lock {
        token: String,
    },
    Open {
        token: String,
    },
    Unpair {
        token: String,
    },
}

impl Request {
    fn token(&self) -> &str {
        match self {
            Request::Status { token }
            | Request::Pair { token, .. }
            | Request::Find { token, .. }
            | Request::Fill { token, .. }
            | Request::Search { token, .. }
            | Request::Copy { token, .. }
            | Request::Generate { token, .. }
            | Request::Save { token, .. }
            | Request::Lock { token }
            | Request::Open { token }
            | Request::Unpair { token } => token,
        }
    }
}

fn error(code: &str) -> Value {
    json!({ "ok": false, "error": code })
}

fn data_dir_of(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_data_dir().ok()
}

fn find(session: &VaultSession, url: &str) -> Value {
    let items: Vec<Value> = session
        .data
        .items
        .iter()
        .filter(|i| i.kind == ItemKind::Login && !i.is_trashed())
        .filter(|i| {
            i.url
                .as_deref()
                .is_some_and(|saved| matching::matches(saved, url))
        })
        .map(|i| {
            json!({
                "id": i.id,
                "title": i.title,
                "username": i.username,
                "hasTotp": i.has_totp_secret(),
            })
        })
        .collect();
    json!({ "ok": true, "items": items })
}

fn fill(session: &VaultSession, url: &str, id: uuid::Uuid) -> Value {
    // The page is checked again here: an id alone must not release anything.
    let item = session.data.get(id).filter(|i| {
        i.kind == ItemKind::Login
            && !i.is_trashed()
            && i.url
                .as_deref()
                .is_some_and(|saved| matching::matches(saved, url))
    });
    match item {
        Some(item) => json!({
            "ok": true,
            "username": item.username,
            "password": item.password,
            "totp": item.totp.as_ref().and_then(|c| totp_code(c, now_unix()).ok()),
        }),
        None => error("no_match"),
    }
}

fn handle(app: &AppHandle, body: &[u8]) -> Value {
    let Ok(request) = serde_json::from_slice::<Request>(body) else {
        return error("bad_request");
    };
    let Some(dir) = data_dir_of(app) else {
        return error("unavailable");
    };
    let state = app.state::<AppState>();
    let paired = clients::is_paired(&dir, request.token());
    if !paired && !matches!(request, Request::Status { .. } | Request::Pair { .. }) {
        return error("not_paired");
    }
    // These take the session lock themselves, or do not need it.
    match &request {
        Request::Open { .. } => {
            crate::show_main_window(app);
            return json!({ "ok": true });
        }
        Request::Lock { .. } => {
            return match crate::lock_now(app) {
                Ok(()) => {
                    let _ = app.emit(crate::quick::LOCKED, ());
                    json!({ "ok": true })
                }
                Err(_) => error("unavailable"),
            };
        }
        Request::Unpair { token } => {
            return match clients::remove(&dir, token) {
                Ok(()) => json!({ "ok": true }),
                Err(_) => error("unavailable"),
            };
        }
        Request::Generate { options, .. } => {
            return json!({ "ok": true, "password": generate_password(options) });
        }
        _ => {}
    }
    let Ok(guard) = state.lock_session() else {
        return error("unavailable");
    };
    let session = guard.as_ref().filter(|s| !s.needs_new_password());

    match request {
        Request::Status { .. } => json!({
            "ok": true,
            "version": PROTOCOL,
            "unlocked": session.is_some(),
            "paired": paired,
            "fullAccess": paired && clients::full_access(&dir),
        }),
        Request::Pair { token, browser } => {
            if !clients::is_well_formed(&token) {
                return error("bad_request");
            }
            if session.is_none() {
                return error("locked");
            }
            let extension = app.state::<Extension>();
            let Ok(mut pending) = extension.pending.lock() else {
                return error("unavailable");
            };
            let now = now_unix();
            // One request at a time, so a second one cannot replace the
            // dialog the user is reading.
            if pending
                .as_ref()
                .is_some_and(|p| p.expires > now && p.token_hash != clients::hash(&token))
            {
                return error("busy");
            }
            let request = PairRequest {
                browser: browser
                    .chars()
                    .filter(|c| !c.is_control())
                    .take(40)
                    .collect(),
                code: clients::pairing_code(&token),
            };
            *pending = Some(Pending {
                request: request.clone(),
                token_hash: clients::hash(&token),
                expires: now + PAIRING_TIMEOUT_SECS,
            });
            crate::show_main_window(app);
            let _ = app.emit(PAIR_REQUEST, request.clone());
            json!({ "ok": true, "code": request.code })
        }
        Request::Find { url, .. } => match session {
            None => error("locked"),
            Some(session) => find(session, &url),
        },
        Request::Fill { url, id, .. } => match session {
            None => error("locked"),
            Some(session) => fill(session, &url, id),
        },
        Request::Search { query, .. } => match session {
            None => error("locked"),
            Some(_) if !clients::full_access(&dir) => error("full_access_off"),
            Some(session) => actions::search(session, &query),
        },
        Request::Copy {
            id,
            field,
            url,
            clear_after,
            ..
        } => {
            let Some(session) = session else {
                return error("locked");
            };
            let full = clients::full_access(&dir);
            let value = actions::secret_to_copy(session, id, field, url.as_deref(), full);
            drop(guard);
            let clipboard = app.state::<SecretClipboard>();
            match value.map(|v| clipboard.copy(app, v, clear_after.clamp(10, 300))) {
                Some(Ok(())) => json!({ "ok": true }),
                Some(Err(_)) => error("unavailable"),
                None => error("no_match"),
            }
        }
        Request::Save {
            url,
            title,
            username,
            password,
            ..
        } => {
            if session.is_none() {
                return error("locked");
            }
            drop(guard);
            let Some(item) = actions::new_login(&url, &title, &username, &password) else {
                return error("bad_request");
            };
            match state.mutate(|data| data.upsert(item, now_unix())) {
                Ok(_) => {
                    let _ = app.emit(VAULT_CHANGED, ());
                    json!({ "ok": true })
                }
                Err(_) => error("unavailable"),
            }
        }
        // Answered above.
        Request::Lock { .. }
        | Request::Open { .. }
        | Request::Unpair { .. }
        | Request::Generate { .. } => error("bad_request"),
    }
}

#[cfg(unix)]
fn socket_name(data_dir: &Path) -> std::io::Result<Name<'static>> {
    use interprocess::local_socket::GenericFilePath;
    // Short on purpose: unix socket paths are limited to about 100 bytes.
    data_dir.join("b.sock").to_fs_name::<GenericFilePath>()
}

#[cfg(windows)]
fn socket_name(_data_dir: &Path) -> std::io::Result<Name<'static>> {
    use interprocess::local_socket::GenericNamespaced;
    let user = std::env::var("USERNAME").unwrap_or_default();
    format!("{APP_IDENTIFIER}.{user}").to_ns_name::<GenericNamespaced>()
}

fn serve_connection(app: &AppHandle, mut stream: Stream) {
    while let Ok(Some(body)) = wire::read_frame(&mut stream) {
        let reply = handle(app, &body).to_string();
        if wire::write_frame(&mut stream, reply.as_bytes()).is_err() {
            break;
        }
    }
}

/// Starts answering the native messaging host. Single-instance guarantees
/// that a leftover socket file is stale.
pub fn serve(app: &AppHandle) -> Result<(), String> {
    let dir = data_dir_of(app).ok_or("no data directory")?;
    #[cfg(unix)]
    let _ = std::fs::remove_file(dir.join("b.sock"));
    let listener = ListenerOptions::new()
        .name(socket_name(&dir).map_err(|e| e.to_string())?)
        .create_sync()
        .map_err(|e| format!("browser connection unavailable: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(dir.join("b.sock"), std::fs::Permissions::from_mode(0o600))
            .map_err(|e| e.to_string())?;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming().filter_map(Result::ok) {
            let app = app.clone();
            std::thread::spawn(move || serve_connection(&app, stream));
        }
    });
    Ok(())
}

/// The data directory, computed without starting the app.
fn standalone_data_dir() -> Option<PathBuf> {
    let var = |name: &str| std::env::var_os(name).map(PathBuf::from);
    let base = if cfg!(target_os = "macos") {
        var("HOME")?.join("Library/Application Support")
    } else if cfg!(windows) {
        var("APPDATA")?
    } else {
        var("XDG_DATA_HOME").or_else(|| Some(var("HOME")?.join(".local/share")))?
    };
    Some(base.join(APP_IDENTIFIER))
}

/// Whether the browser started us as its native messaging host.
pub fn is_native_host_launch(arguments: &[String]) -> bool {
    let chromium = format!("chrome-extension://{}/", install::CHROMIUM_EXTENSION_ID);
    arguments
        .iter()
        .skip(1)
        .any(|a| *a == chromium || a == install::FIREFOX_EXTENSION_ID)
}

/// Relays between the browser (stdio) and the running app, until the browser
/// closes the pipe.
pub fn run_native_host() {
    let mut input = std::io::stdin().lock();
    let mut output = std::io::stdout().lock();
    let mut app: Option<Stream> = None;
    while let Ok(Some(body)) = wire::read_frame(&mut input) {
        if app.is_none() {
            app = standalone_data_dir()
                .and_then(|dir| socket_name(&dir).ok())
                .and_then(|name| Stream::connect(name).ok());
        }
        let reply = app.as_mut().and_then(|stream| {
            wire::write_frame(stream, &body).ok()?;
            wire::read_frame(stream).ok()?
        });
        let reply = reply.unwrap_or_else(|| {
            app = None;
            error("app_not_running").to_string().into_bytes()
        });
        if wire::write_frame(&mut output, &reply).is_err() {
            break;
        }
    }
}

#[derive(Serialize)]
pub struct ExtensionStatus {
    pub browsers: Vec<String>,
    pub pending: Option<PairRequest>,
    #[serde(rename = "fullAccess")]
    pub full_access: bool,
}

#[tauri::command(async)]
pub fn extension_status(app: AppHandle) -> Result<ExtensionStatus, String> {
    let dir = data_dir_of(&app).ok_or("no data directory")?;
    let pending = app
        .state::<Extension>()
        .pending
        .lock()
        .map_err(|_| "internal state lock poisoned")?
        .as_ref()
        .filter(|p| p.expires > now_unix())
        .map(|p| p.request.clone());
    Ok(ExtensionStatus {
        browsers: clients::load(&dir).into_iter().map(|c| c.name).collect(),
        pending,
        full_access: clients::full_access(&dir),
    })
}

/// Whether paired browsers may search and copy from the whole vault.
#[tauri::command(async)]
pub fn extension_set_full_access(app: AppHandle, enabled: bool) -> Result<(), String> {
    let dir = data_dir_of(&app).ok_or("no data directory")?;
    app.state::<AppState>()
        .with_session(|_| clients::set_full_access(&dir, enabled))
}

/// Sets up the installed browsers so the extension can reach the app.
#[tauri::command(async)]
pub fn extension_connect(app: AppHandle) -> Result<Vec<String>, String> {
    let dir = data_dir_of(&app).ok_or("no data directory")?;
    app.state::<AppState>()
        .with_session(|_| install::install(&dir))
}

/// Forgets every paired browser and removes the host registration.
#[tauri::command(async)]
pub fn extension_disconnect(app: AppHandle) -> Result<(), String> {
    let dir = data_dir_of(&app).ok_or("no data directory")?;
    install::uninstall(&dir);
    clients::remove_all(&dir)
}

/// The user's answer to a pairing request. `code` ties the answer to the
/// request that was on screen.
#[tauri::command(async)]
pub fn extension_pair_decide(app: AppHandle, code: String, allow: bool) -> Result<(), String> {
    let dir = data_dir_of(&app).ok_or("no data directory")?;
    app.state::<AppState>().with_session(|_| {
        let state = app.state::<Extension>();
        let mut pending = state
            .pending
            .lock()
            .map_err(|_| "internal state lock poisoned")?;
        let matches = pending
            .as_ref()
            .is_some_and(|p| p.request.code == code && p.expires > now_unix());
        if !matches {
            return Err("this pairing request has expired".to_string());
        }
        let Some(request) = pending.take() else {
            return Ok(());
        };
        if allow {
            clients::add(&dir, &request.request.browser, request.token_hash)?;
        }
        Ok(())
    })
}
