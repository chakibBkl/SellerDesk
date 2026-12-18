use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{OptionalExtension, Transaction};
use serde::Serialize;

use crate::{database::Database, error::AppError};

const PBKDF2_ITERATIONS: u32 = 310_000;
const SALT_LENGTH: usize = 16;
const HASH_LENGTH: usize = 32;
const MAX_FAILED_ATTEMPTS: i64 = 5;
const LOCK_SECONDS: i64 = 30;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ManagementSecurityStatus {
    pub pin_configured: bool,
    pub lock_seconds_remaining: i64,
    pub idle_timeout_seconds: u64,
}

pub struct ManagementSecurityService;

impl ManagementSecurityService {
    pub fn status(database: &Database) -> Result<ManagementSecurityStatus, AppError> {
        let row: Option<Option<i64>> = database
            .connection
            .query_row(
                "SELECT locked_until_epoch FROM management_security WHERE id = 1",
                [],
                |row| row.get(0),
            )
            .optional()?;
        let now = unix_seconds()?;
        Ok(ManagementSecurityStatus {
            pin_configured: row.is_some(),
            lock_seconds_remaining: row.flatten().map(|until| (until - now).max(0)).unwrap_or(0),
            idle_timeout_seconds: 15 * 60,
        })
    }

    pub fn configure_initial_pin(database: &mut Database, pin: &str) -> Result<(), AppError> {
        validate_pin(pin)?;
        let salt = random_bytes::<SALT_LENGTH>()?;
        let hash = derive_pin(pin, &salt, PBKDF2_ITERATIONS)?;
        database.transaction(|tx| {
            let configured: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM management_security WHERE id = 1)",
                [],
                |row| row.get(0),
            )?;
            if configured {
                return Err(AppError::validation("The management PIN is already configured."));
            }
            tx.execute(
                "INSERT INTO management_security (id, pin_salt, pin_hash, pin_iterations, failed_attempts)
                 VALUES (1, ?1, ?2, ?3, 0)",
                rusqlite::params![salt.as_slice(), hash.as_slice(), PBKDF2_ITERATIONS],
            )?;
            insert_management_audit(
                tx,
                "configure_management_pin",
                "management_security",
                Some(1),
                None,
                Some(serde_json::json!({"pinConfigured": true})),
                None,
            )?;
            Ok(())
        })
    }

    pub fn verify_pin(database: &mut Database, pin: &str) -> Result<(), AppError> {
        let now = unix_seconds()?;
        let stored: Option<(Vec<u8>, Vec<u8>, u32, i64, Option<i64>)> = database
            .connection
            .query_row(
                "SELECT pin_salt, pin_hash, pin_iterations, failed_attempts, locked_until_epoch
                 FROM management_security WHERE id = 1",
                [],
                |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get(4)?,
                    ))
                },
            )
            .optional()?;
        let Some((salt, expected, iterations, attempts, locked_until)) = stored else {
            return Err(AppError::validation("Configure the management PIN first."));
        };
        if locked_until.is_some_and(|until| until > now) {
            return Err(AppError::validation(
                "Too many incorrect PIN attempts. Try again later.",
            ));
        }
        let actual = derive_pin(pin, &salt, iterations)?;
        if constant_time_equal(&actual, &expected) {
            database.connection.execute(
                "UPDATE management_security SET failed_attempts = 0, locked_until_epoch = NULL WHERE id = 1",
                [],
            )?;
            return Ok(());
        }

        let next_attempts = attempts.saturating_add(1);
        let lock_until =
            (next_attempts >= MAX_FAILED_ATTEMPTS).then_some(now.saturating_add(LOCK_SECONDS));
        database.connection.execute(
            "UPDATE management_security SET failed_attempts = ?1, locked_until_epoch = ?2 WHERE id = 1",
            rusqlite::params![next_attempts, lock_until],
        )?;
        Err(AppError::validation("The management PIN is incorrect."))
    }

    pub fn change_pin(
        database: &mut Database,
        current_pin: &str,
        new_pin: &str,
    ) -> Result<(), AppError> {
        validate_pin(new_pin)?;
        Self::verify_pin(database, current_pin)?;
        let salt = random_bytes::<SALT_LENGTH>()?;
        let hash = derive_pin(new_pin, &salt, PBKDF2_ITERATIONS)?;
        database.transaction(|tx| {
            let before = serde_json::json!({"pinConfigured": true});
            tx.execute(
                "UPDATE management_security SET pin_salt = ?1, pin_hash = ?2,
                   pin_iterations = ?3, failed_attempts = 0, locked_until_epoch = NULL WHERE id = 1",
                rusqlite::params![salt.as_slice(), hash.as_slice(), PBKDF2_ITERATIONS],
            )?;
            insert_management_audit(
                tx,
                "change_management_pin",
                "management_security",
                Some(1),
                Some(before),
                Some(serde_json::json!({"pinConfigured": true})),
                None,
            )?;
            Ok(())
        })
    }
}

