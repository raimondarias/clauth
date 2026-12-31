//! Browsers allowed to talk to the app. Only a hash of each pairing token is
//! stored.

use crate::storage;
use clauth_core::now_unix;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Client {
    pub name: String,
    pub token_hash: String,
    pub added: u64,
}

fn file(data_dir: &Path) -> PathBuf {
    data_dir.join("browser-clients.json")
}

pub fn load(data_dir: &Path) -> Vec<Client> {
    fs::read(file(data_dir))
        .ok()
        .and_then(|raw| serde_json::from_slice(&raw).ok())
        .unwrap_or_default()
}

fn store(data_dir: &Path, clients: &[Client]) -> Result<(), String> {
    let json = serde_json::to_vec(clients).map_err(|e| e.to_string())?;
    storage::write_atomic(&file(data_dir), &json)
        .map_err(|e| format!("could not save paired browsers: {e}"))
}

/// Tokens are 256 random bits, written as hex.
pub fn is_well_formed(token: &str) -> bool {
    token.len() == 64 && token.bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn hash(token: &str) -> String {
    Sha256::digest(token.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Six digits shown by both sides so the user can tell which request is which.
pub fn pairing_code(token: &str) -> String {
    let digest = Sha256::digest(format!("code:{token}").as_bytes());
    let number = u32::from_be_bytes([digest[0], digest[1], digest[2], digest[3]]);
    format!("{:06}", number % 1_000_000)
}

pub fn is_paired(data_dir: &Path, token: &str) -> bool {
    let hash = hash(token);
    is_well_formed(token) && load(data_dir).iter().any(|c| c.token_hash == hash)
}

pub fn add(data_dir: &Path, name: &str, token_hash: String) -> Result<(), String> {
    let mut clients = load(data_dir);
    clients.retain(|c| c.token_hash != token_hash);
    clients.push(Client {
        name: name.to_string(),
        token_hash,
        added: now_unix(),
    });
    store(data_dir, &clients)
}

pub fn remove(data_dir: &Path, token: &str) -> Result<(), String> {
    let hash = hash(token);
    let mut clients = load(data_dir);
    clients.retain(|c| c.token_hash != hash);
    store(data_dir, &clients)
}

#[derive(Serialize, Deserialize)]
struct Options {
    full_access: bool,
}

fn options_file(data_dir: &Path) -> PathBuf {
    data_dir.join("browser-options.json")
}

/// On unless the user turned it off. An unreadable file counts as off.
pub fn full_access(data_dir: &Path) -> bool {
    match fs::read(options_file(data_dir)) {
        Ok(raw) => serde_json::from_slice::<Options>(&raw).is_ok_and(|o| o.full_access),
        Err(e) => e.kind() == std::io::ErrorKind::NotFound,
    }
}

pub fn set_full_access(data_dir: &Path, enabled: bool) -> Result<(), String> {
    let json = serde_json::to_vec(&Options {
        full_access: enabled,
    })
    .map_err(|e| e.to_string())?;
    storage::write_atomic(&options_file(data_dir), &json)
        .map_err(|e| format!("could not save the browser setting: {e}"))
}

pub fn remove_all(data_dir: &Path) -> Result<(), String> {
    store(data_dir, &[])
}
