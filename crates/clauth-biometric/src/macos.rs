use super::{Error, Result, Zeroizing};
use std::ffi::CString;
use std::os::raw::{c_char, c_int};

pub const NAME: &str = "Touch ID";

/// Large enough for the enclave key reference plus the sealed secret.
const BUFFER: usize = 4096;

extern "C" {
    fn clauth_se_available() -> c_int;
    fn clauth_se_seal(
        secret: *const u8,
        secret_len: usize,
        out: *mut u8,
        capacity: usize,
        out_len: *mut usize,
    ) -> c_int;
    fn clauth_se_unseal(
        blob: *const u8,
        blob_len: usize,
        reason: *const c_char,
        out: *mut u8,
        capacity: usize,
        out_len: *mut usize,
    ) -> c_int;
}

fn check(status: c_int) -> Result<()> {
    match status {
        0 => Ok(()),
        1 => Err(Error::Unavailable),
        2 => Err(Error::Cancelled),
        _ => Err(Error::Failed),
    }
}

pub fn is_available() -> bool {
    // SAFETY: no arguments, returns a plain integer.
    unsafe { clauth_se_available() == 1 }
}

pub fn seal(secret: &[u8]) -> Result<Vec<u8>> {
    let mut out = vec![0u8; BUFFER];
    let mut len = 0usize;
    // SAFETY: pointers and lengths describe live buffers; the callee writes
    // at most `capacity` bytes into `out` and their count into `len`.
    let status = unsafe {
        clauth_se_seal(
            secret.as_ptr(),
            secret.len(),
            out.as_mut_ptr(),
            out.len(),
            &mut len,
        )
    };
    check(status)?;
    out.truncate(len);
    Ok(out)
}

pub fn unseal(blob: &[u8], reason: &str) -> Result<Zeroizing<Vec<u8>>> {
    let reason = CString::new(reason).map_err(|_| Error::Failed)?;
    let mut out = Zeroizing::new(vec![0u8; BUFFER]);
    let mut len = 0usize;
    // SAFETY: as in `seal`; `reason` is NUL-terminated and outlives the call.
    let status = unsafe {
        clauth_se_unseal(
            blob.as_ptr(),
            blob.len(),
            reason.as_ptr(),
            out.as_mut_ptr(),
            out.len(),
            &mut len,
        )
    };
    check(status)?;
    out.truncate(len);
    Ok(out)
}

/// The enclave key only exists inside the blob, so deleting that is enough.
pub fn forget() {}
