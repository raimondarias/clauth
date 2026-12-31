//! Encrypted vault envelope + session handling.
//!
//! On-disk format (`EncryptedVault`, JSON — safe to upload to *any* cloud
//! provider because it contains only ciphertext and KDF parameters):
//!
//! ```text
//! {
//!   "format": "clauth-vault", "version": 1, "revision": 42,
//!   "created_at": ..., "updated_at": ...,
//!   "kdf": { salt_b64, m_cost_kib, t_cost, p_cost },
//!   "wrapped_dek_master":   { nonce_b64, ciphertext_b64 },
//!   "wrapped_dek_recovery": { nonce_b64, ciphertext_b64 } | null,
//!   "nonce_b64": "...", "ciphertext_b64": "..."   // vault payload under DEK
//! }
//! ```
//!
//! - The random 256-bit DEK encrypts the payload. Its AAD binds the
//!   payload to format + revision, so ciphertext cannot be transplanted
//!   between vaults or silently rolled back to an older revision.
//! - The DEK is wrapped (encrypted) independently under the master key
//!   and under the recovery-code key, each with its own AAD. Wrapped keys
//!   therefore stay valid across saves and only change on password change.
//! - Every encryption uses a fresh random 192-bit XChaCha20 nonce.

use crate::error::{CoreError, Result};
use crate::kdf::{base64_decode, base64_encode, derive_master_key, KdfParams, KEY_LEN};
use crate::vault::{now_unix, VaultData};
use chacha20poly1305::{
    aead::{Aead, KeyInit, Payload},
    XChaCha20Poly1305, XNonce,
};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use zeroize::{Zeroize, Zeroizing};

