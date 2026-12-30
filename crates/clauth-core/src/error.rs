use std::fmt;

pub type Result<T> = std::result::Result<T, CoreError>;

#[derive(Debug)]
pub enum CoreError {
    /// Wrong password / recovery code, or corrupted/tampered vault.
    /// Deliberately indistinguishable: AEAD verification failure is the
    /// only signal an attacker gets either way.
    InvalidCredentialsOrCorrupt,
    /// Caller tried to use a locked vault.
    Locked,
    InvalidInput(String),
    Crypto(String),
    Serialization(String),
}

impl fmt::Display for CoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CoreError::InvalidCredentialsOrCorrupt => {
                write!(f, "invalid credentials or corrupted vault")
            }
            CoreError::Locked => write!(f, "vault is locked"),
            CoreError::InvalidInput(m) => write!(f, "invalid input: {m}"),
            CoreError::Crypto(m) => write!(f, "cryptographic error: {m}"),
            CoreError::Serialization(m) => write!(f, "serialization error: {m}"),
        }
    }
}

impl std::error::Error for CoreError {}

impl From<serde_json::Error> for CoreError {
    fn from(e: serde_json::Error) -> Self {
        CoreError::Serialization(e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_messages() {
        assert!(CoreError::Locked.to_string().contains("locked"));
        assert!(CoreError::InvalidInput("x".into())
            .to_string()
            .contains("invalid input"));
    }
}
