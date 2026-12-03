# `wasi-mailer` Porting Plan

- **Reference baseline:** `hexuria/mailflare` (`fix/admin-mail-search-provider` @ `81de3a136e72d4ad122b64e9efff006424be4fd8`).
- **License boundary:** `wasi-mailer` is MIT (clean-room; no Mailflare code or assets copied) (attribution preserved in `wasi-mailer/THIRD_PARTY.md`). `wasi-forge` is MIT and contains zero Mailflare-derived code.
- **Licensing / feature-gate decision (user-confirmed):** Paymug licensing and paid-tier gates are omitted from `wasi-mailer`. Branding, multi-account management, shared mailboxes, and forwarding are standard features governed by ordinary admin/role permissions. GitHub self-update is excluded from the first slice.

---

## 1. Vertical-Slice Milestones (First Slice: A -> B -> C)

### Milestone A — Authenticated Read-Only Mail Client & Local/D1 Foundation
**Goal:** End-to-end usable webmail shell running on both native local emulation and Cloudflare Workers (`wrangler dev` with local D1 + R2).
- **`wasi-forge` capabilities built:** Core SSR + API `HandlerCore`, middleware chain (request ID, security headers, origin/CSRF), `Database` trait (D1 + `rusqlite`), embedded forward-only migrations, `ObjectStore` trait (R2 + local FS), `ConfigProvider`, `Authenticator` (`bcrypt` + SHA-256 `ep_session` cookie), `Policy` trait, `Page<T>`, `ForgeError`, `TestApp`.
- **`wasi-mailer` capabilities built:**
  - Initial SQLite/D1 migration for core tables: `users`, `sessions`, `domains`, `mailboxes`, `mailbox_members`, `folders`, `messages`, `attachments`.
  - Login, logout, `/api/auth/me`, session expiry (30d), and `!passkey-only` sentinel rejection.
  - Mailbox access-control module (`read_only` < `send_on_behalf` < `send_as` < `full_access`) enforcing accessible-mailbox scoping on every message/folder/attachment query.
  - Leptos SSR + hydrated shell: folder navigation (system + custom folders, unread counts), paginated message list, message detail view with `ammonia` HTML sanitization (blocking scripts, remote tracking pixels by default), and attachment metadata + download via `ObjectStore`.
  - Deterministic dev seeder/fixtures (demo domain, user, shared mailbox, threaded messages, sample attachment).
- **Verification gate:** `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test` (including `TestApp` HTTP + mailbox-access unit/property tests), `wasm32-unknown-unknown` + `wasm32-wasip2` builds, `wrangler dev` local E2E smoke check.

### Milestone B — Outbound Compose, Drafts & Threading
**Goal:** Users can compose, save drafts, reply/reply-all/forward, and send mail through a pluggable `MailTransport`.
- **`wasi-forge` capabilities built:** `MailTransport` trait + `MemoryMailTransport` (fake/recording provider for local dev & tests), `Validate` trait + `422` error envelope.
- **`wasi-mailer` capabilities built:**
  - Composer UI (To/Cc/Bcc, subject, rich/plain body, draft auto-save, attachment upload to `ObjectStore`).
  - Threading logic (`Message-ID`, `In-Reply-To`, `References`, `thread_id` grouping, subject normalization) ported with property-based tests and differential tests against Mailflare's threading fixtures.
  - Outbound MIME assembly via `mail-builder`, persistence into `Sent` folder, `send_as` / `send_on_behalf` permission checks.
  - Fake provider in Milestone B (real Cloudflare `send_email`, Resend, and SigV4 SESv2 providers wired post-first-slice without changing domain code).
- **Verification gate:** Same workspace checks + differential/property tests on threading & MIME header generation + `TestApp` compose/draft/send E2E.

### Milestone C — Inbound MIME Ingestion, Routing & Queue Processing
**Goal:** Raw RFC 5322 emails enter via Cloudflare Email Routing (`#[event(email)]`) or local HTTP/CLI ingest, are stored in `ObjectStore`, queued, parsed, routed, and persisted.
- **`wasi-forge` capabilities built:** `QueueProducer` / `QueueConsumer` traits (Workers Queues via `worker` 0.9.0; in-process queue on native), Workers `#[event(email)]` adapter, ADR `0014-queues.md`.
- **`wasi-mailer` capabilities built:**
  - Inbound handler: raw email size/limit check, store raw `.eml` in `ObjectStore`, enqueue inbound job (idempotent key).
  - Queue consumer: fetch raw `.eml`, parse with `mail-parser`, extract headers/text/HTML/inline CIDs/attachments, sanitize HTML with `ammonia`, compute `thread_id`, apply domain/mailbox routing rules (`routing_rules`), persist message + attachment metadata, retry on transient errors.
