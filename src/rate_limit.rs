//! Runtime-neutral rate limiting (`RateLimiter`, `MemoryRateLimiter`).

use std::collections::HashMap;
use std::sync::Mutex;

use crate::error::{ForgeError, Result};

/// Outcome of a rate-limit check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RateLimitDecision {
    /// Whether the request is permitted.
    pub allowed: bool,
    /// Remaining requests in the current window.
    pub remaining: u32,
    /// Seconds until the current window resets.
    pub reset_after_secs: u64,
}

/// Runtime-neutral rate limiter abstraction.
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
pub trait RateLimiter: Send + Sync {
    /// Checks and consumes 1 token for `key` within `window_secs`, enforcing at most `limit` hits.
    async fn check(
        &self,
        key: &str,
        limit: u32,
        window_secs: u64,
        now_unix: i64,
    ) -> Result<RateLimitDecision>;
}

/// Enforces a rate limit, returning [`ForgeError::TooManyRequests`] when exceeded.
pub async fn enforce_rate_limit(
    limiter: &dyn RateLimiter,
    key: &str,
    limit: u32,
    window_secs: u64,
    now_unix: i64,
) -> Result<RateLimitDecision> {
    let decision = limiter.check(key, limit, window_secs, now_unix).await?;
    if !decision.allowed {
        return Err(ForgeError::TooManyRequests {
            retry_after_secs: decision.reset_after_secs.max(1),
        });
    }
    Ok(decision)
}

#[derive(Debug, Clone, Copy)]
struct WindowState {
    window_start: i64,
    count: u32,
}

/// In-process fixed-window rate limiter for native development and tests.
#[derive(Debug, Default)]
pub struct MemoryRateLimiter {
    windows: Mutex<HashMap<String, WindowState>>,
}

impl MemoryRateLimiter {
    /// Creates an empty [`MemoryRateLimiter`].
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
impl RateLimiter for MemoryRateLimiter {
    async fn check(
        &self,
        key: &str,
        limit: u32,
        window_secs: u64,
        now_unix: i64,
    ) -> Result<RateLimitDecision> {
        let window_i64 = i64::try_from(window_secs.max(1)).unwrap_or(60);
        let mut guard = self
            .windows
            .lock()
            .map_err(|_| ForgeError::Internal("rate limiter lock poisoned".to_owned()))?;

        let entry = guard.entry(key.to_owned()).or_insert(WindowState {
            window_start: now_unix,
            count: 0,
        });

        if now_unix.saturating_sub(entry.window_start) >= window_i64 {
            entry.window_start = now_unix;
            entry.count = 0;
        }

        let elapsed = now_unix.saturating_sub(entry.window_start).max(0);
        let reset_after_secs = u64::try_from((window_i64 - elapsed).max(0)).unwrap_or(1);

        if entry.count >= limit {
            return Ok(RateLimitDecision {
                allowed: false,
                remaining: 0,
                reset_after_secs,
            });
        }

        entry.count = entry.count.saturating_add(1);
        Ok(RateLimitDecision {
            allowed: true,
            remaining: limit.saturating_sub(entry.count),
            reset_after_secs,
        })
    }
}
