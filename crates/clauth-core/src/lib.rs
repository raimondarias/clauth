//! Clauth core library.
//!
//! Everything security-critical lives here and contains **no platform or UI
//! assumptions**, so the exact same code runs on Windows, Linux, macOS,
//! Android and iOS (via Tauri 2 mobile targets).
//!
//! Cryptography summary (see `SECURITY.md` at the repository root):
//! - Master password -> Argon2id (OWASP second-recommended parameters)
//! - Random 256-bit data-encryption key (DEK) wraps the whole vault
//! - DEK is wrapped independently by the master key and by a recovery code
//! - XChaCha20-Poly1305 (AEAD) for every encryption, fresh nonce every time
//! - Secret keys are held in `Zeroizing` buffers and wiped on drop/lock

pub mod crypto;
pub mod error;
pub mod export;
pub mod generator;
pub mod health;
pub mod import;
pub mod kdf;
pub mod totp;
pub mod vault;

pub use crypto::{EncryptedVault, VaultSession};
pub use error::{CoreError, Result};
pub use generator::{generate_passphrase, generate_password, PasswordOptions};
pub use import::ImportReport;
pub use totp::{parse_otpauth_uri, TotpAlgorithm, TotpConfig, TotpError};
pub use vault::{now_unix, Group, ItemKind, VaultData, VaultDataView, VaultItem, VaultItemView};
