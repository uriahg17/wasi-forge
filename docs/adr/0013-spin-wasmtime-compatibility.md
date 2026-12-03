# ADR 0013: Spin and Wasmtime Compatibility

- **Status:** Accepted (Phase 1)

## Context
While Cloudflare Workers (`wasm32-unknown-unknown`) is the first deployment target, `wasi-forge` must remain a runtime-neutral WebAssembly framework portable to Spin and Wasmtime (`wasm32-wasip2` / WASI 0.3). `leptos_wasi` (`COMPATIBILITY.md`, `SPIN_COMPATIBILITY.md`) documents that Spin 4.2.5+ and Wasmtime 50.0.0+ support the WASI 0.2/0.3 lanes, whereas older Spin 4.0.2 rejects final WASI 0.3 interfaces.

## Current status
The `wasip2` feature is a placeholder. The WASI HTTP entry point, Spin SQLite adapter, Spin variables configuration, and `spin.toml` are not implemented yet.

## Decision
1. **Maintain `wasm32-wasip2` as a first-class CI compile lane from Milestone A:**
   - `wasi-forge` core and `wasi-mailer` domain crates must compile cleanly for `wasm32-wasip2` on every PR.
   - Any future `wasip2` adapter implementation will remain feature-gated and be tested against the supported Spin and Wasmtime versions.
2. **Portable service mapping on Spin/Wasmtime:**
   - HTTP: WASI HTTP incoming handler (`wasip2` / `wasip3`).
   - Database: `spin_sdk::sqlite` (Milestone A/B compatibility adapter) implementing `wasi_forge::db::Database`.
   - Object storage & mail: WASI HTTP outbound (`wasi:http/outgoing-handler`) -> S3/B2 SigV4 and HTTP mail providers (Resend/SESv2) or local filesystem in native `serve`.
   - Configuration: WASI environment / Spin variables implementing `wasi_forge::config::ConfigProvider`.
3. **Strict boundary rule:** Zero `worker`, `wasm_bindgen`, `js_sys`, or `web_sys` imports in `wasi-forge` core or `wasi-mailer` server domain modules.

## Consequences
- `wasi-mailer` never gets accidentally locked into Cloudflare Workers APIs.
- Users can deploy `wasi-forge` apps to Cloudflare Workers, Spin 4.2.5+, Wasmtime 50.0.0+, or native Linux/macOS binaries from the same codebase.
