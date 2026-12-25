//! Pure-Rust PAM module (`pam_atrium_pin.so`) and Argon2id verifier for
//! Atrium TVOS 4-button controller PIN couch authentication.

use std::ffi::{CStr, c_char, c_int, c_void};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use argon2::Argon2;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use atrium_ipc::AtriumError;
use atrium_ipc::dbus::PINS_DIR;
use rand_core::OsRng;
use serde::{Deserialize, Serialize};

/// Canonical controller button tokens accepted in a 4-button PIN.
pub const VALID_TOKENS: &[&str] = &[
    "UP", "DOWN", "LEFT", "RIGHT", "A", "B", "X", "Y", "LB", "RB",
];

/// Required exact button count for a console controller PIN.
pub const PIN_LENGTH: usize = 4;

/// Maximum consecutive failed attempts before temporary lockout.
pub const MAX_FAILED_ATTEMPTS: u32 = 5;

/// Temporary lockout window in seconds.
pub const LOCKOUT_SECONDS: u64 = 60;

/// Stored per-UID PIN record persisted to `/etc/atrium/pins/<uid>.hash`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PinRecord {
    pub uid: u32,
    pub hash: String,
    pub failed_attempts: u32,
    pub locked_until_unix: u64,
}

/// Validates and normalizes a dash- or space-separated 4-button PIN string (e.g. `"A-B-X-Y"`).
pub fn normalize_pin(raw: &str) -> Result<String, AtriumError> {
    let tokens: Vec<String> = raw
        .split(['-', ' ', ',', ':'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_uppercase)
        .collect();

    if tokens.len() != PIN_LENGTH {
        return Err(AtriumError::InvalidPinLength(tokens.len()));
    }

    for token in &tokens {
        if !VALID_TOKENS.contains(&token.as_str()) {
            return Err(AtriumError::InvalidPinToken(token.clone()));
        }
    }

    Ok(tokens.join("-"))
}

/// Manages Argon2id-hashed controller PIN records under a configurable root directory.
#[derive(Debug, Clone)]
pub struct PinStore {
    root: PathBuf,
}

impl Default for PinStore {
    fn default() -> Self {
        Self::new(PINS_DIR)
    }
}

impl PinStore {
    #[must_use]
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    #[must_use]
    pub fn record_path(&self, uid: u32) -> PathBuf {
        self.root.join(format!("{uid}.hash"))
    }

    /// Hashes and stores a new 4-button PIN for `uid`.
    pub fn enroll(&self, uid: u32, raw_pin: &str) -> Result<(), AtriumError> {
        let normalized = normalize_pin(raw_pin)?;
        let salt = SaltString::generate(&mut OsRng);
        let hash = Argon2::default()
            .hash_password(normalized.as_bytes(), &salt)
            .map_err(|e| AtriumError::System(format!("argon2 hash failed: {e}")))?
            .to_string();

        fs::create_dir_all(&self.root)
            .map_err(|e| AtriumError::System(format!("failed to create pins dir: {e}")))?;

        let record = PinRecord {
            uid,
            hash,
            failed_attempts: 0,
            locked_until_unix: 0,
        };
        let path = self.record_path(uid);
        write_record(&path, &record)
    }

    /// Verifies a candidate 4-button PIN against the stored Argon2id hash with lockout tracking.
    pub fn verify(&self, uid: u32, candidate_pin: &str) -> Result<bool, AtriumError> {
        self.verify_at(uid, candidate_pin, now_unix())
    }

    /// Deterministic clock variant used by unit tests and PAM auth.
    pub fn verify_at(
        &self,
        uid: u32,
        candidate_pin: &str,
        now_secs: u64,
    ) -> Result<bool, AtriumError> {
        let normalized = normalize_pin(candidate_pin)?;
        let path = self.record_path(uid);
        let mut record = read_record(&path)?;

        if record.locked_until_unix > now_secs {
            return Err(AtriumError::Unauthorized {
                uid,
                reason: format!(
                    "PIN locked for {} more seconds",
                    record.locked_until_unix.saturating_sub(now_secs)
                ),
            });
        }

        let parsed = PasswordHash::new(&record.hash)
            .map_err(|e| AtriumError::System(format!("corrupt PIN hash: {e}")))?;

        let matched = Argon2::default()
            .verify_password(normalized.as_bytes(), &parsed)
            .is_ok();

        if matched {
            record.failed_attempts = 0;
            record.locked_until_unix = 0;
        } else {
            record.failed_attempts = record.failed_attempts.saturating_add(1);
            if record.failed_attempts >= MAX_FAILED_ATTEMPTS {
                record.locked_until_unix = now_secs.saturating_add(LOCKOUT_SECONDS);
                record.failed_attempts = 0;
            }
        }
        write_record(&path, &record)?;
        Ok(matched)
    }
}

fn read_record(path: &Path) -> Result<PinRecord, AtriumError> {
    let raw = fs::read_to_string(path)
        .map_err(|e| AtriumError::NotFound(format!("PIN record {}: {e}", path.display())))?;
    serde_json::from_str(&raw)
        .map_err(|e| AtriumError::System(format!("invalid PIN record JSON: {e}")))
}

fn write_record(path: &Path, record: &PinRecord) -> Result<(), AtriumError> {
    let payload = serde_json::to_vec_pretty(record)
        .map_err(|e| AtriumError::System(format!("failed to serialize PIN record: {e}")))?;
    fs::write(path, payload)
        .map_err(|e| AtriumError::System(format!("failed to write PIN record: {e}")))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

// --- Minimal Linux-PAM C ABI surface ---

const PAM_SUCCESS: c_int = 0;
const PAM_AUTH_ERR: c_int = 7;
const PAM_USER_UNKNOWN: c_int = 10;
const PAM_AUTHTOK: c_int = 6;
const PAM_USER: c_int = 2;

unsafe extern "C" {
    fn pam_get_item(pamh: *const c_void, item_type: c_int, item: *mut *const c_void) -> c_int;
}

fn lookup_uid(username: &str) -> Option<u32> {
    let c_name = std::ffi::CString::new(username).ok()?;
    // SAFETY: `getpwnam` is called with a valid NUL-terminated string; pointer is checked before read.
    let pw = unsafe { libc::getpwnam(c_name.as_ptr()) };
    if pw.is_null() {
        return None;
    }
    // SAFETY: `pw` is non-null and points to a valid `passwd` struct returned by libc.
    Some(unsafe { (*pw).pw_uid })
}

/// PAM authentication entry point verifying a 4-button controller PIN token.
///
/// # Safety
/// Must only be invoked by Linux-PAM with a valid `pam_handle_t` pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pam_sm_authenticate(
    pamh: *mut c_void,
    _flags: c_int,
    _argc: c_int,
    _argv: *const *const c_char,
) -> c_int {
    if pamh.is_null() {
        return PAM_AUTH_ERR;
    }
    let mut user_ptr: *const c_void = std::ptr::null();
    // SAFETY: `pamh` is validated non-null and `user_ptr` is a valid stack pointer.
    if unsafe { pam_get_item(pamh, PAM_USER, &mut user_ptr) } != PAM_SUCCESS || user_ptr.is_null() {
        return PAM_USER_UNKNOWN;
    }
    // SAFETY: Linux-PAM guarantees `PAM_USER` is a NUL-terminated C string.
    let Ok(username) = unsafe { CStr::from_ptr(user_ptr.cast::<c_char>()) }.to_str() else {
        return PAM_USER_UNKNOWN;
    };
    let Some(uid) = lookup_uid(username) else {
        return PAM_USER_UNKNOWN;
    };

    let mut tok_ptr: *const c_void = std::ptr::null();
    // SAFETY: `pamh` is validated non-null and `tok_ptr` is a valid stack pointer.
    if unsafe { pam_get_item(pamh, PAM_AUTHTOK, &mut tok_ptr) } != PAM_SUCCESS || tok_ptr.is_null()
    {
        return PAM_AUTH_ERR;
    }
    // SAFETY: Linux-PAM guarantees `PAM_AUTHTOK` is a NUL-terminated C string.
    let Ok(pin) = unsafe { CStr::from_ptr(tok_ptr.cast::<c_char>()) }.to_str() else {
        return PAM_AUTH_ERR;
    };

    match PinStore::default().verify(uid, pin) {
        Ok(true) => PAM_SUCCESS,
        _ => PAM_AUTH_ERR,
    }
}

/// PAM credential stub (no additional credentials issued).
///
/// # Safety
/// Must only be invoked by Linux-PAM.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pam_sm_setcred(
    _pamh: *mut c_void,
    _flags: c_int,
    _argc: c_int,
    _argv: *const *const c_char,
) -> c_int {
    PAM_SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "atrium-pin-test-{tag}-{}-{}",
            std::process::id(),
            now_unix()
        ));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn normalizes_valid_pins_and_rejects_bad_input() {
        assert_eq!(normalize_pin("a b x y"), Ok("A-B-X-Y".to_string()));
        assert_eq!(
            normalize_pin("up-down-lb-rb"),
            Ok("UP-DOWN-LB-RB".to_string())
        );
        assert!(matches!(
            normalize_pin("A-B-X"),
            Err(AtriumError::InvalidPinLength(3))
        ));
        assert!(matches!(
            normalize_pin("A-B-X-START"),
            Err(AtriumError::InvalidPinToken(_))
        ));
    }

    #[test]
    fn enroll_verify_and_lockout_work() {
        let dir = temp_dir("lockout");
        let store = PinStore::new(&dir);
        assert!(store.enroll(1000, "UP-DOWN-A-B").is_ok());
        assert_eq!(store.verify_at(1000, "up down a b", 100), Ok(true));
        assert_eq!(store.verify_at(1000, "A-A-A-A", 101), Ok(false));

        for t in 102..106 {
            assert_eq!(store.verify_at(1000, "X-Y-X-Y", t), Ok(false));
        }
        assert!(matches!(
            store.verify_at(1000, "UP-DOWN-A-B", 110),
            Err(AtriumError::Unauthorized { uid: 1000, .. })
        ));
        // Lockout expires after LOCKOUT_SECONDS.
        assert_eq!(store.verify_at(1000, "UP-DOWN-A-B", 170), Ok(true));
        let _ = fs::remove_dir_all(&dir);
    }
}
