//! Password hashing (`bcrypt`), opaque token generation, and SHA-256 token hashing.

use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

use crate::error::{ForgeError, Result};

/// Sentinel value stored in password columns for passwordless (passkey-only) accounts.
pub const PASSKEY_ONLY_SENTINEL: &str = "!passkey-only";

/// Hashes a plaintext password with `bcrypt` using the given cost factor (recommended: `10`–`12`, or `4` in fast tests).
pub fn hash_password(password: &str, cost: u32) -> Result<String> {
    bcrypt::hash(password, cost)
        .map_err(|e| ForgeError::Internal(format!("password hash failed: {e}")))
}

/// Verifies a plaintext password against a stored `bcrypt` hash.
///
/// Explicitly rejects the [`PASSKEY_ONLY_SENTINEL`] and any non-bcrypt hash format.
pub fn verify_password(password: &str, stored_hash: &str) -> Result<bool> {
    if stored_hash == PASSKEY_ONLY_SENTINEL || !stored_hash.starts_with("$2") {
        return Ok(false);
    }
    bcrypt::verify(password, stored_hash)
        .map_err(|e| ForgeError::Internal(format!("password verify failed: {e}")))
}

/// Generates a cryptographically random opaque token with the given prefix (e.g. `"sess_..."`).
pub fn generate_opaque_token(prefix: &str) -> Result<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|e| ForgeError::Internal(format!("csprng failed: {e}")))?;
    Ok(format!("{prefix}_{}", hex::encode(bytes)))
}

/// Computes the lowercase hex SHA-256 digest of a session or API token.
#[must_use]
pub fn hash_token_sha256(token: &str) -> String {
    let digest = Sha256::digest(token.as_bytes());
    hex::encode(digest)
}

/// Constant-time string comparison for hashed tokens and CSRF tokens.
#[must_use]
pub fn constant_time_eq(a: &str, b: &str) -> bool {
    let a = a.as_bytes();
    let b = b.as_bytes();
    a.len() == b.len() && bool::from(a.ct_eq(b))
}
