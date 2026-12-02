# ADR 0013: Spin and Wasmtime Compatibility

- **Status:** Accepted (Phase 1)

## Context
While Cloudflare Workers (`wasm32-unknown-unknown`) is the first deployment target, `raz` must remain a runtime-neutral WebAssembly framework portable to Spin and Wasmtime (`wasm32-wasip2` / WASI 0.3). `leptos_wasi` (`COMPATIBILITY.md`, `SPIN_COMPATIBILITY.md`) documents that Spin 4.2.5+ and Wasmtime 50.0.0+ support the WASI 0.2/0.3 lanes, whereas older Spin 4.0.2 rejects final WASI 0.3 interfaces.

## Decision
1. **Maintain `wasm32-wasip2` as a first-class CI compile lane from Milestone A:**
   - `raz` core and `mailwasi` domain crates must compile cleanly for `wasm32-wasip2` on every PR.
   - `wasip2` (and `wasip3` where supported) adapter code absorbed from `leptos_wasi` stays feature-gated behind `feature = "wasip2"` / `feature = "wasip3"` and tested against Spin 4.2.5+ and Wasmtime 50.0.0+.
2. **Portable service mapping on Spin/Wasmtime:**
   - HTTP: WASI HTTP incoming handler (`wasip2` / `wasip3`).
   - Database: `spin_sdk::sqlite` (Milestone A/B compatibility adapter) implementing `raz::db::Database`.
   - Object storage & mail: WASI HTTP outbound (`wasi:http/outgoing-handler`) -> S3/B2 SigV4 and HTTP mail providers (Resend/SESv2) or local filesystem in native `serve`.
   - Configuration: WASI environment / Spin variables implementing `raz::config::ConfigProvider`.
3. **Strict boundary rule:** Zero `worker`, `wasm_bindgen`, `js_sys`, or `web_sys` imports in `raz` core or `mailwasi` server domain modules.

## Consequences
- `mailwasi` never gets accidentally locked into Cloudflare Workers APIs.
- Users can deploy `raz` apps to Cloudflare Workers, Spin 4.2.5+, Wasmtime 50.0.0+, or native Linux/macOS binaries from the same codebase.
