//! Windows Hello. The credential's RSA signature over a random challenge is
//! deterministic, so it can derive the key that seals the secret, and it can
//! only be produced after a Hello gesture.
//!
//! Blob layout: 32-byte challenge, 24-byte nonce, XChaCha20-Poly1305 box.

use super::{Error, Result, Zeroizing};
use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use rand::RngCore;
use sha2::{Digest, Sha256};
use windows::core::{Array, HSTRING};
use windows::Security::Credentials::{
    KeyCredential, KeyCredentialCreationOption, KeyCredentialManager, KeyCredentialStatus,
};
use windows::Security::Cryptography::CryptographicBuffer;

pub const NAME: &str = "Windows Hello";

const CREDENTIAL: &str = "Clauth vault unlock";
const CHALLENGE: usize = 32;
const NONCE: usize = 24;

fn failed(_: windows::core::Error) -> Error {
    Error::Failed
}

fn check(status: KeyCredentialStatus) -> Result<()> {
    match status {
        KeyCredentialStatus::Success => Ok(()),
        KeyCredentialStatus::UserCanceled => Err(Error::Cancelled),
        _ => Err(Error::Failed),
    }
}

pub fn is_available() -> bool {
    KeyCredentialManager::IsSupportedAsync()
        .and_then(|op| op.join())
        .unwrap_or(false)
}

fn sealing_key(credential: &KeyCredential, challenge: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
    let data = CryptographicBuffer::CreateFromByteArray(challenge).map_err(failed)?;
    let signed = credential
        .RequestSignAsync(&data)
        .and_then(|op| op.join())
        .map_err(failed)?;
    check(signed.Status().map_err(failed)?)?;
    let buffer = signed.Result().map_err(failed)?;
    let mut bytes = Array::<u8>::new();
    CryptographicBuffer::CopyToByteArray(&buffer, &mut bytes).map_err(failed)?;
    let key = Zeroizing::new(Sha256::digest(&*bytes).to_vec());
    bytes.fill(0);
    Ok(key)
}

pub fn seal(secret: &[u8]) -> Result<Vec<u8>> {
    if !is_available() {
        return Err(Error::Unavailable);
    }
    let created = KeyCredentialManager::RequestCreateAsync(
        &HSTRING::from(CREDENTIAL),
        KeyCredentialCreationOption::ReplaceExisting,
    )
    .and_then(|op| op.join())
    .map_err(failed)?;
    check(created.Status().map_err(failed)?)?;

    let mut challenge = [0u8; CHALLENGE];
    let mut nonce = [0u8; NONCE];
    rand::thread_rng().fill_bytes(&mut challenge);
    rand::thread_rng().fill_bytes(&mut nonce);
    let key = sealing_key(&created.Credential().map_err(failed)?, &challenge)?;
    let sealed = XChaCha20Poly1305::new(key.as_slice().into())
        .encrypt(XNonce::from_slice(&nonce), secret)
        .map_err(|_| Error::Failed)?;

    Ok([&challenge[..], &nonce[..], &sealed[..]].concat())
}

/// `reason` is unused: Windows Hello writes its own prompt.
pub fn unseal(blob: &[u8], _reason: &str) -> Result<Zeroizing<Vec<u8>>> {
    if blob.len() <= CHALLENGE + NONCE {
        return Err(Error::Failed);
    }
    let (challenge, rest) = blob.split_at(CHALLENGE);
    let (nonce, sealed) = rest.split_at(NONCE);
    let opened = KeyCredentialManager::OpenAsync(&HSTRING::from(CREDENTIAL))
        .and_then(|op| op.join())
        .map_err(failed)?;
    check(opened.Status().map_err(failed)?)?;
    let key = sealing_key(&opened.Credential().map_err(failed)?, challenge)?;
    XChaCha20Poly1305::new(key.as_slice().into())
        .decrypt(XNonce::from_slice(nonce), sealed)
        .map(Zeroizing::new)
        .map_err(|_| Error::Failed)
}

pub fn forget() {
    let _ = KeyCredentialManager::DeleteAsync(&HSTRING::from(CREDENTIAL)).and_then(|op| op.join());
}
