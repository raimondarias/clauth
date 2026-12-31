//! OAuth 2.0 for installed apps: the user signs in with their own browser and
//! Google redirects to a one-off listener on 127.0.0.1, protected by PKCE.
//! <https://developers.google.com/identity/protocols/oauth2/native-app>

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use url::Url;
use zeroize::Zeroizing;

pub const CLIENT_ID: Option<&str> = option_env!("CLAUTH_GOOGLE_CLIENT_ID");
/// For installed apps Google does not treat this as confidential: it ships in
/// the binary, and PKCE is what protects the exchange.
const CLIENT_SECRET: Option<&str> = option_env!("CLAUTH_GOOGLE_CLIENT_SECRET");

const AUTH_URL: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
const REVOKE_URL: &str = "https://oauth2.googleapis.com/revoke";
const USERINFO_URL: &str = "https://openidconnect.googleapis.com/v1/userinfo";
/// Only the folder private to this app; the rest of the Drive is not visible.
const DRIVE_SCOPE: &str = "https://www.googleapis.com/auth/drive.appdata";
const SIGN_IN_TIMEOUT: Duration = Duration::from_secs(180);

pub const EXPIRED: &str = "Google sign-in expired. Disconnect and connect again.";

pub struct SignIn {
    pub email: String,
    pub access_token: Zeroizing<String>,
    pub refresh_token: Zeroizing<String>,
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
    refresh_token: Option<String>,
    #[serde(default)]
    scope: String,
}

pub fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .https_only(true)
        .timeout_global(Some(Duration::from_secs(60)))
        .http_status_as_error(false)
        .build()
        .into()
}

pub fn unreachable(_: ureq::Error) -> String {
    "Could not reach Google. Check your connection.".to_string()
}

fn client() -> Result<(&'static str, &'static str), String> {
    match (CLIENT_ID, CLIENT_SECRET) {
        (Some(id), Some(secret)) => Ok((id, secret)),
        _ => Err("this build has no Google credentials".to_string()),
    }
}

pub fn random_token<const N: usize>() -> Result<String, String> {
    let mut bytes = [0u8; N];
    getrandom::fill(&mut bytes).map_err(|_| "no secure random source".to_string())?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

fn challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

/// What a request to the loopback listener means for the pending sign-in.
#[derive(Debug, PartialEq, Eq)]
enum Redirect {
    Code(String),
    Refused,
    /// A favicon, a stray client, or a response to another attempt.
    Unrelated,
}

fn parse_redirect(request_line: &str, state: &str) -> Redirect {
    let mut parts = request_line.split_whitespace();
    let (Some("GET"), Some(target)) = (parts.next(), parts.next()) else {
        return Redirect::Unrelated;
    };
    let Ok(url) = Url::parse("http://127.0.0.1").and_then(|base| base.join(target)) else {
        return Redirect::Unrelated;
    };
    let get = |name: &str| {
        url.query_pairs()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.into_owned())
    };
    if get("state").as_deref() != Some(state) {
        return Redirect::Unrelated;
    }
    match get("code") {
        Some(code) => Redirect::Code(code),
        None => Redirect::Refused,
    }
}

fn answer(stream: &mut TcpStream, status: &str, message: &str) {
    let body = format!(
        "<!doctype html><meta charset=\"utf-8\"><title>Clauth</title>\
         <body style=\"font:16px system-ui;text-align:center;margin-top:20vh\">{message}</body>"
    );
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
}

fn wait_for_code(
    listener: &TcpListener,
    state: &str,
    cancelled: &AtomicBool,
) -> Result<String, String> {
    listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    let deadline = Instant::now() + SIGN_IN_TIMEOUT;
    while Instant::now() < deadline {
        if cancelled.load(Ordering::SeqCst) {
            return Err("sign-in was cancelled".to_string());
        }
        let Ok((mut stream, _)) = listener.accept() else {
            std::thread::sleep(Duration::from_millis(100));
            continue;
        };
        // A silent client must not stall the sign-in.
        if stream.set_nonblocking(false).is_err()
            || stream
                .set_read_timeout(Some(Duration::from_secs(2)))
                .is_err()
        {
            continue;
        }
        let mut line = String::new();
        if BufReader::new((&stream).take(8 * 1024))
            .read_line(&mut line)
            .is_err()
        {
            continue;
        }
        match parse_redirect(&line, state) {
            Redirect::Code(code) => {
                answer(
                    &mut stream,
                    "200 OK",
                    "You can close this tab and go back to Clauth.",
                );
                return Ok(code);
            }
            Redirect::Refused => {
                answer(&mut stream, "200 OK", "Sign-in was not completed.");
                return Err("sign-in was not completed".to_string());
            }
            Redirect::Unrelated => answer(&mut stream, "404 Not Found", "Not found"),
        }
    }
    Err("sign-in timed out".to_string())
}

