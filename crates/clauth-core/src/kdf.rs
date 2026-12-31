//! Master-password key derivation (Argon2id).
//!
//! Parameters follow the OWASP Password Storage Cheat Sheet
//! (second recommendation): m = 64 MiB, t = 3, p = 4, output = 32 bytes.
//! They are stored inside every vault envelope so they can be raised
//! transparently on future unlocks without breaking old vaults.

use crate::error::{CoreError, Result};
use argon2::{Argon2, Params};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

pub const KEY_LEN: usize = 32;
pub const DEFAULT_M_COST_KIB: u32 = 64 * 1024;
pub const DEFAULT_T_COST: u32 = 3;
pub const DEFAULT_P_COST: u32 = 4;

/// Upper bounds for parameters read from a vault file. A crafted backup
/// must not be able to exhaust memory or hang the app on unlock.
pub const MAX_M_COST_KIB: u32 = 1024 * 1024;
pub const MAX_T_COST: u32 = 16;
pub const MAX_P_COST: u32 = 16;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct KdfParams {
    /// Salt, base64 (without padding is fine; we emit padded standard base64).
    pub salt_b64: String,
    pub m_cost_kib: u32,
    pub t_cost: u32,
    pub p_cost: u32,
}

impl KdfParams {
    pub fn generate() -> Self {
        let mut salt = [0u8; 16];
        rand::thread_rng().fill_bytes(&mut salt);
        Self {
            salt_b64: base64_encode(&salt),
            m_cost_kib: DEFAULT_M_COST_KIB,
            t_cost: DEFAULT_T_COST,
            p_cost: DEFAULT_P_COST,
        }
    }

    /// Whether the cost parameters are safe to run.
    pub fn within_limits(&self) -> bool {
        self.m_cost_kib <= MAX_M_COST_KIB && self.t_cost <= MAX_T_COST && self.p_cost <= MAX_P_COST
    }

    /// Fast parameters for tests/benchmarks. Never used for real vaults
    /// created through the app (those always call `generate()`).
    pub fn generate_fast_for_tests() -> Self {
        let mut salt = [0u8; 16];
        rand::thread_rng().fill_bytes(&mut salt);
        Self {
            salt_b64: base64_encode(&salt),
            m_cost_kib: 8 * 1024,
            t_cost: 1,
            p_cost: 1,
        }
    }
}

/// Derives a 32-byte master key from a password and the stored parameters.
pub fn derive_master_key(password: &str, params: &KdfParams) -> Result<Zeroizing<Vec<u8>>> {
    if password.is_empty() {
        return Err(CoreError::InvalidInput("password must not be empty".into()));
    }
    if !params.within_limits() {
        return Err(CoreError::InvalidCredentialsOrCorrupt);
    }
    let salt = base64_decode(&params.salt_b64)?;
    if salt.len() < 8 {
        return Err(CoreError::InvalidCredentialsOrCorrupt);
    }
    let argon_params = Params::new(
        params.m_cost_kib,
        params.t_cost,
        params.p_cost,
        Some(KEY_LEN),
    )
    .map_err(|e| CoreError::Crypto(e.to_string()))?;

    // Argon2id directly (not PHC string hashing): we need raw key bytes to
    // wrap the vault DEK, and re-deriving with a fresh salt happens on
    // password change.
    let argon2 = Argon2::new(
        argon2::Algorithm::Argon2id,
        argon2::Version::V0x13,
        argon_params,
    );
    let mut key = Zeroizing::new(vec![0u8; KEY_LEN]);
    argon2
        .hash_password_into(password.as_bytes(), &salt, &mut key)
        .map_err(|e| CoreError::Crypto(e.to_string()))?;

    Ok(key)
}

pub fn base64_encode(bytes: &[u8]) -> String {
    use base64::{engine::general_purpose::STANDARD, Engine as _};
    STANDARD.encode(bytes)
}

pub fn base64_decode(s: &str) -> Result<Vec<u8>> {
    use base64::{engine::general_purpose::STANDARD, Engine as _};
    STANDARD
        .decode(s.trim())
        .map_err(|_| CoreError::InvalidCredentialsOrCorrupt)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn derives_same_key_deterministically() {
        let p = KdfParams::generate_fast_for_tests();
        let a = derive_master_key("correct horse battery staple", &p).unwrap();
        let b = derive_master_key("correct horse battery staple", &p).unwrap();
        assert_eq!(a.as_slice(), b.as_slice());
        assert_eq!(a.len(), KEY_LEN);
    }

    #[test]
    fn different_password_different_key() {
        let p = KdfParams::generate_fast_for_tests();
        let a = derive_master_key("password-one", &p).unwrap();
        let b = derive_master_key("password-two", &p).unwrap();
        assert_ne!(a.as_slice(), b.as_slice());
    }

    #[test]
    fn empty_password_rejected() {
        let p = KdfParams::generate_fast_for_tests();
        assert!(derive_master_key("", &p).is_err());
    }

    #[test]
    fn excessive_cost_parameters_rejected() {
        let mut p = KdfParams::generate_fast_for_tests();
        p.m_cost_kib = u32::MAX;
        assert!(derive_master_key("password", &p).is_err());
    }

    #[test]
    fn default_params_match_owasp() {
        let p = KdfParams::generate();
        assert_eq!(p.m_cost_kib, 64 * 1024);
        assert_eq!(p.t_cost, 3);
        assert_eq!(p.p_cost, 4);
    }
}
