//! TOTP / HOTP (RFC 4226 / RFC 6238) — the 2FA authenticator half of Clauth.
//!
//! Supports SHA1 (default for virtually all issuers), SHA256 and SHA512,
//! 6/7/8 digit codes, and `otpauth://` URIs (the format behind every
//! "scan this QR code" enrolment, and behind Google Authenticator export
//! QR codes after migration-import decoding on the client).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TotpError(pub String);

impl std::fmt::Display for TotpError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}
impl std::error::Error for TotpError {}

pub type TotpResult<T> = Result<T, TotpError>;

fn err(msg: &str) -> TotpError {
    TotpError(msg.to_string())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "UPPERCASE")]
pub enum TotpAlgorithm {
    #[default]
    Sha1,
    Sha256,
    Sha512,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TotpConfig {
    /// Base32 secret as entered by the user / parsed from an otpauth URI.
    /// Stored *only* inside the encrypted vault.
    pub secret: String,
    #[serde(default)]
    pub issuer: String,
    #[serde(default)]
    pub account: String,
    #[serde(default = "default_digits")]
    pub digits: u32,
    #[serde(default = "default_period")]
    pub period: u64,
    #[serde(default)]
    pub algorithm: TotpAlgorithm,
}

fn default_digits() -> u32 {
    6
}
fn default_period() -> u64 {
    30
}

impl TotpConfig {
    pub fn new(secret: impl Into<String>) -> Self {
        Self {
            secret: secret.into(),
            issuer: String::new(),
            account: String::new(),
            digits: default_digits(),
            period: default_period(),
            algorithm: TotpAlgorithm::Sha1,
        }
    }