pub(crate) fn insert_management_audit(
    tx: &Transaction<'_>,
    action_type: &str,
    entity_type: &str,
    entity_id: Option<i64>,
    before: Option<serde_json::Value>,
    after: Option<serde_json::Value>,
    reason: Option<&str>,
) -> Result<(), AppError> {
    let before = before
        .map(|value| {
            serde_json::to_string(&value)
                .map_err(|error| AppError::invalid_state(error.to_string()))
        })
        .transpose()?;
    let after = after
        .map(|value| {
            serde_json::to_string(&value)
                .map_err(|error| AppError::invalid_state(error.to_string()))
        })
        .transpose()?;
    tx.execute(
        "INSERT INTO management_audit_log
         (action_type, entity_type, entity_id, occurred_at, before_values_json, after_values_json, reason)
         VALUES (?1, ?2, ?3, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), ?4, ?5, ?6)",
        rusqlite::params![action_type, entity_type, entity_id, before, after, reason],
    )?;
    Ok(())
}

fn validate_pin(pin: &str) -> Result<(), AppError> {
    if !(6..=12).contains(&pin.len()) || !pin.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(AppError::validation(
            "The management PIN must contain 6 to 12 digits.",
        ));
    }
    Ok(())
}

fn unix_seconds() -> Result<i64, AppError> {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| AppError::invalid_state("The system clock is invalid."))?
        .as_secs();
    i64::try_from(seconds)
        .map_err(|_| AppError::invalid_state("The system clock is outside range."))
}

#[cfg(windows)]
fn random_bytes<const N: usize>() -> Result<[u8; N], AppError> {
    use std::ffi::c_void;
    #[link(name = "bcrypt")]
    unsafe extern "system" {
        fn BCryptGenRandom(algorithm: *mut c_void, buffer: *mut u8, length: u32, flags: u32)
        -> i32;
    }
    let mut bytes = [0u8; N];
    // BCRYPT_USE_SYSTEM_PREFERRED_RNG = 0x00000002.
    let status = unsafe { BCryptGenRandom(std::ptr::null_mut(), bytes.as_mut_ptr(), N as u32, 2) };
    if status < 0 {
        return Err(AppError::invalid_state("Secure random generation failed."));
    }
    Ok(bytes)
}

#[cfg(not(windows))]
fn random_bytes<const N: usize>() -> Result<[u8; N], AppError> {
    Err(AppError::invalid_state(
        "Management PIN security requires Windows CNG.",
    ))
}

#[cfg(windows)]
fn derive_pin(pin: &str, salt: &[u8], iterations: u32) -> Result<[u8; HASH_LENGTH], AppError> {
    use std::ffi::c_void;
    type AlgorithmHandle = *mut c_void;
    #[link(name = "bcrypt")]
    unsafe extern "system" {
        fn BCryptOpenAlgorithmProvider(
            algorithm: *mut AlgorithmHandle,
            algorithm_id: *const u16,
            implementation: *const u16,
            flags: u32,
        ) -> i32;
        fn BCryptDeriveKeyPBKDF2(
            algorithm: AlgorithmHandle,
            password: *const u8,
            password_length: u32,
            salt: *const u8,
            salt_length: u32,
            iterations: u64,
            derived: *mut u8,
            derived_length: u32,
            flags: u32,
        ) -> i32;
        fn BCryptCloseAlgorithmProvider(algorithm: AlgorithmHandle, flags: u32) -> i32;
    }
    const SHA256: [u16; 7] = [
        b'S' as u16,
        b'H' as u16,
        b'A' as u16,
        b'2' as u16,
        b'5' as u16,
        b'6' as u16,
        0,
    ];
    let mut algorithm: AlgorithmHandle = std::ptr::null_mut();
    let opened = unsafe {
        // PBKDF2 requires the HMAC-capable provider handle.
        BCryptOpenAlgorithmProvider(
            &mut algorithm,
            SHA256.as_ptr(),
            std::ptr::null(),
            0x00000008,
        )
    };
    if opened < 0 {
        return Err(AppError::invalid_state(
            "PIN hashing could not be initialized.",
        ));
    }
    let mut derived = [0u8; HASH_LENGTH];
    let result = unsafe {
        BCryptDeriveKeyPBKDF2(
            algorithm,
            pin.as_ptr(),
            pin.len() as u32,
            salt.as_ptr(),
            salt.len() as u32,
            u64::from(iterations),
            derived.as_mut_ptr(),
            HASH_LENGTH as u32,
            0,
        )
    };
    unsafe { BCryptCloseAlgorithmProvider(algorithm, 0) };
    if result < 0 {
        return Err(AppError::invalid_state("PIN hashing failed."));
    }
    Ok(derived)
}

#[cfg(not(windows))]
fn derive_pin(_pin: &str, _salt: &[u8], _iterations: u32) -> Result<[u8; HASH_LENGTH], AppError> {
    Err(AppError::invalid_state(
        "Management PIN security requires Windows CNG.",
    ))
}

fn constant_time_equal(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    left.iter()
        .zip(right)
        .fold(0u8, |difference, (a, b)| difference | (a ^ b))
        == 0
}

#[cfg(test)]
mod tests {
    use super::{constant_time_equal, validate_pin};

    #[test]
    fn pin_policy_requires_six_to_twelve_digits() {
        assert!(validate_pin("123456").is_ok());
        assert!(validate_pin("12345").is_err());
        assert!(validate_pin("1234567890123").is_err());
        assert!(validate_pin("12345a").is_err());
    }

    #[test]
    fn digest_comparison_checks_all_bytes_and_length() {
        assert!(constant_time_equal(&[1, 2, 3], &[1, 2, 3]));
        assert!(!constant_time_equal(&[1, 2, 3], &[1, 2, 4]));
        assert!(!constant_time_equal(&[1, 2], &[1, 2, 3]));
    }
}
