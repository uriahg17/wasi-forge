# `wasi-forge` Framework Scope

`wasi-forge` is an independent, runtime-neutral, pure-Rust full-stack WebAssembly web framework. `leptos_wasi` (`546cf34cade0f483815c3442f6b48d4d2e4e9ed3`) was consulted only as a design reference; no code or `HandlerCore` was absorbed, and that project remains untouched. Every capability is earned by a concrete `wasi-mailer` milestone; nothing is added speculatively.

---

## 1. Crate & Adapter Boundary

- **`wasi-forge` (core crate, MIT):** Zero Mailflare-derived code. Pure-Rust HTTP/Leptos SSR core, middleware, extractors, auth/session/authz traits, `Database` / `ObjectStore` / `MailTransport` / `ConfigProvider` traits, pagination, validation, error envelope, and `TestApp`.
- **Feature-gated runtime adapters (inside `wasi-forge` or thin workspace crates):**
  - `workers` (`wasm32-unknown-unknown`): Cloudflare Workers (`worker` 0.9.0) — `fetch`, `email`, `queue`, `scheduled`, `D1Database`, `Bucket` (R2), `Queue`, `SendEmail`, `DurableObject`, `RateLimiter`.
  - `wasip2` / `wasip3` (`wasm32-wasip2` / WASI 0.3): Spin 4.2.5+ and Wasmtime 50.0.0+ HTTP + Spin SQLite / key-value compatibility lane.
  - `serve` (native host): Local dev server + local emulation of D1 (`rusqlite`), R2 (local filesystem), Queues (in-process), Mail (fake/log), and Realtime (in-process WS hub).

---

## 2. Capability Classification Matrix