- **Verification gate:** Same workspace checks + fuzz/property tests on `mail-parser` + `ammonia` pipeline + differential tests on tricky MIME fixtures (multipart/alternative, nested forwards, malformed charsets, CID inline images, huge headers) + local `wrangler dev` queue/email smoke test.

---

## 2. Post-First-Slice Milestones (D–H)

| Milestone | Scope | Key `wasi-forge` Additions |
|---|---|---|
| **D — Search, Realtime & Security Hardening** | FTS5 `messages_fts` + Gmail-style search parser, `RealtimeHub` Durable Object hibernating WebSockets, rate limiting (`LOGIN_RATE_LIMIT`, `DEVICE_LOGIN_RATE_LIMIT`, `AGENT_RATE_LIMIT`), real outbound providers (`send_email`, Resend, SigV4 SESv2), scheduled trash/audit cleanup (`0 2 * * *`). | `RealtimeNotifier`, `RateLimiter`, `ScheduledTask`, `HttpClient` + SigV4, ADRs 0015/0017/0019/0020. |
| **E — Admin, Multi-Account, Shared Mailboxes, Forwarding & Spam** | Admin console (users, domains, DNS setup, aliases, shared mailboxes, branding — no Paymug/license gates), multi-account switching, forwarding rules, spam scoring + R2 spam cache, webhooks + outbound retries. | `Cache` trait, ADR 0018. |
| **F — Contacts, Calendar, Follow-ups & Read Receipts** | Contacts/groups/autocomplete, calendar events + 5-min Web Push reminders, follow-up reminders, opt-in read receipts, i18n (locale bundles). | Web Push crypto (`aes-gcm`/`p256`). |
| **G — JMAP, MFA, Passkeys & Mobile Device Keys** | JMAP (`src/lib/jmap/`), TOTP (`totp-rs`) + recovery codes, Passkeys/WebAuthn, mobile device keys + native push, password reset. | `wasi_forge::crypto` (`aes-gcm`), MFA helpers. |
| **H — Imports, Backups, Drive, AI/MCP & Multi-Dialect DB** | MBOX/EML/IMAP imports, full DB backup/restore (FK-ordered), Drive, Workers AI / MCP / Public API, **PostgreSQL & MySQL dialects** + S3/B2 object storage. | `wasi_forge::db::postgres`, `wasi_forge::db::mysql` (native `sqlx` + Workers Hyperdrive), `wasi_forge::storage::s3`. |

---

## 3. Temporary Limitation: D1 / SQLite First, PostgreSQL & MySQL Route Back

Mailflare supports SQLite/D1, PostgreSQL, and MySQL from one schema. **In Milestones A–C, `wasi-mailer` runs on D1 (Workers) and SQLite (native/Spin) only.** This is a deliberate, temporary limitation — PostgreSQL and MySQL are **not** dropped:
1. Every `wasi_forge::db::Migration` carries `sqlite_sql`, `postgres_sql`, and `mysql_sql` fields from day one.
2. Dynamic queries use `sea-query` (`backend-sqlite`, `backend-postgres`, `backend-mysql`) or dialect-dispatched SQL via `Database::dialect()`.
3. Milestone H implements `wasi_forge::db::postgres` and `wasi_forge::db::mysql` (native `sqlx` + Workers Hyperdrive over `worker::Socket`) and adds a dialect-parity test suite mirroring Mailflare's `tests/database-dialects.test.mjs`.

---

## 4. Verification & Testing Discipline

- **Every PR / milestone:** `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `cargo check --target wasm32-unknown-unknown`, `cargo check --target wasm32-wasip2`.
- **High-risk pure logic** (MIME parsing, HTML sanitization, threading, mailbox permission checks, routing rules, search query parser): property-based tests (`proptest`) + differential tests against Mailflare's existing `node:test` fixtures.
- **Formal methods (Kani / TLA+ / Lean):** Only if a specific state machine or invariant (e.g., mailbox access-control lattice or queue retry/idempotency protocol) justifies the cost; not used for routine CRUD.
- **Safety boundary:** No interaction with live Cloudflare zones, DNS, Email Routing, external mail providers, S3/B2, or real email addresses without explicit user approval.
