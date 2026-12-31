//! Quick unlock with a PIN. A short PIN cannot protect a file, so nothing is
//! written to disk: after the master password has been used once, locking
//! keeps a PIN-wrapped key in memory until the app quits, and a few wrong
//! tries discard it.

use crate::{map_err, storage, AppState};
use clauth_core::crypto::PinLock;
use clauth_core::vault::QuickPin;
use clauth_core::VaultSession;
use serde::Serialize;
use std::sync::{Mutex, MutexGuard, PoisonError};
use zeroize::Zeroizing;

const ATTEMPTS: u8 = 5;
const DIGITS: std::ops::RangeInclusive<usize> = 4..=8;

struct Armed {
    lock: PinLock,
    attempts_left: u8,
}

#[derive(Default)]
pub struct PinState(Mutex<Option<Armed>>);

impl PinState {
    fn armed(&self) -> MutexGuard<'_, Option<Armed>> {
        // Nothing guarded here can be left half-updated.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Called with the session that is about to be locked.
    pub fn arm(&self, session: &VaultSession) {
        if session.needs_new_password() {
            return;
        }
        *self.armed() = session
            .data
            .quick_pin
            .as_ref()
            .and_then(|pin| session.wrap_with_pin(&pin.0).ok())
            .map(|lock| Armed {
                lock,
                attempts_left: ATTEMPTS,
            });
    }

    pub fn disarm(&self) {
        *self.armed() = None;
    }

    /// The mutex is held while trying, so guesses cannot run in parallel.
    fn open(
        &self,
        attempt: impl FnOnce(&PinLock) -> Option<VaultSession>,
    ) -> Result<VaultSession, String> {
        let mut guard = self.armed();
        let armed = guard
            .as_mut()
            .ok_or_else(|| "Use your master password.".to_string())?;
        armed.attempts_left -= 1;
        if let Some(session) = attempt(&armed.lock) {
            armed.attempts_left = ATTEMPTS;
            return Ok(session);
        }
        let left = armed.attempts_left;
        if left == 0 {
            *guard = None;
            return Err("Too many wrong PINs. Use your master password.".to_string());
        }
        Err(format!(
            "Wrong PIN. {left} {} left.",
            if left == 1 { "try" } else { "tries" }
        ))
    }
}

#[derive(Serialize)]
pub struct PinStatus {
    enabled: bool,
    ready: bool,
}

#[tauri::command(async)]
pub fn pin_status(state: tauri::State<'_, AppState>) -> Result<PinStatus, String> {
    let enabled = state
        .lock_session()?
        .as_ref()
        .is_some_and(|s| s.data.quick_pin.is_some());
    Ok(PinStatus {
        enabled,
        ready: state.pin.armed().is_some(),
    })
}

/// Setting a PIN asks for the master password; `None` turns it off.
#[tauri::command(async)]
pub fn pin_set(
    state: tauri::State<'_, AppState>,
    password: String,
    pin: Option<String>,
) -> Result<(), String> {
    let password = Zeroizing::new(password);
    if let Some(pin) = &pin {
        if !DIGITS.contains(&pin.len()) || !pin.bytes().all(|b| b.is_ascii_digit()) {
            return Err("The PIN must be 4 to 8 digits.".to_string());
        }
        state.with_session(|s| {
            s.verify_password(&password)
                .map_err(|_| "Wrong master password.".to_string())
        })?;
    }
    state.mutate(|data| data.quick_pin = pin.map(QuickPin))?;
    state.pin.disarm();
    Ok(())
}

#[tauri::command(async)]
pub fn vault_unlock_pin(state: tauri::State<'_, AppState>, pin: String) -> Result<(), String> {
    let pin = Zeroizing::new(pin);
    let envelope = storage::read_envelope(&state.path()?)?;
    let session = state.pin.open(|lock| {
        VaultSession::unlock_with_pin(&envelope, lock, &pin)
            .map_err(map_err)
            .ok()
    })?;
    let mut guard = state.lock_session()?;
    if guard.is_none() {
        *guard = Some(session);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use clauth_core::kdf::KdfParams;
    use clauth_core::VaultData;

    #[test]
    fn wrong_pins_run_out_and_disarm() {
        let data = VaultData {
            quick_pin: Some(QuickPin("4821".into())),
            ..VaultData::default()
        };
        let (session, envelope, _) = VaultSession::create_with_kdf(
            "test-password-123",
            data,
            KdfParams::generate_fast_for_tests(),
        )
        .unwrap();
        let state = PinState::default();
        state.arm(&session);
        let try_pin =
            |pin: &str| state.open(|lock| VaultSession::unlock_with_pin(&envelope, lock, pin).ok());
        for _ in 0..ATTEMPTS - 1 {
            assert!(try_pin("0000").is_err());
        }
        // A correct PIN restores the allowance.
        assert!(try_pin("4821").is_ok());
        for _ in 0..ATTEMPTS {
            assert!(try_pin("0000").is_err());
        }
        assert!(try_pin("4821").is_err());
    }
}
