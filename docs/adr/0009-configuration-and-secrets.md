# ADR 0009: Configuration and Secrets

- **Status:** Accepted (Phase 1)

## Context
Configuration comes from `worker::Env` (`env.var` / `env.secret`) on Cloudflare Workers, WASI environment / Spin variables on `wasm32-wasip2`, and `std::env` (optionally `.env` locally) on native hosts. Secrets must never be committed or logged.

## Decision
1. **Define `wasi_forge::config::ConfigProvider` trait:**
   - `var(&self, key: &str) -> Result<Option<String>, ConfigError>`
   - `secret(&self, key: &str) -> Result<Option<SecretString>, ConfigError>` (wrapping `zeroize::Zeroizing<String>` with a redacted `Debug` implementation that prints `[REDACTED]`).
   - Typed helper `require_var` / `require_secret` failing fast with explicit missing-key errors at startup/request boundary.
2. **Adapters:**
   - `workers`: wraps `worker::Env::var` and `worker::Env::secret`.
   - `wasip2`: reads WASI env / Spin variables.
   - `serve` (native): reads `std::env::var` (optional `.env` loading gated to native dev only, never compiled into Wasm).
3. **No global static config / `inventory`:** `ConfigProvider` is passed explicitly via request/app context.

## Consequences
- Secrets cannot accidentally leak into `Debug` logs or error envelopes.
- Same config schema works identically across Workers, Spin/Wasmtime, native dev, and `TestApp`.
