# `laravel-rust` Study Notes

- **Reference repositories & pinned commits:**
  - `laravel/rust-framework` (`0.x` @ `3693a2dc291f2c0508ca3209cac50f0087fa7f05`, crate `laravel-rust` `0.1.3` in `Cargo.toml` / `0.1.4` on crates.io, MIT)
  - `laravel/rust` (`0.x` @ `af5a71e6cc376e17101377af2498388d3012c1b6`, application skeleton, MIT)
- **Usage rule:** Inspiration for API shape and feature boundaries only. **No code is copied from `laravel-rust`.** No Inertia, no MiniJinja, no Laravel Cloud coupling.

---

## Structural Observations

`laravel-rust` is a 15-crate native-only workspace (`cache`, `client`, `console`, `core`, `database`, `events`, `feature`, `http`, `notifications`, `queue`, `redis`, `reverb`, `schedule`, `search`, `workflow` + 7 proc-macro crates). Every crate pulls in `tokio`, and most depend on `inventory` (ELF/Mach-O linker sections — **not portable to `wasm32-unknown-unknown` / `wasm32-wasip2`**), `axum`/`tower`, `sqlx` (native TCP + `rustls`), `reqwest`, `rustls`, `clap`, or `signal-hook`.

Key architectural contrasts with `wasi-forge`:
1. **`inventory` auto-registration:** `laravel-rust` uses `inventory::submit!` for routes, listeners, seeders, and config sections. `wasi-forge` uses explicit Rust registration, informed by `leptos_wasi` as a design reference, so Wasm targets compile cleanly and dead-code elimination keeps binaries small.
2. **Few deep modules vs 15+7 crates:** `wasi-forge` keeps one core crate with feature-gated adapters rather than splitting into 22 workspace crates.
3. **Leptos SSR + hydration vs Inertia/MiniJinja:** `inertia` and `minijinja` are explicitly rejected.

---

## Classification of All 35 Topics

Classifications:
- **Needed for first slice** — Required for `wasi-mailer` Milestone A (or B/C).
- **Needed later** — Required for post-first-slice `wasi-mailer` milestones.
- **Useful idea only** — Borrow API ergonomics/concepts, not a dedicated subsystem.
- **Not applicable** — Does not fit Wasm/Cloudflare/Mailwasi architecture.
- **Rejected** — Explicitly excluded by project principles.

### Primary 20 Topics

