# ADR 0002: Core and Runtime Adapter Boundary

- **Status:** Accepted (Phase 1)

## Context
`wasi-mailer` targets Cloudflare Workers first (`wasm32-unknown-unknown`), must stay portable to Spin/Wasmtime (`wasm32-wasip2`), and needs a fast native dev/test runtime (`x86_64`/`aarch64`). Mixing `worker::Env` or `tokio::net` types into application code breaks portability and forces slow `wrangler` loops for unit tests.

## Decision
Structure `wasi-forge` with a **runtime-neutral pure-Rust core** and **feature-gated runtime adapters**:
- **Core (`wasi-forge`):** Depends only on `http`, `bytes`, `futures`, `serde`, `thiserror`, `leptos`, `routefinder`, and pure-Rust crypto/parsing crates. Exposes traits: `Database`, `ObjectStore`, `MailTransport`, `ConfigProvider`, `SessionStore`, `Authorizer`, and (in later milestones) `QueueProducer`, `QueueConsumer`, `RateLimiter`, `Cache`, `RealtimeNotifier`.
- **Single-threaded Wasm compatibility:** Core async traits do **not** require `Send` on `wasm32` targets (using `#[async_trait::async_trait(?Send)]` or RPITIT with target-conditional `Send` bounds), informed by `leptos_wasi` as a design reference, so `!Send` `worker` / JS promises work without `SendWrapper` hacks.
- **Adapters (feature-gated):**
  - `workers`: Cloudflare Workers (`worker` 0.9.0).
  - `wasip2` / `wasip3`: WASI HTTP + Spin SQLite/variables.
  - `serve`: Native HTTP server + `rusqlite` + local filesystem `ObjectStore` + in-process queues/mail.

## Consequences
- `wasi-mailer` domain logic compiles and runs identically on native `cargo test`, native dev server, Cloudflare Workers, and Spin/Wasmtime.
- Adding a new runtime adapter requires implementing only the small trait set — zero changes to application handlers.
