# ADR 0003: WebAssembly Targets and Build Discipline

- **Status:** Accepted (Phase 1)

## Context
Cloudflare Workers executes `wasm32-unknown-unknown` modules via `wasm-bindgen` (`worker-build`), browser hydration also compiles to `wasm32-unknown-unknown`, and Spin/Wasmtime executes WASI Components on `wasm32-wasip2` (and WASI 0.3). `getrandom` 0.2/0.3/0.4 requires explicit JS entropy configuration on `wasm32-unknown-unknown`.

## Decision
1. **Supported targets from Milestone A:**
   - `wasm32-unknown-unknown` — primary deployment target (Cloudflare Workers SSR + browser hydration).
   - `wasm32-wasip2` — continuous compatibility lane (verified in CI on every commit).
   - Native host (`x86_64-unknown-linux-gnu` / `aarch64`) — `cargo test`, `TestApp`, and local dev server.
2. **Entropy (`getrandom`) configuration:** Provide `.cargo/config.toml` setting `rustflags = ['--cfg', 'getrandom_backend="wasm_js"']` for `wasm32-unknown-unknown` and enable `wasm_js`/`js` features under target-gated dependencies.
3. **Lint & safety bar (informed by the `leptos_wasi` design reference):**
   - `unsafe_code = "forbid"` in `wasi-forge` core (any `wasm-bindgen` FFI isolated to the `workers` adapter).
   - `clippy::unwrap_used = "deny"`, `clippy::expect_used = "deny"`, `clippy::panic = "deny"` in non-test code.
   - `missing_docs = "deny"` on public APIs.
4. **Release profile (`wasm-release`):** `opt-level = "z"`, `lto = true`, `codegen-units = 1`, `panic = "abort"`.

## Consequences
- Every new dependency must compile for both `wasm32-unknown-unknown` and `wasm32-wasip2` before entering `wasi-forge` core (verified by Track D).
- Binary size stays bounded (~5–7 MiB projected for first-slice `wasi-mailer` vs 64 MiB Cloudflare limit).
