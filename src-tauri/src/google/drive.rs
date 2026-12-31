//! The few Drive v3 calls backups need, limited to the app data folder.

use super::oauth::{agent, random_token, unreachable, EXPIRED};
use serde::{Deserialize, Serialize};
use ureq::http::Response;
use ureq::Body;

const FILES: &str = "https://www.googleapis.com/drive/v3/files";
const UPLOAD: &str = "https://www.googleapis.com/upload/drive/v3/files";
const MAX_DOWNLOAD: u64 = 64 * 1024 * 1024;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct DriveFile {
    pub id: String,
    pub name: String,
    #[serde(default, rename(deserialize = "modifiedTime"))]
    pub modified_time: String,
}

fn check(response: Result<Response<Body>, ureq::Error>) -> Result<Response<Body>, String> {
    let response = response.map_err(unreachable)?;
    match response.status().as_u16() {
        200..=299 => Ok(response),
        401 => Err(EXPIRED.to_string()),
        403 => Err("Google Drive refused access. Check that the Drive API is enabled and your Drive is not full.".to_string()),
        status => Err(format!("Google Drive error ({status})")),
    }
}

fn bearer(token: &str) -> String {
    format!("Bearer {token}")
}

/// Every backup of this app, newest first.
pub fn list(token: &str) -> Result<Vec<DriveFile>, String> {
    #[derive(Deserialize)]
    struct Listing {
        #[serde(default)]
        files: Vec<DriveFile>,
    }
    let mut response = check(
        agent()
            .get(FILES)
            .header("Authorization", &bearer(token))
            .query("spaces", "appDataFolder")
            .query("fields", "files(id,name,modifiedTime)")
            .query("orderBy", "modifiedTime desc")
            .query("pageSize", "1000")
            .call(),
    )?;
    let body = response.body_mut().read_to_string().map_err(unreachable)?;
    let listing: Listing =
        serde_json::from_str(&body).map_err(|_| "unexpected answer from Drive".to_string())?;
    Ok(listing.files)
}

pub fn create(token: &str, name: &str, content: &[u8]) -> Result<(), String> {
    let boundary = format!("clauth-{}", random_token::<24>()?);
    let metadata = serde_json::json!({ "name": name, "parents": ["appDataFolder"] });
    let mut body = format!(
        "--{boundary}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n{metadata}\r\n\
         --{boundary}\r\nContent-Type: application/json\r\n\r\n"
    )
    .into_bytes();
    body.extend_from_slice(content);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    check(
        agent()
            .post(UPLOAD)
            .query("uploadType", "multipart")
            .header("Authorization", &bearer(token))
            .header(
                "Content-Type",
                &format!("multipart/related; boundary={boundary}"),
            )
            .send(&body[..]),
    )?;
    Ok(())
}

/// File ids come from Drive; they are still checked before entering a URL.
fn file_url(base: &str, id: &str) -> Result<String, String> {
    let safe = !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    safe.then(|| format!("{base}/{id}"))
        .ok_or_else(|| "invalid backup identifier".to_string())
}

pub fn update(token: &str, id: &str, content: &[u8]) -> Result<(), String> {
    check(
        agent()
            .patch(&file_url(UPLOAD, id)?)
            .query("uploadType", "media")
            .header("Authorization", &bearer(token))
            .header("Content-Type", "application/json")
            .send(content),
    )?;
    Ok(())
}

pub fn download(token: &str, id: &str) -> Result<Vec<u8>, String> {
    let mut response = check(
        agent()
            .get(&file_url(FILES, id)?)
            .query("alt", "media")
            .header("Authorization", &bearer(token))
            .call(),
    )?;
    response
        .body_mut()
        .with_config()
        .limit(MAX_DOWNLOAD)
        .read_to_vec()
        .map_err(unreachable)
}

pub fn delete(token: &str, id: &str) -> Result<(), String> {
    check(
        agent()
            .delete(&file_url(FILES, id)?)
            .header("Authorization", &bearer(token))
            .call(),
    )?;
    Ok(())
}
