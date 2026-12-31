//! Seals a small secret so that only the person at this device can get it
//! back, after a biometric check.
//!
//! - **macOS:** a Secure Enclave key that requires Touch ID for every use and
//!   stops working if the enrolled fingerprints change.
//! - **Windows:** a Windows Hello key credential; the sealing key is derived
//!   from its signature, which needs a Hello gesture.
//! - **Elsewhere:** unavailable.
//!
//! The returned blob is safe to store on disk: it is useless on any other
//! device, and useless here without the biometric check.

use std::fmt;
use zeroize::Zeroizing;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// No suitable hardware, or nothing enrolled.
    Unavailable,
    /// The person dismissed the prompt.
    Cancelled,
    /// The platform refused, or the blob no longer matches this device.
    Failed,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Error::Unavailable => "biometric unlock is not available on this device",
            Error::Cancelled => "biometric check was cancelled",
            Error::Failed => "biometric check failed",
        })
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;

#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod platform;
#[cfg(windows)]
#[path = "windows.rs"]
mod platform;
#[cfg(not(any(target_os = "macos", windows)))]
mod platform {
    use super::{Error, Result, Zeroizing};

    pub const NAME: &str = "Biometrics";

    pub fn is_available() -> bool {
        false
    }
    pub fn seal(_secret: &[u8]) -> Result<Vec<u8>> {
        Err(Error::Unavailable)
    }
    pub fn unseal(_blob: &[u8], _reason: &str) -> Result<Zeroizing<Vec<u8>>> {
        Err(Error::Unavailable)
    }
    pub fn forget() {}
}

/// What to call the feature in the interface.
pub const NAME: &str = platform::NAME;

pub fn is_available() -> bool {
    platform::is_available()
}

/// Seals `secret` (at most 64 bytes) to this device.
pub fn seal(secret: &[u8]) -> Result<Vec<u8>> {
    if secret.is_empty() || secret.len() > 64 {
        return Err(Error::Failed);
    }
    platform::seal(secret)
}

/// Shows the biometric prompt and returns the sealed secret.
pub fn unseal(blob: &[u8], reason: &str) -> Result<Zeroizing<Vec<u8>>> {
    platform::unseal(blob, reason)
}

/// Removes any platform key created by [`seal`].
pub fn forget() {
    platform::forget()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Calls into the native code, so a broken link or missing runtime fails
    /// here. Never shows a prompt.
    #[test]
    fn native_layer_answers_without_prompting() {
        let available = is_available();
        assert!(!unseal(b"not a blob", "test").is_ok_and(|_| true));
        if !available {
            assert_eq!(seal(&[1; 32]), Err(Error::Unavailable));
        }
        assert_eq!(seal(&[]), Err(Error::Failed));
    }
}
