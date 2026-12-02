# `leptos_wasi` Gap Analysis

- **Reference repositories & pinned commits:**
  - `codeitlikemiley/leptos_wasi` (`fix/review-findings` @ `546cf34cade0f483815c3442f6b48d4d2e4e9ed3`) — MIT, crate `leptos-wasi-runtime` 0.5.5, library `leptos_wasi`. *(Note: 1+ commits ahead of `eda684c` mentioned in the prompt; HEAD is `546cf34`: "serve: harden the shutdown test per devin-review".)*
  - `codeitlikemiley/wasi-auth` (`main` @ `31aef996f196e54d0ff5d584dfd4add4340850c1`) — MIT OR Apache-2.0.
  - `codeitlikemiley/wasi-http-middleware` (`main` @ `61b41995812220c69c4a10530efb0cd5f7522840`) — MIT OR Apache-2.0.

---

## 1. Current `leptos_wasi` Architecture and Module Boundaries

`leptos_wasi` is a focused, ~10k-line Leptos 0.8 SSR + server-function integration crate (`edition = "2024"`, `rust-version = "1.94.0"`, toolchain `1.99.0`, `unsafe_code = "forbid"`, `missing_docs = "deny"`, `unwrap_used = "deny"`, `panic = "deny"`).

### Module layout (`src/`)
- **`src/lib.rs`**: Feature-gated top-level modules (`wasip2`, `wasip3`, `workers`, `aws`, `serve`, `edge`, `tracing`, `islands-router`). Enforces `compile_error!` if none of the 6 runtime features is enabled (`src/lib.rs:8-18`).
- **`src/handler/`**:
  - `core.rs`: `HandlerCore` (internal, `pub(super)`) holds the collected `http::Request<Bytes>`, a `Selection` enum (`Unclaimed`, `NotFound`, `Preset`, `ServerFn`), `Arc<routefinder::Router<RouteListing>>`, and `HandlerConfig`.
  - `ingest.rs` & `policy.rs`: Request body ingestion with `DEFAULT_MAX_REQUEST_BODY_SIZE` (16 MiB), RFC 9110 `Content-Length` validation (400 on conflict, 413 on overflow), and optional whole-body read timeout (`with_request_body_timeout_ns` -> 408).
  - `routes.rs` & `render.rs`: Lazy SSR route discovery (skipped on server-fn/static/preset hits, saving ~183 us per `PRODUCTION.md:68-76`), Leptos `InOrder` / `OutOfOrder` / `Async` / `Islands` streaming rendering, per-request CSP nonce generation.
  - `server_fns.rs` & `builder.rs`: Typed `server_fn` registration (`with_server_fn::<T>()`), `ServerFn::middlewares()` execution, form POST redirect sanitization (`apply_server_fn_redirect`, `sanitize_referrer`).
  - `trace.rs` & `instant.rs`: Optional `tracing` span instrumentation using `web-time::Instant` on `wasm32-unknown-unknown` and `std::time::Instant` elsewhere.
  - Thin runtime handlers: `wasip2.rs`, `wasip3.rs`, `workers.rs` (130 lines), `serve.rs`, `aws.rs`, `edge.rs`.
- **`src/executor/`**: Single-threaded/Wasm-safe async executors and `any_spawner` initialization for each runtime (`p2.rs`, `p3.rs`, `workers.rs`, `serve.rs`, `tokio_spawner.rs`, `aws.rs`, `edge.rs`).
- **`src/static_files.rs`**: Strict static path normalization (single percent-decode, rejects traversal/encoded separators/NUL/absolute paths, GET/HEAD only, `nosniff`, conditional `ETag`/`If-Modified-Since` via `StaticRequest`).
- **`src/response.rs`, `src/request.rs`, `src/integration.rs`, `src/serve.rs`, `src/utils.rs`**: `Body` (`http_body::Body<Data = Bytes>`), `ResponseOptions`, `ResponseParts`, WASI P2 request conversion, native hyper/tokio server harness (`serve::run`).

### What Each Target Adapter Does and Assumes

| Adapter | Feature | Target | What it does | Key assumptions / limits |
|---|---|---|---|---|
| **Workers** (`src/handler/workers.rs`) | `workers` | `wasm32-unknown-unknown` | Wraps `worker::HttpRequest` (`worker` 0.9, `features = ["http"]`), applies `worker::Delay` body deadline, returns `http::Response<Body>` directly to `#[worker::event(fetch)]`. | **`fetch` only.** No `email`, `queue`, `scheduled`, WebSocket/DO, D1, R2, or rate-limit abstractions. `worker::Error` is `!Send` so errors are stringified at the boundary. Uses `getrandom` 0.3 & 0.4 `wasm_js` feature unification (`Cargo.toml:81-84`). |
| **WASI Preview 2** (`src/handler/wasip2.rs`) | `wasip2` (default) | `wasm32-wasip2` | Synchronous WASI P2 `IncomingRequest`/`ResponseOutparam` with pollable-queue executor (`executor/p2.rs`), 8 KiB chunk reads. | Works on stable Spin 4.0.2, Spin 4.2.5, and Wasmtime 50. No standard component middleware contract; no WebSockets; no incoming request streaming. |
| **WASI Preview 3** (`src/handler/wasip3.rs`) | `wasip3` | `wasm32-wasip2` | Async `wasip3` `=0.9.0` (`wasi:http/handler@0.3.0`), `wasip3::spawn_local`. | Works on Wasmtime 50.0.0 and official Spin 4.2.5; **rejected by Spin 4.0.2** (`wasi:http/types@0.3.0 resource implementation is missing`). Component middleware has measured latency regression (see `MIDDLEWARE.md:323-351`). |
| **Native `serve`** (`src/handler/serve.rs`, `src/serve.rs`) | `serve` | Host native | Hyper 1 + `hyper-util` + Tokio HTTP/1.1 & HTTP/2 server with graceful shutdown. | Good foundation for local dev and integration tests; currently has no built-in DB/storage/queue dev adapters. |

