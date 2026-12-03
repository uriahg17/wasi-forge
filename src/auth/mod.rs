//! Authentication, opaque database-backed sessions, and cookie/Bearer extraction.

pub mod password;

use cookie::{Cookie, SameSite, time::Duration};

use crate::db::{Database, SqlValue};
use crate::error::Result;
use crate::request::Request;

/// Default session cookie name.
pub const DEFAULT_SESSION_COOKIE: &str = "forge_session";

/// Default session lifetime in seconds (30 days).
pub const DEFAULT_SESSION_TTL_SECS: i64 = 30 * 24 * 60 * 60;

/// Verified authenticated session attached to request extensions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedSession {
    /// Session row ID.
    pub session_id: String,
    /// Authenticated user ID.
    pub user_id: String,
    /// Expiration timestamp (Unix seconds).
    pub expires_at: i64,
}

/// Newly created session containing the raw token (returned once to the client) and metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IssuedSession {
    /// Raw opaque token to place in `Set-Cookie` or Bearer response.
    pub raw_token: String,
    /// Verified session metadata.
    pub session: VerifiedSession,
}

/// Runtime-neutral async session store trait.
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
pub trait SessionStore: Send + Sync {
    /// Creates and persists a new session for `user_id`.
    async fn create(&self, user_id: &str, now_unix: i64, ttl_secs: i64) -> Result<IssuedSession>;

    /// Looks up and validates a raw session token against `now_unix`.
    async fn verify(&self, raw_token: &str, now_unix: i64) -> Result<Option<VerifiedSession>>;

    /// Revokes a single session by raw token.
    async fn revoke_by_token(&self, raw_token: &str) -> Result<()>;

    /// Revokes all active sessions for `user_id` (e.g. on password or MFA change).
    async fn revoke_all_for_user(&self, user_id: &str) -> Result<u64>;
}

/// Database-backed [`SessionStore`] storing SHA-256 hashed tokens in a `sessions` table.
pub struct DbSessionStore<'a> {
    db: &'a dyn Database,
}

impl<'a> DbSessionStore<'a> {
    /// Creates a [`DbSessionStore`] using the given [`Database`].
    #[must_use]
    pub fn new(db: &'a dyn Database) -> Self {
        Self { db }
    }
}

#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
impl SessionStore for DbSessionStore<'_> {
    async fn create(&self, user_id: &str, now_unix: i64, ttl_secs: i64) -> Result<IssuedSession> {
        let session_id = password::generate_opaque_token("sid")?;
        let raw_token = password::generate_opaque_token("sess")?;
        let token_hash = password::hash_token_sha256(&raw_token);
        let expires_at = now_unix.saturating_add(ttl_secs);

        self.db
            .execute(
                "INSERT INTO sessions (id, user_id, token_hash, created_at, expires_at) VALUES (?, ?, ?, ?, ?)",
                &[
                    SqlValue::from(session_id.as_str()),
                    SqlValue::from(user_id),
                    SqlValue::from(token_hash.as_str()),
                    SqlValue::from(now_unix),
                    SqlValue::from(expires_at),
                ],
            )
            .await?;

        Ok(IssuedSession {
            raw_token,
            session: VerifiedSession {
                session_id,
                user_id: user_id.to_owned(),
                expires_at,
            },
        })
    }

    async fn verify(&self, raw_token: &str, now_unix: i64) -> Result<Option<VerifiedSession>> {
        if raw_token.is_empty() {
            return Ok(None);
        }
        let token_hash = password::hash_token_sha256(raw_token);
        let Some(row) = self
            .db
            .query_one(
                "SELECT id, user_id, expires_at FROM sessions WHERE token_hash = ? AND expires_at > ?",
                &[SqlValue::from(token_hash.as_str()), SqlValue::from(now_unix)],
            )
            .await?
        else {
            return Ok(None);
        };

        Ok(Some(VerifiedSession {
            session_id: row.text("id")?,
            user_id: row.text("user_id")?,
            expires_at: row.i64("expires_at")?,
        }))
    }

    async fn revoke_by_token(&self, raw_token: &str) -> Result<()> {
        let token_hash = password::hash_token_sha256(raw_token);
        self.db
            .execute(
                "DELETE FROM sessions WHERE token_hash = ?",
                &[SqlValue::from(token_hash.as_str())],
            )
            .await?;
        Ok(())
    }

    async fn revoke_all_for_user(&self, user_id: &str) -> Result<u64> {
        self.db
            .execute(
                "DELETE FROM sessions WHERE user_id = ?",
                &[SqlValue::from(user_id)],
            )
            .await
    }
}

/// Extracts a session token from `Authorization: Bearer` first, falling back to `cookie_name`.
#[must_use]
pub fn extract_session_token(req: &Request, cookie_name: &str) -> Option<String> {
    if let Some(bearer) = req.bearer_token() {
        return Some(bearer.to_owned());
    }
    req.cookie(cookie_name)
}

/// Formats a `Set-Cookie` header value for an active session.
#[must_use]
pub fn build_session_cookie(
    cookie_name: &str,
    raw_token: &str,
    ttl_secs: i64,
    secure: bool,
) -> String {
    let mut c = Cookie::build((cookie_name.to_owned(), raw_token.to_owned()))
        .path("/")
        .http_only(true)
        .same_site(SameSite::Lax)
        .max_age(Duration::seconds(ttl_secs));
    if secure {
        c = c.secure(true);
    }
    c.build().encoded().to_string()
}

/// Formats a `Set-Cookie` header value that immediately clears the session cookie.
#[must_use]
pub fn clear_session_cookie(cookie_name: &str, secure: bool) -> String {
    let mut c = Cookie::build((cookie_name.to_owned(), String::new()))
        .path("/")
        .http_only(true)
        .same_site(SameSite::Lax)
        .max_age(Duration::seconds(0));
    if secure {
        c = c.secure(true);
    }
    c.build().encoded().to_string()
}
