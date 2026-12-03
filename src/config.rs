//! Runtime-neutral configuration and redacted secret handling.

use std::collections::BTreeMap;
use std::fmt;

use zeroize::Zeroizing;

use crate::error::{ForgeError, Result};

/// Wrapper for secret strings that zeroizes memory on drop and redacts `Debug`.
#[derive(Clone, PartialEq, Eq)]
pub struct SecretString(Zeroizing<String>);

impl SecretString {
    /// Creates a new [`SecretString`].
    #[must_use]
    pub fn new(value: impl Into<String>) -> Self {
        Self(Zeroizing::new(value.into()))
    }

    /// Exposes the underlying secret value intentionally.
    #[must_use]
    pub fn expose(&self) -> &str {
        self.0.as_str()
    }
}

impl fmt::Debug for SecretString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SecretString([REDACTED])")
    }
}

/// Runtime-neutral provider for environment variables and secrets.
pub trait ConfigProvider: Send + Sync {
    /// Reads an optional non-secret configuration variable.
    fn var(&self, key: &str) -> Result<Option<String>>;

    /// Reads an optional secret configuration value.
    fn secret(&self, key: &str) -> Result<Option<SecretString>> {
        Ok(self.var(key)?.map(SecretString::new))
    }

    /// Reads a required non-secret variable or fails with [`ForgeError::Internal`].
    fn require_var(&self, key: &str) -> Result<String> {
        self.var(key)?
            .ok_or_else(|| ForgeError::Internal(format!("missing required config var `{key}`")))
    }

    /// Reads a required secret or fails with [`ForgeError::Internal`].
    fn require_secret(&self, key: &str) -> Result<SecretString> {
        self.secret(key)?
            .ok_or_else(|| ForgeError::Internal(format!("missing required secret `{key}`")))
    }
}

/// In-memory configuration map for tests and local fixtures.
#[derive(Debug, Clone, Default)]
pub struct MapConfig {
    vars: BTreeMap<String, String>,
    secrets: BTreeMap<String, SecretString>,
}

impl MapConfig {
    /// Creates an empty [`MapConfig`].
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts a non-secret variable.
    #[must_use]
    pub fn with_var(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.vars.insert(key.into(), value.into());
        self
    }

    /// Inserts a secret value.
    #[must_use]
    pub fn with_secret(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.secrets
            .insert(key.into(), SecretString::new(value.into()));
        self
    }
}

impl ConfigProvider for MapConfig {
    fn var(&self, key: &str) -> Result<Option<String>> {
        Ok(self.vars.get(key).cloned())
    }

    fn secret(&self, key: &str) -> Result<Option<SecretString>> {
        Ok(self.secrets.get(key).cloned())
    }
}

/// Native process environment configuration provider.
#[derive(Debug, Default, Clone, Copy)]
pub struct EnvConfig;

impl ConfigProvider for EnvConfig {
    fn var(&self, key: &str) -> Result<Option<String>> {
        match std::env::var(key) {
            Ok(v) => Ok(Some(v)),
            Err(std::env::VarError::NotPresent) => Ok(None),
            Err(err) => Err(ForgeError::Internal(format!(
                "env var `{key}` error: {err}"
            ))),
        }
    }
}