pub const FORMAT_NAME: &str = "clauth-vault";
pub const ENVELOPE_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WrappedKey {
    pub nonce_b64: String,
    pub ciphertext_b64: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EncryptedVault {
    pub format: String,
    pub version: u32,
    /// Monotonic counter incremented on every save. Sync compares it
    /// (with `updated_at`) to detect conflicts without seeing any data.
    pub revision: u64,
    pub created_at: u64,
    pub updated_at: u64,
    pub kdf: KdfParams,
    pub wrapped_dek_master: WrappedKey,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wrapped_dek_recovery: Option<WrappedKey>,
    pub nonce_b64: String,
    pub ciphertext_b64: String,
}

fn aad_payload(revision: u64) -> Vec<u8> {
    format!("{FORMAT_NAME}:v{ENVELOPE_VERSION}:payload:rev:{revision}").into_bytes()
}

fn aad_wrap(kind: &str) -> Vec<u8> {
    format!("{FORMAT_NAME}:v{ENVELOPE_VERSION}:wrap:{kind}").into_bytes()
}

fn random_bytes(len: usize) -> Vec<u8> {
    let mut buf = vec![0u8; len];
    rand::thread_rng().fill_bytes(&mut buf);
    buf
}

fn encrypt_with(key: &[u8], plaintext: &[u8], aad: &[u8]) -> Result<WrappedKey> {
    let cipher = XChaCha20Poly1305::new(key.into());
    let mut nonce = [0u8; 24];
    rand::thread_rng().fill_bytes(&mut nonce);
    let ciphertext = cipher
        .encrypt(
            XNonce::from_slice(&nonce),
            Payload {
                msg: plaintext,
                aad,
            },
        )
        .map_err(|_| CoreError::Crypto("encryption failed".into()))?;
    Ok(WrappedKey {
        nonce_b64: base64_encode(&nonce),
        ciphertext_b64: base64_encode(&ciphertext),
    })
}

fn decrypt_with(key: &[u8], wrapped: &WrappedKey, aad: &[u8]) -> Result<Vec<u8>> {
    let cipher = XChaCha20Poly1305::new(key.into());
    let nonce_bytes = base64_decode(&wrapped.nonce_b64)?;
    if nonce_bytes.len() != 24 {
        return Err(CoreError::InvalidCredentialsOrCorrupt);
    }
    let ciphertext = base64_decode(&wrapped.ciphertext_b64)?;
    cipher
        .decrypt(
            XNonce::from_slice(&nonce_bytes),
            Payload {
                msg: &ciphertext,
                aad,
            },
        )
        .map_err(|_| CoreError::InvalidCredentialsOrCorrupt)
}

/// Recovery code: 256 bits of entropy from the OS CSPRNG, base32-encoded
/// in groups of 4 for human transcription. Shown **once** at creation.
pub fn generate_recovery_code() -> (String, Zeroizing<Vec<u8>>) {
    let raw = Zeroizing::new(random_bytes(32));
    let encoded = crate::totp::base32_encode(&raw);
    let grouped: Vec<String> = encoded
        .as_bytes()
        .chunks(4)
        .map(|c| String::from_utf8_lossy(c).into_owned())
        .collect();
    (grouped.join("-"), raw)
}

/// Parses a user-entered recovery code back into raw key bytes.
pub fn parse_recovery_code(input: &str) -> Result<Zeroizing<Vec<u8>>> {
    let cleaned: String = input
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .collect::<String>()
        .to_uppercase();
    let bytes =
        crate::totp::base32_decode(&cleaned).map_err(|_| CoreError::InvalidCredentialsOrCorrupt)?;
    if bytes.len() != 32 {
        return Err(CoreError::InvalidCredentialsOrCorrupt);
    }
    Ok(Zeroizing::new(bytes))
}

/// An unlocked vault. DEK + master key live only in memory (zeroized on
/// lock/drop) so every save can re-encrypt at a new revision.
pub struct VaultSession {
    dek: Zeroizing<Vec<u8>>,
    /// `None` only between recovery-unlock and setting a new password.
    master_key: Option<Zeroizing<Vec<u8>>>,
    pub data: VaultData,
    pub revision: u64,
    created_at: u64,
    kdf: KdfParams,
    wrapped_master: WrappedKey,
    wrapped_recovery: Option<WrappedKey>,
    locked: bool,
    /// Opened with the device key: fully usable without the master key.
    device_unlocked: bool,
}

impl VaultSession {
    /// Creates a brand-new vault: session, envelope, one-time recovery code.
    pub fn create(
        master_password: &str,
        initial: VaultData,
    ) -> Result<(Self, EncryptedVault, String)> {
        Self::create_with_kdf(master_password, initial, KdfParams::generate())
    }

    pub fn create_with_kdf(
        master_password: &str,
        initial: VaultData,
        kdf: KdfParams,
    ) -> Result<(Self, EncryptedVault, String)> {
        let master_key = derive_master_key(master_password, &kdf)?;
        let dek = Zeroizing::new(random_bytes(KEY_LEN));
        let (recovery_code, recovery_key) = generate_recovery_code();
        let now = now_unix();
        let mut session = Self {
            dek: dek.clone(),
            master_key: Some(master_key.clone()),
            data: initial,
            revision: 1,
            created_at: now,
            kdf,
            wrapped_master: encrypt_with(&master_key, &dek, &aad_wrap("master"))?,
            wrapped_recovery: Some(encrypt_with(&recovery_key, &dek, &aad_wrap("recovery"))?),
            locked: false,
            device_unlocked: false,
        };
        let envelope = session.encrypt_payload()?;
        Ok((session, envelope, recovery_code))
    }

    pub fn unlock_with_password(envelope: &EncryptedVault, master_password: &str) -> Result<Self> {
        check_envelope(envelope)?;
        let master_key = derive_master_key(master_password, &envelope.kdf)?;
        let dek = decrypt_with(
            &master_key,
            &envelope.wrapped_dek_master,
            &aad_wrap("master"),
        )?;
        Self::from_envelope(envelope.clone(), Zeroizing::new(dek), Some(master_key))
    }

    /// Unlocks with a recovery code. Caller must immediately call
    /// [`Self::set_master_password`] — saves are refused until then.
    pub fn unlock_with_recovery(envelope: &EncryptedVault, recovery_code: &str) -> Result<Self> {
        check_envelope(envelope)?;
        let wrapped = envelope
            .wrapped_dek_recovery
            .as_ref()
            .ok_or(CoreError::InvalidCredentialsOrCorrupt)?;
        let recovery_key = parse_recovery_code(recovery_code)?;
        let dek = decrypt_with(&recovery_key, wrapped, &aad_wrap("recovery"))?;
        Self::from_envelope(envelope.clone(), Zeroizing::new(dek), None)
    }

    fn from_envelope(
        envelope: EncryptedVault,
        dek: Zeroizing<Vec<u8>>,
        master_key: Option<Zeroizing<Vec<u8>>>,
    ) -> Result<Self> {
        let payload = decrypt_with(
            &dek,
            &WrappedKey {
                nonce_b64: envelope.nonce_b64.clone(),
                ciphertext_b64: envelope.ciphertext_b64.clone(),
            },
            &aad_payload(envelope.revision),
        )?;
        let data: VaultData =
            serde_json::from_slice(&payload).map_err(|_| CoreError::InvalidCredentialsOrCorrupt)?;
        Ok(Self {
            dek,
            master_key,
            data,
            revision: envelope.revision,
            created_at: envelope.created_at,
            kdf: envelope.kdf,
            wrapped_master: envelope.wrapped_dek_master,
            wrapped_recovery: envelope.wrapped_dek_recovery,
            locked: false,
            device_unlocked: false,
        })
    }

    /// Encrypts current data at the *current* revision (creation path).
    fn encrypt_payload(&mut self) -> Result<EncryptedVault> {
        let plaintext = serde_json::to_vec(&self.data)?;
        let payload = encrypt_with(&self.dek, &plaintext, &aad_payload(self.revision))?;
        Ok(self.envelope(payload, now_unix()))
    }

    /// Normal save: bumps revision, fresh nonce, wrapped keys unchanged
    /// (their AAD is revision-independent).
    pub fn save(&mut self) -> Result<EncryptedVault> {
        if self.locked {
            return Err(CoreError::Locked);
        }
        if self.needs_new_password() {
            return Err(CoreError::InvalidInput(
                "set a new master password before saving (recovery unlock)".into(),
            ));
        }
        self.revision += 1;
        self.encrypt_payload()
    }

    fn envelope(&self, payload: WrappedKey, updated_at: u64) -> EncryptedVault {
        EncryptedVault {
            format: FORMAT_NAME.to_string(),
            version: ENVELOPE_VERSION,
            revision: self.revision,
            created_at: self.created_at,
            updated_at,
            kdf: self.kdf.clone(),
            wrapped_dek_master: self.wrapped_master.clone(),
            wrapped_dek_recovery: self.wrapped_recovery.clone(),
            nonce_b64: payload.nonce_b64,
            ciphertext_b64: payload.ciphertext_b64,
        }
    }

    /// Sets/replaces the master password (fresh salt). Same DEK, so the
    /// recovery code keeps working. Returns the envelope to persist.
    pub fn set_master_password(&mut self, new_password: &str) -> Result<EncryptedVault> {
        self.set_master_password_with_params(new_password, KdfParams::generate())
    }

    pub fn set_master_password_with_params(
        &mut self,
        new_password: &str,
        new_kdf: KdfParams,
    ) -> Result<EncryptedVault> {
        if self.locked {
            return Err(CoreError::Locked);
        }
        let new_key = derive_master_key(new_password, &new_kdf)?;
        self.wrapped_master = encrypt_with(&new_key, &self.dek, &aad_wrap("master"))?;
        self.kdf = new_kdf;
        self.master_key = Some(new_key);
        self.revision += 1;
        self.encrypt_payload()
    }

    /// Checks `password` against the current master password.
    pub fn verify_password(&self, password: &str) -> Result<()> {
        if self.locked {
            return Err(CoreError::Locked);
        }
        let key = derive_master_key(password, &self.kdf)?;
        let mut dek = decrypt_with(&key, &self.wrapped_master, &aad_wrap("master"))?;
        dek.zeroize();
        Ok(())
    }

    /// Replaces the recovery code; the previous one stops working on the
    /// returned envelope (older backups still accept it).
    pub fn rotate_recovery_code(&mut self) -> Result<(EncryptedVault, String)> {
        if self.locked {
            return Err(CoreError::Locked);
        }
        if self.needs_new_password() {
            return Err(CoreError::InvalidInput(
                "set a new master password first".into(),
            ));
        }
        let (code, key) = generate_recovery_code();
        self.wrapped_recovery = Some(encrypt_with(&key, &self.dek, &aad_wrap("recovery"))?);
        Ok((self.save()?, code))
    }

    /// Wraps the DEK under a random key that the platform protects with
    /// biometrics. The result lives outside the vault file, so it never
    /// travels with backups or sync.
    pub fn wrap_for_device(&self) -> Result<(WrappedKey, Zeroizing<Vec<u8>>)> {
        if self.locked {
            return Err(CoreError::Locked);
        }
        let device_key = Zeroizing::new(random_bytes(KEY_LEN));
        let wrapped = encrypt_with(&device_key, &self.dek, &aad_wrap("device"))?;
        Ok((wrapped, device_key))
    }

    /// Unlocks with the key released by a biometric check. The session cannot
    /// verify the master password it was not given, but can still do so later
    /// from the envelope's KDF parameters.
    pub fn unlock_with_device_key(
        envelope: &EncryptedVault,
        wrapped: &WrappedKey,
        device_key: &[u8],
    ) -> Result<Self> {
        check_envelope(envelope)?;
        if device_key.len() != KEY_LEN {
            return Err(CoreError::InvalidCredentialsOrCorrupt);
        }
        let dek = decrypt_with(device_key, wrapped, &aad_wrap("device"))?;
        let mut session = Self::from_envelope(envelope.clone(), Zeroizing::new(dek), None)?;
        session.device_unlocked = true;
        Ok(session)
    }

    /// Wraps the DEK under a short PIN. A PIN is trivial to guess offline,
    /// so the result must only ever live in memory, behind an attempt limit.
    pub fn wrap_with_pin(&self, pin: &str) -> Result<PinLock> {
        if self.locked {
            return Err(CoreError::Locked);
        }
        let kdf = KdfParams::generate();
        let key = derive_master_key(pin, &kdf)?;
        let wrapped = encrypt_with(&key, &self.dek, &aad_wrap("pin"))?;
        Ok(PinLock { kdf, wrapped })
    }

    pub fn unlock_with_pin(envelope: &EncryptedVault, lock: &PinLock, pin: &str) -> Result<Self> {
        check_envelope(envelope)?;
        let key = derive_master_key(pin, &lock.kdf)?;
        let dek = decrypt_with(&key, &lock.wrapped, &aad_wrap("pin"))?;
        let mut session = Self::from_envelope(envelope.clone(), Zeroizing::new(dek), None)?;
        session.device_unlocked = true;
        Ok(session)
    }

    pub fn lock(&mut self) {
        self.locked = true;
        self.dek.zeroize();
        if let Some(key) = &mut self.master_key {
            key.zeroize();
        }
        self.master_key = None;
        self.data = VaultData::default();
    }

    pub fn is_locked(&self) -> bool {
        self.locked
    }

    pub fn needs_new_password(&self) -> bool {
        self.master_key.is_none() && !self.device_unlocked && !self.locked
    }
}

/// What [`VaultSession::unlock_with_pin`] needs. Deliberately not
/// serializable: it must not reach the disk.
pub struct PinLock {
    kdf: KdfParams,
    wrapped: WrappedKey,
}

impl Drop for VaultSession {
    fn drop(&mut self) {
        self.dek.zeroize();
        if let Some(key) = &mut self.master_key {
            key.zeroize();
        }
    }
}

/// Structural check that needs no password: used before a file is allowed
/// to replace the local vault, and again on every unlock.
pub fn check_envelope(envelope: &EncryptedVault) -> Result<()> {
    if envelope.format != FORMAT_NAME
        || envelope.version != ENVELOPE_VERSION
        || !envelope.kdf.within_limits()
    {
        return Err(CoreError::InvalidCredentialsOrCorrupt);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vault::{now_unix, VaultItem};
    use crate::ItemKind;

    fn fast() -> KdfParams {
        KdfParams::generate_fast_for_tests()
    }

    fn sample_data() -> VaultData {
        let mut data = VaultData::default();
        let mut item = VaultItem::new(ItemKind::Login, "GitHub", 100);
        item.username = Some("octocat@example.com".into());
        item.password = Some("hunter2".into());
        data.upsert(item, 100);
        data
    }

    #[test]
    fn create_unlock_roundtrip_password_and_recovery() {
        let (mut session, envelope, recovery) =
            VaultSession::create_with_kdf("correct-password-123", sample_data(), fast()).unwrap();
        assert_eq!(envelope.revision, 1);
        assert!(!recovery.is_empty());

        // Edit + save bumps revision; password unlock must still work.
        session.data.items[0].title = "GitHub (work)".into();
        let envelope = session.save().unwrap();
        assert_eq!(envelope.revision, 2);

        let unlocked =
            VaultSession::unlock_with_password(&envelope, "correct-password-123").unwrap();
        assert_eq!(unlocked.data.items[0].password.as_deref(), Some("hunter2"));
        assert_eq!(unlocked.data.items[0].title, "GitHub (work)");

        let recovered = VaultSession::unlock_with_recovery(&envelope, &recovery).unwrap();
        assert_eq!(recovered.data.items.len(), 1);
        assert!(recovered.needs_new_password());

        assert!(VaultSession::unlock_with_password(&envelope, "wrong-password").is_err());
        assert!(VaultSession::unlock_with_recovery(&envelope, "AAAA-AAAA").is_err());
    }

    #[test]
    fn tampered_ciphertext_and_rollback_fail() {
        let (_, envelope, _) =
            VaultSession::create_with_kdf("pw-123456", sample_data(), fast()).unwrap();
        let mut tampered = envelope.clone();
        tampered.ciphertext_b64 = base64_encode(b"tampered-bytes-1234567890");
        assert!(VaultSession::unlock_with_password(&tampered, "pw-123456").is_err());

        // Rolling revision back breaks payload AAD.
        let mut rolled = envelope;
        rolled.revision = rolled.revision.saturating_sub(1);
        assert!(VaultSession::unlock_with_password(&rolled, "pw-123456").is_err());
        let _ = now_unix();
    }

    #[test]
    fn lock_blocks_save_and_clears_data() {
        let (mut session, _, _) =
            VaultSession::create_with_kdf("pw-123456", sample_data(), fast()).unwrap();
        session.lock();
        assert!(session.is_locked());
        assert!(session.save().is_err());
        assert!(session.data.items.is_empty());
    }

    #[test]
    fn recovery_unlock_requires_new_password_before_save() {
        let (_, envelope, recovery) =
            VaultSession::create_with_kdf("old-password", sample_data(), fast()).unwrap();
        let mut recovered = VaultSession::unlock_with_recovery(&envelope, &recovery).unwrap();
        assert!(recovered.save().is_err());
        let env2 = recovered
            .set_master_password_with_params("brand-new-password", fast())
            .unwrap();
        assert!(VaultSession::unlock_with_password(&env2, "old-password").is_err());
        assert!(VaultSession::unlock_with_password(&env2, "brand-new-password").is_ok());
        // Recovery code still works after password rotation.
        assert!(VaultSession::unlock_with_recovery(&env2, &recovery).is_ok());
    }

    #[test]
    fn change_password_via_set_master_password() {
        let (mut session, _, _) =
            VaultSession::create_with_kdf("old-password", sample_data(), fast()).unwrap();
        let env = session
            .set_master_password_with_params("new-password", fast())
            .unwrap();
        assert!(VaultSession::unlock_with_password(&env, "old-password").is_err());
        assert!(VaultSession::unlock_with_password(&env, "new-password").is_ok());
    }

    #[test]
    fn verify_password_and_rotate_recovery_code() {
        let (mut session, _, old_code) =
            VaultSession::create_with_kdf("pw-123456", sample_data(), fast()).unwrap();
        assert!(session.verify_password("pw-123456").is_ok());
        assert!(session.verify_password("wrong").is_err());

        let (envelope, new_code) = session.rotate_recovery_code().unwrap();
        assert!(VaultSession::unlock_with_recovery(&envelope, &old_code).is_err());
        assert!(VaultSession::unlock_with_recovery(&envelope, &new_code).is_ok());
        assert!(VaultSession::unlock_with_password(&envelope, "pw-123456").is_ok());
    }

    #[test]
    fn device_key_unlocks_and_can_save() {
        let (session, envelope, _) =
            VaultSession::create_with_kdf("pw-123456", sample_data(), fast()).unwrap();
        let (wrapped, key) = session.wrap_for_device().unwrap();

        let mut opened = VaultSession::unlock_with_device_key(&envelope, &wrapped, &key).unwrap();
        assert!(!opened.needs_new_password());
        assert!(opened.verify_password("pw-123456").is_ok());
        let saved = opened.save().unwrap();
        assert!(VaultSession::unlock_with_password(&saved, "pw-123456").is_ok());

        assert!(VaultSession::unlock_with_device_key(&envelope, &wrapped, &[0; 32]).is_err());
        // A device wrap is not interchangeable with another vault.
        let (_, other, _) =
            VaultSession::create_with_kdf("pw-123456", sample_data(), fast()).unwrap();
        assert!(VaultSession::unlock_with_device_key(&other, &wrapped, &key).is_err());
    }

    #[test]
    fn recovery_code_roundtrip() {
        let (code, raw) = generate_recovery_code();
        let parsed = parse_recovery_code(&code).unwrap();
        assert_eq!(parsed.as_slice(), raw.as_slice());
        assert_eq!(raw.len(), 32);
        let messy = code.to_lowercase().replace('-', " ");
        assert!(parse_recovery_code(&messy).is_ok());
        assert!(parse_recovery_code("TOO-SHORT").is_err());
    }

    #[test]
    fn envelope_json_roundtrip() {
        let (_, envelope, _) =
            VaultSession::create_with_kdf("pw-123456", VaultData::default(), fast()).unwrap();
        let json = serde_json::to_string(&envelope).unwrap();
        let parsed: EncryptedVault = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.format, FORMAT_NAME);
        assert!(VaultSession::unlock_with_password(&parsed, "pw-123456").is_ok());
    }

    #[test]
    fn pin_reopens_the_same_vault_only() {
        let (session, envelope, _) =
            VaultSession::create_with_kdf("pw-123456", sample_data(), fast()).unwrap();
        let lock = session.wrap_with_pin("4821").unwrap();
        assert!(VaultSession::unlock_with_pin(&envelope, &lock, "4822").is_err());
        let mut opened = VaultSession::unlock_with_pin(&envelope, &lock, "4821").unwrap();
        assert!(!opened.needs_new_password());
        assert!(opened.verify_password("pw-123456").is_ok());
        assert!(VaultSession::unlock_with_password(&opened.save().unwrap(), "pw-123456").is_ok());

        let (_, other, _) =
            VaultSession::create_with_kdf("pw-123456", sample_data(), fast()).unwrap();
        assert!(VaultSession::unlock_with_pin(&other, &lock, "4821").is_err());
    }
}