| Topic (`docs/*.md`) | Classification | `laravel-rust` Native Dependencies | Wasm / `wasi-forge` Replacement |
|---|---|---|---|
| `workflows.md` | **Not applicable** | `sqlx`, `tokio`, `axum`, `clap`, `inventory`, `laravel_queue` | Mailwasi background flows (inbound, imports, retries) are simple queue jobs + DB state machines, not durable workflow DAGs. |
| `websockets.md` | **Needed later** (Realtime) | `laravel_reverb`: `axum`, `tokio`, `rustls`, `tokio-rustls` (Pusher protocol server) | Workers: Durable Object hibernating WebSockets (`RealtimeHub`). Native: `hyper`/tungstenite in-process hub. No Pusher protocol needed. |
| `scheduling.md` | **Needed later** (Crons) | `laravel_schedule`: `tokio`, `cronexpr`, `clap`, `inventory`, `shlex` | Workers: `scheduled()` cron handler (`0 2 * * *`, `*/5 * * * *`). Native/Spin: lightweight `ScheduledTask` trait + native timer loop. |
| `queues.md` | **Needed for first slice** (Milestone C) | `laravel_queue`: `tokio`, `sqlx`, `redis`, `aws-sdk-sqs`, `clap`, `inventory` | `wasi-forge` `QueueProducer` / `QueueConsumer` trait. Workers: Cloudflare Queues binding. Native/Spin: in-process or SQLite-backed queue. |
| `rate-limiting.md` | **Needed later** (Login/Device/Agent limits) | `laravel_cache`, `redis`, `tokio` | `wasi-forge` `RateLimiter` trait. Workers: Cloudflare Rate Limiting binding (via JS shim if absent in `worker` 0.9). Native: in-memory fixed-window limiter. |
| `filesystem.md` | **Needed for first slice** (Milestone A/C) | `laravel_http`: `cap-std`, `tokio::fs`, `aws-sdk-s3`, `aws-smithy-http-client` | `wasi-forge` `ObjectStore` trait (`get`, `get_range`, `head`, `put`, `delete`). Workers: R2 binding. Native: local filesystem (`std::fs`/`tokio::fs`). Later: SigV4 S3/B2 over `HttpClient`. |
| `tasks.md` | **Useful idea only** | `tokio::spawn`, `tokio::select`, `tokio::time`, `tokio::task::spawn_blocking` | Wasm is single-threaded (`!Send` futures on Workers/WASIp2/p3). Use `futures::future::join_all` / `any_spawner` + `ctx.wait_until` on Workers. |
| `cache.md` | **Needed later** (Spam cache, rate-limit fallback) | `laravel_cache`: `tokio`, `redis`, `sqlx` | `wasi-forge` `Cache` trait backed by R2/bucket prefix (matching Mailflare's `spam-cache/`) or KV/in-memory on native. |
| `broadcasting.md` | **Needed later** (Realtime notifications) | `laravel_events`, `laravel_reverb`, `hmac`, `inventory` | `wasi-forge` `RealtimeNotifier` trait targeting per-user Durable Object `/notify` on Workers or in-process WS registry on native. |
| `events.md` | **Useful idea only** | `laravel_events`: `inventory`, `laravel_queue`, `laravel_database` | Explicit domain service calls + queue dispatch; avoids `inventory` and hidden side effects. |
| `migrations.md` | **Needed for first slice** (Milestone A) | `laravel_database`: `sqlx`, `tokio`, `inventory` | `wasi-forge` forward-only embedded SQL migration runner (`&[Migration { version, sql }]`) over `Database` trait with `d1_migrations`-compatible ledger. |
| `seeding.md` | **Needed for first slice** (Milestone A fixtures) | `laravel_database`: `sqlx`, `inventory`, `fake` | Explicit `Seeder` trait / async fixture function runnable against local D1/SQLite and in-memory test DBs. |
| `schema.md` | **Useful idea only** | `laravel_database`: `sqlx` DDL builder | Prefer versioned SQL migrations (matching Mailflare's SQLite/PG/MySQL migration model) over a runtime DDL DSL; keeps diffs auditable. |
| `pagination.md` | **Needed for first slice** (Milestone A message list) | `laravel_database`: `sqlx`, `serde`, `url` | Pure-Rust `Page<T>` / `CursorPage<T>` structs in `wasi-forge` core (zero native deps; works identically on SSR, server_fns, and REST). |
| `queries.md` | **Needed for first slice** (Milestone A) | `laravel_database`: `sqlx`, `sqlx-core`, `tokio` | Parameterized SQL + lightweight `Query` / `Row` / `FromRow` traits in `wasi-forge` core, executed by D1 (Workers), Spin SQLite (WASIp2), or `rusqlite`/`sqlx` (native). |
| `factories.md` | **Useful idea only** | `laravel_database`: `fake`, `sqlx` | Plain Rust builder functions in `tests/` for deterministic fixtures (no `fake` proc-macro weight in production). |
| `search.md` | **Needed later** (Inbox search) | `laravel_search`: `reqwest`, `tokio`, `sqlx`, Meilisearch/Typesense/Turbopuffer | SQLite/D1 FTS5 (`messages_fts`) + Gmail-style query parser in `wasi-mailer`; `LIKE`/`pg_trgm` fallback for PG/MySQL later. |
| `authentication.md` | **Needed for first slice** (Milestone A) | `laravel_http`: `axum`, `sqlx`, `cookie`, `bcrypt`, `hmac`, `tokio` | `wasi-forge` `Authenticator` + `SessionStore` trait: `ep_session` cookie + Bearer header, SHA-256 token hashing (`sha2`), `VerifiedSession` in `http::Extensions`. |
| `authorization.md` | **Needed for first slice** (Milestone A) | `laravel_http`: `axum`, `inventory` (`#[policy]` macros) | Explicit typed `Policy` / `Authorizer` trait in `wasi-forge` core returning `Allow` / `Deny` -> fail-closed `401` / `403`. No `inventory`. |
| `verification.md` | **Not applicable** | `laravel_http`, `laravel_notifications` (email verification links) | Mailflare is an admin-provisioned / self-hosted mail server, not public self-signup requiring email verification. |

### First-Slice 15 Topics

| Topic (`docs/*.md`) | Classification | `laravel-rust` Native Dependencies | Wasm / `wasi-forge` Replacement |
|---|---|---|---|
| `session.md` | **Needed for first slice** (Milestone A) | `laravel_http`: `sqlx`, `redis`, `cookie`, `tokio` | DB-backed opaque token sessions (`sessions` table, SHA-256 hashed token, 30-day TTL) via `wasi_forge::auth::SessionStore`. |
| `cookies.md` | **Needed for first slice** (Milestone A) | `cookie` 0.18 (`percent-encode`), `aes-gcm` | `cookie` crate (pure Rust, compiles to both Wasm targets — verified in Track D) + `HttpOnly`, `Secure`, `SameSite=Lax` helpers in `wasi-forge`. |
| `csrf.md` | **Needed for first slice** (Milestone A) | `laravel_http`: `axum`, `subtle`, session store | Origin/Referer verification (`hasValidSessionMutationOrigin` pattern) + optional synchronizer token via `subtle::ConstantTimeEq`. |
| `encryption.md` | **Needed later** (Credentials/push crypto) | `aes`, `aes-gcm`, `cbc`, `hmac`, `zeroize`, `getrandom` | `aes-gcm`, `hmac`, `sha2`, `zeroize` with `getrandom` `wasm_js` (all pure Rust, verified in Track D). |
| `hashing.md` | **Needed for first slice** (Milestone A) | `bcrypt` 0.19, `sha2`, `hmac`, `subtle` | `bcrypt` (pure Rust, verified in Track D) for compatibility with Mailflare `$2a$`/`$2b$` hashes, plus `sha2` + `subtle` for session/API-key hashes. |
| `passwords.md` | **Needed later** (Password reset) | `laravel_http`, `laravel_notifications`, `sqlx` | Single-use hashed reset tokens (30-min TTL) + `deleteUserSessions` on redeem, using `wasi-forge`'s `Database` and `Mailer` traits. |
| `middleware.md` | **Needed for first slice** (Milestone A) | `axum`, `tower`, `tower-http`, `inventory` | Lightweight in-process async middleware chain on `http::Request` / `http::Response` inside `wasi-forge` (no `tower` `Send` bounds that fight `!Send` Wasm futures). |
| `routing.md` | **Needed for first slice** (Milestone A) | `axum`, `matchit` (`=0.8.4`), `inventory` | An independent `routefinder` router and `HandlerCore`, informed by the `leptos_wasi` design reference, for custom HTTP routes alongside SSR routes. |
| `requests.md` | **Needed for first slice** (Milestone A) | `axum`, `multer`, `serde_urlencoded`, `http` | `http::Request<Bytes>` + typed extractors (`Json<T>`, `Query<T>`, `Path<T>`, `CookieJar`, `Auth<U>`) in `wasi-forge`. |
| `responses.md` | **Needed for first slice** (Milestone A) | `axum`, `inertia-laravel-rust`, `minijinja`, `http` | `IntoResponse` trait producing `http::Response<wasi_forge::Body>` (JSON, HTML, binary/stream, redirects, `ResponseOptions` for Leptos SSR). |
| `validation.md` | **Needed for first slice** (Milestone A/B) | `laravel-rust-validation-macros`, `email_address`, `regex`, `url`, `idna` | Lightweight `Validate` trait + structured field-error envelope (`422` / `400`), using pure-Rust `url` / `email_address` (avoiding heavy `regex` in hot Wasm bundle where simple parsers suffice). |
| `mail.md` | **Needed for first slice** (Milestone B) | `laravel_notifications`: `mail-builder`, `aws-sdk-sesv2`, `reqwest` | `wasi-forge` `MailTransport` trait (fake/memory transport in Milestone B; Cloudflare `send_email`, Resend HTTP, and hand-rolled SigV4 SESv2 later). Pure-Rust `mail-builder` for MIME assembly. |
| `configuration.md` | **Needed for first slice** (Milestone A) | `laravel_core`: `dotenvy`, `inventory`, `std::env` | `wasi_forge::config::ConfigProvider` trait (`var`, `secret`), backed by Workers `Env`, Spin/WASI env/variables, or native `std::env` + `.env` (native only). |
| `errors.md` | **Needed for first slice** (Milestone A) | `thiserror`, `anyhow`, `backtrace` | `thiserror`-based `ForgeError` with explicit HTTP status mapping (inspired by `laravel-rust`'s `#[status(...)]` ergonomics), redacting internals in non-debug mode. |
| `testing.md` | **Needed for first slice** (Milestone A) | `tokio::test`, `axum`, `sqlx`, `tempfile` | `wasi_forge::testing::TestApp` harness running `wasi-forge`'s own `HandlerCore` directly against in-memory SQLite + in-memory `ObjectStore` + fake `MailTransport` on native host with zero network/Wrangler overhead. |

### Explicitly Rejected Features from `laravel-rust`
- **Inertia (`inertia-laravel-rust`) & Vite React bridge (`laravel-vite-rust`):** Replaced by pure-Rust Leptos SSR + Wasm hydration.
- **MiniJinja (`minijinja`):** Replaced by Leptos typed views.
- **Laravel Cloud (`cloud` queue driver, Laravel Cloud Object Storage):** Violates portability / no Laravel Cloud coupling.
- **`inventory` global constructors:** Not portable to `wasm32-unknown-unknown` / `wasm32-wasip2`.
- **Native-only AWS SDKs (`aws-sdk-s3`, `aws-sdk-sesv2`, `aws-sdk-sqs`):** Depend on `tokio` + `aws-smithy-http-client` + `rustls`; too large and non-Wasm-compatible. Mailflare's own hand-rolled SigV4 over `fetch` (`src/lib/aws/sigv4.ts`) is the right model for Wasm.
- **Redis (`redis` crate):** TCP-only, not needed by Mailflare or Cloudflare Workers.