### Route, Render, Hydration, Static-Asset, and Deployment Model (`examples/cf-counter`)
- `examples/cf-counter/wrangler.toml`: Build command is `cargo leptos build --release && worker-build --release --features ssr`.
- Two Wasm artifacts per app: browser hydration bundle (`hydrate` feature -> `target/site/pkg/*.wasm` + `.js`) served directly by Workers `[assets]` (never hits Worker CPU), and server Worker bundle (`ssr` feature -> `build/index.js` + `build/*.wasm`).
- `examples/cf-counter/src/server.rs`: `#[worker::event(fetch)]` initializes `console_error_panic_hook` and `init_workers_spawner()`, builds `Handler`, registers server functions and `App` routes, and injects `worker::Env` via `handle_with_context` + `provide_context(env.clone())`.
- `examples/cf-counter/src/counter_do.rs`: Demonstrates a SQLite-backed Durable Object (`#[durable_object]`) in Rust using `worker::DurableObject`, `State::storage()`.

---

## 2. What `wasi-auth` and `wasi-http-middleware` Already Provide

### `wasi-auth` (`31aef996`)
- **Single publishable crate** `wasi-auth` (0.1.0-rc.2 in README, 0.1.0-rc.5 in `leptos_wasi` companion lock) with empty-by-default feature graph.
- **Capabilities:** Account & session lifecycles, multi-tenant orgs, native HTTP security policy, embedded Cedar (RBAC/ABAC), optional direct SpiceDB (ReBAC), Leptos context bridge (`leptos-wasi-authz`), HMAC-sealed `TrustedContextCodec` (`base64url(payload).base64url(hmac-sha256)`), and an outbox worker (`wasi-auth-outbox-worker`) for async mail/SpiceDB writes.
- **Key constraint for `gol` / `mail-gol`:** Its persistence kernel is **PostgreSQL-specific** (relational SQL commands + `FOR UPDATE SKIP LOCKED` outbox + `NOTIFY` cache invalidation) and its production topology assumes a **native trusted ingress binary** (`wasi-auth-ingress`) in front of Spin/Wasmtime. It cannot run directly on Cloudflare Workers + D1 without rewriting its storage and ingress layers.
- **What to adopt as patterns:**
  1. Strict separation of authentication context (`VerifiedAuthContext` in `http::Extensions`) from raw credentials/cookies.
  2. Fail-closed status semantics: missing/invalid auth -> `401`, authenticated denial -> `403`, missing middleware boundary or broken dependency -> `503`.
  3. Presentation-only SSR auth vs mandatory server-function/handler-level typed authorization after deserialization (`MIDDLEWARE.md:235-248`).

### `wasi-http-middleware` (`61b41995`)
- **Capabilities:** Pure policy crates (`policy-core`, `metadata`, `authn`) plus WASIp3 components (`request-id`, `security-headers`, `cors`, `authn-policy`).
- **Key finding (`MIDDLEWARE.md:323-354`):** Composing separate guest Wasm components on WASIp3 currently regresses p99 latency by ~52-57% due to immutable WASI header reconstruction across component boundaries. `wasi-http-authn` (in-process middleware on `http::Request`) avoids that overhead.
- **What to adopt for `gol`:** In-process, runtime-neutral HTTP middleware operating directly on `http::Request` / `http::Response` (request-id, security headers, CORS, CSRF origin check, session extraction) rather than separate Wasm component hops.

---

## 3. Gap Analysis: What Mailflare Needs That `leptos_wasi` Lacks