| Capability | Status | Target Milestone | Design / Reason |
|---|---|---|---|
| **Routing** | **Milestone-scoped** | Milestone A | Implement an independent `routefinder` router and `HandlerCore`, with `leptos_wasi` used only as a design reference. Explicit Rust registration (no `inventory`). |
| **Middleware** | **Milestone-scoped** | Milestone A | In-process async middleware chain over `http::Request<Bytes>` / `http::Response<wasi_forge::Body>` (request ID, security headers, CORS, origin/CSRF check, session loading). Avoids WASI component-hop p99 penalty. |
| **Validation** | **Milestone-scoped** | Milestone A / B | Lightweight `Validate` trait + structured `422`/`400` field-error envelope using pure-Rust `email_address` and `url`. |
| **Authentication** | **Milestone-scoped** | Milestone A | `Authenticator` trait, `bcrypt` password verification (compatible with Mailflare `$2a$`/`$2b$` + `!passkey-only` sentinel rejection), `sha2` + `subtle` constant-time token hashing. |
| **Sessions** | **Milestone-scoped** | Milestone A | `SessionStore` trait backed by `Database` (`sessions` table, opaque token -> SHA-256 hash, 30-day TTL, `ep_session` `HttpOnly; SameSite=Lax; Secure` cookie + Bearer support, bulk revocation on credential change). |
| **Authorization** | **Milestone-scoped** | Milestone A | Explicit typed `Policy` / `Authorizer` trait returning `Allow` / `Deny` (fail-closed `401`/`403`). `wasi-mailer` implements mailbox permission ranks (`read_only` < `send_on_behalf` < `send_as` < `full_access`) and admin roles on top. |
| **Schema** | **Milestone-scoped** | Milestone A | Versioned SQL files per dialect rather than a runtime DDL DSL; keeps SQLite/PG/MySQL diffs auditable. |
| **Migrations** | **Milestone-scoped** | Milestone A | Forward-only embedded SQL migration runner (`&[Migration { version, name, sqlite_sql, postgres_sql, mysql_sql }]`) with `d1_migrations`-compatible ledger. |
| **Queries** | **Milestone-scoped** | Milestone A | `Database` trait (`SqlValue`, `Row`, `FromRow`, `query`, `execute`, `batch`, `dialect()`) + optional `sea-query` SQL builder for portable parameterized queries. |
| **Pagination** | **Milestone-scoped** | Milestone A | Pure-Rust `Page<T>` and `CursorPage<T>` types in `wasi-forge` core. |
| **Seeding** | **Milestone-scoped** | Milestone A | Explicit async `Seeder` trait / fixture helpers for local dev and tests (no `inventory`). |
| **Storage (Object Store)** | **Milestone-scoped** | Milestone A / C | `ObjectStore` trait (`get`, `get_range`, `head`, `put`, `delete`). Workers: R2; Native: local FS. S3/B2 SigV4 adapter added post-first-slice. |
| **Configuration** | **Milestone-scoped** | Milestone A | `ConfigProvider` trait (`var`, `secret`), backed by Workers `Env`, WASI env/Spin variables, or native `std::env` + `.env` (native only). |
| **Logging & Errors** | **Milestone-scoped** | Milestone A | `thiserror`-based `ForgeError` with explicit HTTP status mapping + structured logging facade (`tracing` / `console_log` on Workers) that redacts internal errors in production. |
| **Test utilities** | **Milestone-scoped** | Milestone A | `wasi_forge::testing::TestApp` driving `HandlerCore` directly on native host with in-memory SQLite, in-memory `ObjectStore`, and fake `MailTransport` (zero Wrangler overhead). |
| **Jobs / Queues** | **Milestone-scoped** | Milestone C | `QueueProducer` / `QueueConsumer` traits (Workers Queues via `worker` 0.9.0; in-process queue on native). **Deferred ADR:** see deferral list below. |
| **MFA (TOTP / Passkeys)** | **Deferred** | Post-first-slice (Milestone G) | Not needed for Milestone A–C vertical slice. Pure-Rust `totp-rs` is already verified on both Wasm targets; WebAuthn/Passkeys will use a Wasm-safe COSE/CBOR verifier when scheduled. |
| **Factories** | **Deferred / App-local** | Milestone A (in `wasi-mailer/tests`) | Plain Rust builder functions in test modules; no framework-level `fake` proc-macro dependency in `wasi-forge` core. |
| **Cache** | **Deferred** | Post-first-slice (Milestone E) | Needed only for spam cache / rate-limit fallback; not required by Milestone A–C. |
| **Scheduling (Crons)** | **Deferred** | Post-first-slice (Milestone D/F) | Needed for trash/audit cleanup (`0 2 * * *`) and calendar/follow-up reminders (`*/5 * * * *`); not required by Milestone A–C. |
| **Events** | **Deferred** | Post-first-slice | Explicit service calls + queue dispatch cover Milestone A–C cleanly without hidden event bus indirection. |
| **Broadcasting / Realtime** | **Deferred** | Post-first-slice (Milestone D) | Per-user Durable Object hibernating WebSockets (`RealtimeHub`) and native WS registry; not required by Milestone A–C. |
| **Rate limiting** | **Deferred** | Post-first-slice (Milestone D) | Needed for login/device/agent abuse protection before public deployment; `worker` 0.9.0 natively supports `env.rate_limiter`. |
| **Search** | **Deferred** | Post-first-slice (Milestone D) | SQLite/D1 FTS5 (`messages_fts`) + Gmail-style query parser; not required by Milestone A–C. |
| **Inertia / MiniJinja** | **Rejected** | N/A | Replaced by pure-Rust Leptos SSR + Wasm hydration; violates pure-Rust goal. |
| **Laravel Cloud / AWS SDKs / Redis** | **Rejected** | N/A | Native-only (`tokio`/`rustls`/TCP) or platform-locked; violates Wasm portability. S3/B2/SESv2 will use lightweight hand-rolled SigV4 over `HttpClient`. |
| **`inventory` auto-registration** | **Rejected** | N/A | Relies on native ELF/Mach-O linker sections; breaks `wasm32-unknown-unknown` and `wasm32-wasip2`. |
| **Durable Workflow DAG engine** | **Rejected** | N/A | Overkill for Mailwasi; queue jobs + DB state tables suffice. |
| **Email self-signup verification** | **Rejected** | N/A | Mailwasi is an admin-provisioned / self-hosted mail platform, not public self-signup. |

---

## 3. Deferred ADRs (To Be Written When Their Milestone Becomes Current)

Per project discipline, ADRs are written ahead of code for active milestones and deferred for later subsystems:

1. **Queues & Jobs (`docs/adr/0014-queues.md`):** Deferred until Milestone C begins (covers `QueueProducer`/`QueueConsumer`, retry/DLQ semantics, idempotency keys, and Workers vs native queue adapters).
2. **Scheduling / Crons (`docs/adr/0015-scheduling.md`):** Deferred until Milestone D/F (covers Workers `#[event(scheduled)]`, native timer loop, and idempotent cleanup/reminder jobs).
3. **Events (`docs/adr/0016-events.md`):** Deferred until a multi-consumer domain event requirement arises beyond explicit service calls.
4. **Realtime / Broadcasting (`docs/adr/0017-realtime.md`):** Deferred until Milestone D (covers `#[durable_object(websocket)]` hibernating WebSockets on Workers and in-process WS hub on native).
5. **Cache (`docs/adr/0018-cache.md`):** Deferred until Milestone E (covers `Cache` trait backed by R2 prefix / KV / in-memory store for spam caching).
6. **Rate Limiting (`docs/adr/0019-rate-limiting.md`):** Deferred until Milestone D (covers `RateLimiter` trait backed by Workers `env.rate_limiter` and native fixed-window store).
7. **Search (`docs/adr/0020-search.md`):** Deferred until Milestone D (covers FTS5 `messages_fts` triggers on D1/SQLite, Gmail-style query AST, and PG/MySQL fallback).
