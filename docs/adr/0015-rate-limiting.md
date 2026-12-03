# ADR 0015: Rate Limiting

- **Status:** Accepted (Milestone D)

## Context
Authentication (`/api/auth/login`) and outbound email (`/api/messages/send`) endpoints must defend against credential stuffing and outbound spam abuse without tying application code to a single runtime.

## Decision
1. Define `wasi_forge::rate_limit::RateLimiter` with `check(key, limit, window_secs, now_unix) -> Result<RateLimitDecision>`.
2. Add `ForgeError::TooManyRequests { retry_after_secs }` mapping to HTTP `429 Too Many Requests` with a `Retry-After` header.
3. Ship `MemoryRateLimiter` (fixed-window counter) for native dev and deterministic tests; Cloudflare Workers Rate Limiting bindings plug into the same trait in production.
