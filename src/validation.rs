//! Lightweight domain validation trait and email-address helpers.

use std::str::FromStr;

use email_address::EmailAddress;

use crate::error::{ForgeError, Result, ValidationErrors};

/// Domain input validation trait producing `422 Unprocessable Entity` on failure.
pub trait Validate {
    /// Validates `self`, returning `Err(ForgeError::Validation(_))` if any field is invalid.
    fn validate(&self) -> Result<()>;
}

/// Validates a single email address string using RFC 5322 syntax rules.
#[must_use]
pub fn is_valid_email(addr: &str) -> bool {
    let trimmed = addr.trim();
    !trimmed.is_empty() && EmailAddress::from_str(trimmed).is_ok()
}

/// Converts a [`ValidationErrors`] into `Ok(())` when empty or `Err(ForgeError::Validation)` otherwise.
pub fn finish_validation(errors: ValidationErrors) -> Result<()> {
    if errors.is_empty() {
        Ok(())
    } else {
        Err(ForgeError::Validation(errors))
    }
}