| Area | Present in `leptos_wasi`? | Needed by `mail-gol`? | Gap / Action |
|---|---|---|---|
| Leptos SSR, streaming, islands, `server_fn`, CSP nonce | Yes | Yes (Milestone A) | Keep as-is inside `gol`. |
| Non-Leptos HTTP/REST/webhook/binary routes (`/api/i/*.gif`, `/api/inbound/*`, `/jmap/*`, `/api/v1/*`, attachment downloads) | No (only `server_fn`, static callback, SSR) | Yes (Milestone A: attachment metadata/download, auth cookies; later: webhooks, JMAP, public API) | Add lightweight HTTP router/handler registration alongside Leptos routes in `HandlerCore`. |
| In-process HTTP middleware (request-ID, security headers, CSRF origin check, session/auth extraction, cookie helpers) | No (delegated to ingress/WASIp3 components) | Yes (Milestone A) | Add thin, zero-overhead in-process middleware pipeline on `http::Request`/`http::Response`. |
| Authentication & session abstraction (cookie + bearer, SHA-256 token hashing, password hashing) | No | Yes (Milestone A) | Add runtime-neutral `SessionStore` / auth extractor traits + cookie/CSRF helpers in `gol`. |
| Authorization helpers (typed policy guards, fail-closed 401/403) | No (external `wasi-auth`) | Yes (Milestone A) | Add lightweight typed `Authorizer` / guard traits in `gol` (no Cedar/SpiceDB bloat required for Milestone A). |
| Database / query / migration abstraction | No | Yes (Milestone A: D1 + SQLite; later: PG/MySQL) | Add runtime-neutral `Database` trait (parameterized SQL, transactions/batch, migration runner) with `workers` (D1), `wasip2` (Spin SQLite), and `serve` (rusqlite/libsql) adapters. |
| Object storage abstraction | No | Yes (Milestone A metadata/downloads; Milestone C raw MIME) | Add `ObjectStore` trait (`get`, `get_range`, `head`, `put`, `delete`, multipart later) with R2, local FS, and later S3/B2 adapters. |
| Configuration & secrets | No | Yes (Milestone A) | Add `Config` / `Secrets` provider trait (Workers `Env::var`/`secret`, WASI/Spin config/env, native env). |
| Structured errors & logging | Partial (`tracing` spans on `HandlerCore`) | Yes (Milestone A) | Add unified `GolError` -> HTTP status mapping + secret-redacting structured logging. |
| Workers non-fetch handlers (`email`, `queue`, `scheduled`, Durable Object WebSockets) | **No** (`workers.rs` is `fetch` only) | Milestone C (`email`, `queue`); Later (`scheduled`, DO WS) | Largest adapter gap. Add trait-based `QueueProducer`/`QueueConsumer`, `EmailInboundHandler`, `ScheduledHandler`, and DO WebSocket helpers in `gol`'s `workers` adapter (with minimal JS shims where `worker` 0.9 lacks bindings — see Track D). |
| Outbound HTTP client (for Resend, SES, Cloudflare API, Turnstile, webhooks) | No | Milestone B/C+ | Add runtime-neutral `HttpClient` trait (Workers `worker::Fetch`, WASI `wasi:http/outgoing-handler`, native `reqwest`). |
| Rate limiting, Cache, Search, Events/Broadcasting | No | Later milestones | Defer to their respective milestones; document one-line deferral in `framework-scope.md`. |
| Test harness (in-memory DB, fake object store, request/session builder) | Partial (`test_support.rs` internal only) | Yes (Milestone A) | Expose public `gol::testing` utilities for fast native integration tests without `wrangler`. |

---

## 4. Explicit Decision: Relationship Between `gol` and `leptos-wasi-runtime`

**Options evaluated:**
1. **Depend on `leptos-wasi-runtime`:** Blocked by `leptos_wasi`'s `compile_error!` when no runtime feature is active (`src/lib.rs:8-18`), private `HandlerCore` (`pub(super)`), and inability to add non-Leptos routes, in-process middleware, or non-fetch Workers entrypoints cleanly without wrapping/forking.
2. **Vendor part of `leptos_wasi`:** Creates two diverging copies of WASI P2/P3 executors, request policy, static path normalization, and server-fn dispatch maintained by the same author.
3. **Absorb `leptos_wasi` into `gol` (Recommended):** Move `leptos_wasi`'s core (`HandlerCore`, `ingest`, `policy`, `render`, `routes`, `server_fns`, `static_files`, `response`, `executor`) into `gol` as its HTTP/Leptos rendering layer, keeping the single-crate + feature-gated adapter architecture (`workers`, `wasip2`, `wasip3`, `serve`, plus `aws`/`edge` optionally retained) and its lint bar (`forbid(unsafe_code)`, `deny(missing_docs, unwrap_used, panic)`).

**What happens to existing `leptos-wasi-runtime` users:**
- **During `gol` 0.1.x development:** `leptos-wasi-runtime` 0.5.x remains live on crates.io and receives critical bug/security fixes.
- **Upon `gol` 0.1.0 / 0.2.0 stabilization:** Publish `leptos-wasi-runtime` 0.6.0 as a thin compatibility crate re-exporting `gol`'s HTTP/Leptos modules under the existing `leptos_wasi::{wasip2, wasip3, workers, serve, aws, edge, prelude}` paths, annotated with `#[deprecated(note = "migrated into raz")]` and accompanied by a `MIGRATION.md` guide.
- **Outcome:** Existing users get a zero-surprise upgrade path, while all new framework development happens in one repository without duplicated runtime plumbing.