    pub fn normalized_secret(&self) -> TotpResult<String> {
        normalize_base32_secret(&self.secret)
    }
}

/// Strips whitespace/hyphens and validates a base32 (RFC 4648) secret.
pub fn normalize_base32_secret(input: &str) -> TotpResult<String> {
    let cleaned: String = input
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .collect::<String>()
        .to_uppercase();
    if cleaned.is_empty() {
        return Err(err("TOTP secret is empty"));
    }
    // Validate alphabet by decoding once.
    base32_decode(&cleaned)?;
    Ok(cleaned)
}

const BASE32_ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

pub fn base32_decode(input: &str) -> TotpResult<Vec<u8>> {
    let cleaned: String = input
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .collect::<String>()
        .to_uppercase();
    let bytes = cleaned.trim_end_matches('=').as_bytes();
    let mut out = Vec::with_capacity(bytes.len() * 5 / 8);
    let mut buffer: u32 = 0;
    let mut bits_left: u32 = 0;
    for &c in bytes {
        let value = BASE32_ALPHABET
            .iter()
            .position(|&a| a == c)
            .ok_or_else(|| err("invalid base32 character in TOTP secret"))?
            as u32;
        buffer = (buffer << 5) | value;
        bits_left += 5;
        if bits_left >= 8 {
            bits_left -= 8;
            out.push((buffer >> bits_left) as u8);
        }
    }
    Ok(out)
}

pub fn base32_encode(data: &[u8]) -> String {
    let mut out = String::new();
    let mut buffer: u32 = 0;
    let mut bits_left: u32 = 0;
    for &b in data {
        buffer = (buffer << 8) | b as u32;
        bits_left += 8;
        while bits_left >= 5 {
            bits_left -= 5;
            let idx = ((buffer >> bits_left) & 0x1f) as usize;
            out.push(BASE32_ALPHABET[idx] as char);
        }
    }
    if bits_left > 0 {
        let idx = ((buffer << (5 - bits_left)) & 0x1f) as usize;
        out.push(BASE32_ALPHABET[idx] as char);
    }
    out
}

/// RFC 4226 HOTP: HMAC-based one-time password for an explicit counter.
pub fn hotp(
    secret_bytes: &[u8],
    counter: u64,
    digits: u32,
    algorithm: TotpAlgorithm,
) -> TotpResult<String> {
    if !(6..=10).contains(&digits) {
        return Err(err("digits must be between 6 and 10"));
    }
    let msg = counter.to_be_bytes();
    let hash: Vec<u8> = match algorithm {
        TotpAlgorithm::Sha1 => {
            use hmac::{Hmac, Mac};
            use sha1::Sha1;
            let mut mac = Hmac::<Sha1>::new_from_slice(secret_bytes)
                .map_err(|_| err("invalid key length"))?;
            mac.update(&msg);
            mac.finalize().into_bytes().to_vec()
        }
        TotpAlgorithm::Sha256 => {
            use hmac::{Hmac, Mac};
            use sha2::Sha256;
            let mut mac = Hmac::<Sha256>::new_from_slice(secret_bytes)
                .map_err(|_| err("invalid key length"))?;
            mac.update(&msg);
            mac.finalize().into_bytes().to_vec()
        }
        TotpAlgorithm::Sha512 => {
            use hmac::{Hmac, Mac};
            use sha2::Sha512;
            let mut mac = Hmac::<Sha512>::new_from_slice(secret_bytes)
                .map_err(|_| err("invalid key length"))?;
            mac.update(&msg);
            mac.finalize().into_bytes().to_vec()
        }
    };

    // Dynamic truncation (RFC 4226 §5.3).
    let offset = (hash[hash.len() - 1] & 0x0f) as usize;
    let binary = (((hash[offset] & 0x7f) as u32) << 24)
        | ((hash[offset + 1] as u32) << 16)
        | ((hash[offset + 2] as u32) << 8)
        | (hash[offset + 3] as u32);
    let modulo = 10u32.pow(digits);
    Ok(format!(
        "{:0width$}",
        binary % modulo,
        width = digits as usize
    ))
}

/// Current TOTP code for `config` at `unix_seconds`.
pub fn totp_code(config: &TotpConfig, unix_seconds: u64) -> TotpResult<String> {
    if config.period == 0 {
        return Err(err("period must not be zero"));
    }
    let secret = base32_decode(&config.normalized_secret()?)?;
    let counter = unix_seconds / config.period;
    hotp(&secret, counter, config.digits, config.algorithm)
}

/// Seconds until the current code rolls over, and progress 0.0–1.0 elapsed.
pub fn remaining(config: &TotpConfig, unix_seconds: u64) -> (u64, f64) {
    if config.period == 0 {
        return (0, 1.0);
    }
    let elapsed = unix_seconds % config.period;
    (
        config.period - elapsed,
        elapsed as f64 / config.period as f64,
    )
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(v) = u8::from_str_radix(hex, 16) {
                    out.push(v);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(if bytes[i] == b'+' { b' ' } else { bytes[i] });
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Parses `otpauth://totp/Issuer:account?secret=...&issuer=...&digits=6&period=30&algorithm=SHA1`.
pub fn parse_otpauth_uri(uri: &str) -> TotpResult<TotpConfig> {
    let uri = uri.trim();
    let rest = uri
        .strip_prefix("otpauth://")
        .ok_or_else(|| err("not an otpauth:// URI"))?;
    let (kind, rest) = rest
        .split_once('/')
        .ok_or_else(|| err("malformed otpauth URI"))?;
    if kind != "totp" && kind != "hotp" {
        return Err(err("only totp/hotp otpauth URIs are supported"));
    }
    let (label, query) = match rest.split_once('?') {
        Some((l, q)) => (l, q),
        None => (rest, ""),
    };
    let label = percent_decode(label);
    let (issuer_from_label, account_from_label) = match label.split_once(':') {
        Some((i, a)) => (i.trim().to_string(), a.trim().to_string()),
        None => (String::new(), label.trim().to_string()),
    };

    let mut secret = String::new();
    let mut issuer = issuer_from_label;
    let mut account = account_from_label;
    let mut digits = default_digits();
    let mut period = default_period();
    let mut algorithm = TotpAlgorithm::Sha1;

    for pair in query.split('&').filter(|p| !p.is_empty()) {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        let v = percent_decode(v);
        match k.to_lowercase().as_str() {
            "secret" => secret = v,
            "issuer" => issuer = v,
            "account" => account = v,
            "digits" => {
                digits = v
                    .parse()
                    .map_err(|_| err("invalid digits in otpauth URI"))?
            }
            "period" => {
                period = v
                    .parse()
                    .map_err(|_| err("invalid period in otpauth URI"))?
            }
            "algorithm" => {
                algorithm = match v.to_uppercase().as_str() {
                    "SHA1" => TotpAlgorithm::Sha1,
                    "SHA256" => TotpAlgorithm::Sha256,
                    "SHA512" => TotpAlgorithm::Sha512,
                    _ => return Err(err("unsupported algorithm in otpauth URI")),
                }
            }
            _ => {}
        }
    }

    if secret.trim().is_empty() {
        return Err(err("otpauth URI has no secret"));
    }
    let secret = normalize_base32_secret(&secret)?;
    Ok(TotpConfig {
        secret,
        issuer,
        account,
        digits,
        period,
        algorithm,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // RFC 4226 test vectors: secret "12345678901234567890" (ASCII),
    // expected HOTP values for counters 0..9.
    #[test]
    fn hotp_rfc4226_vectors() {
        let secret = b"12345678901234567890";
        let expected = [
            "755224", "287082", "359152", "969429", "338314", "254676", "287922", "162583",
            "399871", "520489",
        ];
        for (counter, want) in expected.iter().enumerate() {
            let got = hotp(secret, counter as u64, 6, TotpAlgorithm::Sha1).unwrap();
            assert_eq!(got, *want, "counter {counter}");
        }
    }

    #[test]
    fn totp_rfc6238_sha1_at_59() {
        // RFC 6238 SHA1 test vector: time 59 -> counter 1 -> 94287082 (8 digits)
        let mut cfg = TotpConfig::new(base32_encode(b"12345678901234567890"));
        cfg.digits = 8;
        assert_eq!(totp_code(&cfg, 59).unwrap(), "94287082");
    }

    #[test]
    fn parse_otpauth_full_uri() {
        let cfg = parse_otpauth_uri(
            "otpauth://totp/GitHub:octocat?secret=JBSWY3DPEHPK3PXP&issuer=GitHub&digits=6&period=30&algorithm=SHA1",
        )
        .unwrap();
        assert_eq!(cfg.issuer, "GitHub");
        assert_eq!(cfg.account, "octocat");
        assert_eq!(cfg.secret, "JBSWY3DPEHPK3PXP");
    }

    #[test]
    fn parse_otpauth_rejects_garbage() {
        assert!(parse_otpauth_uri("https://example.com").is_err());
        assert!(parse_otpauth_uri("otpauth://totp/X?issuer=Y").is_err());
    }

    #[test]
    fn base32_roundtrip() {
        for data in [
            &b"foo"[..],
            b"Hello!\xde\xad\xbe\xef",
            b"12345678901234567890",
        ] {
            assert_eq!(base32_decode(&base32_encode(data)).unwrap(), data);
        }
    }

    #[test]
    fn remaining_counts_down() {
        let cfg = TotpConfig::new("JBSWY3DPEHPK3PXP");
        let (secs, _) = remaining(&cfg, 61);
        assert_eq!(secs, 29);
    }

    #[test]
    fn spaces_and_hyphens_in_secret_are_ok() {
        let cfg = TotpConfig::new("JBSW Y3DP-EHPK 3PXP");
        assert!(totp_code(&cfg, 0).is_ok());
    }
}