fn request_token(form: &[(&str, &str)]) -> Result<TokenResponse, String> {
    let mut response = agent()
        .post(TOKEN_URL)
        .send_form(form.iter().copied())
        .map_err(unreachable)?;
    let status = response.status();
    let body = Zeroizing::new(response.body_mut().read_to_string().map_err(unreachable)?);
    if !status.is_success() {
        return Err(if body.contains("invalid_grant") {
            EXPIRED.to_string()
        } else {
            format!("Google refused the sign-in ({status})")
        });
    }
    serde_json::from_str(&body).map_err(|_| "unexpected answer from Google".to_string())
}

/// Runs the whole sign-in. `open` shows the given address in the browser.
pub fn sign_in(
    cancelled: &AtomicBool,
    open: impl FnOnce(&str) -> Result<(), String>,
) -> Result<SignIn, String> {
    let (client_id, client_secret) = client()?;
    let listener = TcpListener::bind(("127.0.0.1", 0)).map_err(|e| e.to_string())?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let redirect_uri = format!("http://127.0.0.1:{port}");
    let state = random_token::<32>()?;
    let verifier = Zeroizing::new(random_token::<32>()?);
    let scope = format!("openid https://www.googleapis.com/auth/userinfo.email {DRIVE_SCOPE}");
    let url = Url::parse_with_params(
        AUTH_URL,
        [
            ("client_id", client_id),
            ("redirect_uri", &redirect_uri),
            ("response_type", "code"),
            ("scope", &scope),
            ("state", &state),
            ("code_challenge", &challenge(&verifier)),
            ("code_challenge_method", "S256"),
            ("access_type", "offline"),
            // Without it Google omits the refresh token on a repeat sign-in.
            ("prompt", "consent"),
        ],
    )
    .map_err(|e| e.to_string())?;
    open(url.as_str())?;
    let code = Zeroizing::new(wait_for_code(&listener, &state, cancelled)?);

    let token = request_token(&[
        ("client_id", client_id),
        ("client_secret", client_secret),
        ("code", &code),
        ("code_verifier", &verifier),
        ("grant_type", "authorization_code"),
        ("redirect_uri", &redirect_uri),
    ])?;
    let access_token = Zeroizing::new(token.access_token);
    // The consent screen lets the user untick individual permissions.
    if !token.scope.split(' ').any(|s| s == DRIVE_SCOPE) {
        return Err(
            "Clauth needs the Drive permission to save backups. Try again and allow it."
                .to_string(),
        );
    }
    let refresh_token = Zeroizing::new(
        token
            .refresh_token
            .ok_or_else(|| "Google did not allow offline access".to_string())?,
    );

    #[derive(Deserialize)]
    struct UserInfo {
        email: String,
    }
    let mut response = agent()
        .get(USERINFO_URL)
        .header("Authorization", &format!("Bearer {}", *access_token))
        .call()
        .map_err(unreachable)?;
    let body = response.body_mut().read_to_string().map_err(unreachable)?;
    let info: UserInfo =
        serde_json::from_str(&body).map_err(|_| "could not read the account".to_string())?;

    Ok(SignIn {
        email: info.email,
        access_token,
        refresh_token,
    })
}

pub fn access_token(refresh_token: &str) -> Result<Zeroizing<String>, String> {
    let (client_id, client_secret) = client()?;
    let token = request_token(&[
        ("client_id", client_id),
        ("client_secret", client_secret),
        ("refresh_token", refresh_token),
        ("grant_type", "refresh_token"),
    ])?;
    Ok(Zeroizing::new(token.access_token))
}

/// Best effort: unlinking must work offline too.
pub fn revoke(refresh_token: &str) {
    let _ = agent()
        .post(REVOKE_URL)
        .send_form([("token", refresh_token)]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pkce_challenge_matches_rfc7636() {
        assert_eq!(
            challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }

    #[test]
    fn redirect_requires_the_state_of_this_attempt() {
        let parse = |line| parse_redirect(line, "s1");
        assert_eq!(
            parse("GET /?state=s1&code=4%2Fab HTTP/1.1"),
            Redirect::Code("4/ab".into())
        );
        assert_eq!(
            parse("GET /?state=s1&error=access_denied HTTP/1.1"),
            Redirect::Refused
        );
        assert_eq!(parse("GET /?state=s2&code=x HTTP/1.1"), Redirect::Unrelated);
        assert_eq!(parse("GET /?code=x HTTP/1.1"), Redirect::Unrelated);
        assert_eq!(parse("GET /favicon.ico HTTP/1.1"), Redirect::Unrelated);
        assert_eq!(
            parse("POST /?state=s1&code=x HTTP/1.1"),
            Redirect::Unrelated
        );
    }

    #[test]
    fn loopback_hands_over_the_code_once_the_state_matches() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let address = listener.local_addr().unwrap();
        let browser = std::thread::spawn(move || {
            for target in ["/?state=other&code=bad", "/?state=s1&code=good"] {
                let mut stream = TcpStream::connect(address).unwrap();
                write!(stream, "GET {target} HTTP/1.1\r\n\r\n").unwrap();
                let _ = stream.read_to_end(&mut Vec::new());
            }
        });
        let code = wait_for_code(&listener, "s1", &AtomicBool::new(false)).unwrap();
        assert_eq!(code, "good");
        browser.join().unwrap();
    }
}
