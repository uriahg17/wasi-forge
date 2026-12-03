# ADR 0005: Authentication and Sessions

- **Status:** Accepted (Phase 1)

## Context
Mailflare authenticates web users via an `ep_session` cookie (opaque token, SHA-256 hashed in the `sessions` table, 30-day TTL) and mobile/API callers via Bearer tokens. Passwords use `bcrypt` (`$2a$`/`$2b$`), passwordless users carry the `!passkey-only` sentinel, and password/MFA changes revoke all active sessions. `wasi-auth` assumes PostgreSQL + trusted native ingress and cannot be adopted unchanged on Workers + D1.

## Decision
Provide a runtime-neutral `wasi_forge::auth` module with:
1. **`SessionStore` trait** backed by `wasi_forge::db::Database`:
   - Generates cryptographically random opaque session tokens (`getrandom`).
   - Stores only the SHA-256 hex digest (`sha2`) in the database; verifies with constant-time comparison (`subtle`).
   - Enforces configurable TTL (default 30 days) and supports single-session logout and bulk `revoke_all_for_user(user_id)`.
2. **Cookie & Bearer extraction:**
   - Parses `ep_session` via the `cookie` crate (`HttpOnly`, `SameSite=Lax`, `Secure` when HTTPS) or `Authorization: Bearer <token>`.
   - Attaches `VerifiedSession { user_id, session_id, expires_at }` to `http::Extensions` and Leptos reactive context.
3. **Password hashing (`wasi_forge::auth::password`):**
   - Pure-Rust `bcrypt` (verified on both Wasm targets, ~72 KiB raw / ~29 KiB gz) for drop-in compatibility with existing Mailflare hashes.
   - Rejects `!passkey-only` (and any non-bcrypt sentinel) before attempting verification.
4. **CSRF / Origin protection:** Built-in middleware verifies `Origin` / `Referer` against allowed app origin(s) on all state-changing cookie-authenticated requests.

## Consequences
- Full parity with Mailflare's session security model without PostgreSQL or external auth-service dependencies.
- MFA (TOTP via `totp-rs`, Passkeys, device keys) layers cleanly onto `VerifiedSession` in Milestone G.
