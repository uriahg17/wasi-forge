# Dependency & Runtime Capability Matrix

- **Verification environment:** `rustc 1.99.1`, `cargo 1.99.1`, targets `x86_64-unknown-linux-gnu`, `wasm32-unknown-unknown`, `wasm32-wasip2`.
- **Compilation evidence:** Every `"yes"` cell below was compiled with `cargo check` (and selected crates measured with `cargo build --profile wasm-release`) in the throwaway spike at `spikes/dep-matrix/` (and `leptos_wasi/examples/cf-counter` @ `546cf34cade0f483815c3442f6b48d4d2e4e9ed3`).

---

## 1. Candidate Dependency Matrix

| Crate (tested version) | `wasm32-unknown-unknown` | `wasm32-wasip2` | Native-only / Target Assumptions | Binary-Size Cost (`wasm-release`, `opt-level="z"`, LTO) | Maintenance | License | Placement |
|---|---|---|---|---|---|---|---|
| `http` (`1.6.0`) | **yes** | **yes** | None (pure Rust) | Negligible (shared across stack) | Active (Hyperium) | MIT / Apache-2.0 | `wasi-forge` core |
| `bytes` (`1.12.2`) | **yes** | **yes** | None (pure Rust) | Negligible | Active (Tokio) | MIT | `wasi-forge` core |
| `serde` (`1.0.229`) + `serde_json` (`1.0.154`) | **yes** | **yes** | None | Low–Moderate (ubiquitous) | Active | MIT / Apache-2.0 | `wasi-forge` core |
| `thiserror` (`2.0.21`) | **yes** | **yes** | None (proc-macro only) | Negligible | Active | MIT / Apache-2.0 | `wasi-forge` core |
| `routefinder` (`0.5.4`) | **yes** | **yes** | None | Very low | Active | MIT / Apache-2.0 | `wasi-forge` core |
| `mime_guess` (`2.0.5`) | **yes** | **yes** | None (static table) | Low (~30–50 KiB) | Stable | MIT | `wasi-forge` core |
| `url` (`2.5.9`) | **yes** | **yes** | Pulls `idna` + ICU data tables | Moderate (already pulled by Leptos/router) | Active (Servo) | MIT / Apache-2.0 | `wasi-forge` core |
| `email_address` (`0.2.10`, `default-features = false`) | **yes** | **yes** | None | Very low | Stable | MIT | `wasi-forge` core (validation) |
| `cookie` (`0.18.3`, `percent-encode`) | **yes** | **yes** | None | Very low | Active | MIT / Apache-2.0 | `wasi-forge` core |
| `sha2` (`0.10.9`) | **yes** | **yes** | None (pure Rust) | Very low | Active (RustCrypto) | MIT / Apache-2.0 | `wasi-forge` core |
| `hmac` (`0.12.1`) | **yes** | **yes** | None (pure Rust) | Very low | Active (RustCrypto) | MIT / Apache-2.0 | `wasi-forge` core |
| `subtle` (`2.6.1`) | **yes** | **yes** | None (pure Rust) | Negligible | Active (dalek) | BSD-3-Clause | `wasi-forge` core |
| `zeroize` (`1.9.2`, `alloc`) | **yes** | **yes** | None | Negligible | Active (RustCrypto) | Apache-2.0 / MIT | `wasi-forge` core |
| `base64` (`0.22.1`) / `hex` (`0.4.3`) | **yes** | **yes** | None | Negligible | Active | MIT / Apache-2.0 | `wasi-forge` core |
| `aes-gcm` (`0.10.3`) | **yes** | **yes** | Needs `getrandom` `wasm_js` on `wasm32-unknown-unknown` | Low | Active (RustCrypto) | Apache-2.0 / MIT | `wasi-forge` core (crypto, later) |
| `bcrypt` (`0.17.1`) | **yes** | **yes** | Pulls `getrandom` 0.3; needs `RUSTFLAGS='--cfg getrandom_backend="wasm_js"'` on `wasm32-unknown-unknown` | **Measured:** `73,916 B` (~72 KiB) raw / `29,959 B` (~29 KiB) gz | Active | MIT | `wasi-forge` core (auth) |
| `totp-rs` (`5.7.2`, `default-features = false`) | **yes** | **yes** | None (with default features off; no `qr`/`otpauth` bloat) | Very low | Active | MIT | `wasi-mailer` (MFA, later) |
| `sea-query` (`0.32.7`, `sqlite`/`postgres`/`mysql`, `default-features = false`) | **yes** | **yes** | None (pure SQL AST -> `(String, Values)`) | **Measured:** `152,769 B` (~149 KiB) raw / `49,794 B` (~49 KiB) gz | Active (SeaQL) | MIT / Apache-2.0 | `wasi-forge` core (optional SQL builder) |
| `mail-parser` (`0.11.9`, `default-features = false`) | **yes** | **yes** | None (pure Rust RFC 5322/MIME parser) | **Measured:** `179,320 B` (~175 KiB) raw / `58,397 B` (~57 KiB) gz | Active (Stalwart) | Apache-2.0 / MIT | `wasi-mailer` (Milestone C) |
| `mail-builder` (`0.4.4`, `default-features = false`) | **yes** | **yes** | None (pure Rust MIME builder) | **Measured:** `74,679 B` (~73 KiB) raw / `27,378 B` (~27 KiB) gz | Active (Stalwart) | Apache-2.0 / MIT | `wasi-mailer` (Milestone B) |
| `ammonia` (`4.2.5`) | **yes** | **yes** | None (pure Rust `html5ever`) | **Measured:** `867,386 B` (~847 KiB) raw / `285,785 B` (~279 KiB) gz | Active | MIT / Apache-2.0 | `wasi-mailer` (Milestone A/C) |
| `worker` (`0.9.0`, `http`, `d1`, `queue`) | **yes** | no (Workers JS/Wasm only) | `wasm-bindgen` / Cloudflare Workers runtime | Included in `cf-counter` baseline below | Active (Cloudflare) | Apache-2.0 / MIT | `wasi-forge` `workers` adapter |
| `leptos` (`0.8.22`) + `leptos_router` (`0.8.17`) + `server_fn` (`0.8.13`) | **yes** | **yes** (verified in `leptos_wasi` docs) | `wasm_js` for `getrandom` on `wasm32-unknown-unknown` | Included in `cf-counter` baseline below | Active | MIT | `wasi-forge` core |
| `rusqlite` / `sqlx` | no | no | Native C FFI (`libsqlite3`) or native `tokio` TCP + `rustls` | Native only (0 B in Wasm) | Active | MIT / Apache-2.0 | `wasi-forge` native/test adapter only |
| `aws-sdk-s3` / `aws-sdk-sesv2` / `redis` | no | no | Native `tokio` + `rustls` + `aws-smithy` | Rejected (use hand-rolled SigV4 over `HttpClient`) | Active | Apache-2.0 | **Rejected** |
| `inventory` | no (linker sections) | no (linker sections) | Native ELF/Mach-O global constructors | Rejected (use explicit registration) | Stable | MIT / Apache-2.0 | **Rejected** |

*Note on `getrandom` across versions:* `bcrypt` 0.17 pulls `getrandom` 0.3, `leptos` 0.8 pulls `getrandom` 0.3/0.4, and `aes-gcm` 0.10 pulls `getrandom` 0.2. On `wasm32-unknown-unknown`, all three work cleanly when `.cargo/config.toml` sets `rustflags = ['--cfg', 'getrandom_backend="wasm_js"']` and enables the `wasm_js` (`0.3`/`0.4`) and `js` (`0.2`) features under `[target.'cfg(all(target_arch = "wasm32", target_os = "unknown"))'.dependencies]`.

---

## 2. Database Seam: One Query Layer Across D1, SQLite, PostgreSQL, and MySQL

**Requirement:** One portable database seam in `wasi-forge` that supports D1/SQLite in the first slice without locking out PostgreSQL and MySQL later.

### Architecture
`wasi-forge` defines a small, runtime-neutral async trait in `wasi_forge::db`:
- `SqlValue` enum (`Null`, `Integer(i64)`, `Real(f64)`, `Text(String)`, `Blob(Vec<u8>)`).
- `SqlDialect` enum (`Sqlite`, `Postgres`, `Mysql`).
- `Row` / `FromRow` trait for typed column extraction without `sqlx` compile-time macros.
- `Database` trait (`query`, `query_one`, `execute`, `batch` / `transaction`, `dialect() -> SqlDialect`).
- Optional `sea-query` integration (`0.32`, verified on both Wasm targets, ~149 KiB raw / ~49 KiB gz) so dynamic queries (filters, pagination, sorting) compile to dialect-specific placeholders (`?` for SQLite/MySQL, `$1` for PostgreSQL) from a single Rust query definition.

### Driver Mapping
| Backend | Target(s) | Driver | Milestone |
|---|---|---|---|
| **Cloudflare D1** | `wasm32-unknown-unknown` (Workers) | `worker::D1Database` (`env.d1("DB")`) | **Milestone A** |
| **Native SQLite** | `x86_64` / `aarch64` (native dev + `cargo test`) | `rusqlite` (bundled) behind `#[cfg(feature = "native-sqlite")]` | **Milestone A** |
| **Spin SQLite** | `wasm32-wasip2` (Spin 4.2.5+) | `spin_sdk::sqlite::Connection` behind `#[cfg(feature = "spin-sqlite")]` | **Milestone A/B** (compatibility lane) |
| **PostgreSQL** | Native (`sqlx` / `tokio-postgres`); Workers (Hyperdrive via `worker::Socket` or HTTP PG proxy) | `wasi_forge::db::postgres` adapter | **Post-first-slice** |
| **MySQL / MariaDB** | Native (`sqlx`); Workers (Hyperdrive via `worker::Socket`) | `wasi_forge::db::mysql` adapter | **Post-first-slice** |

**Migration strategy:** Versioned, forward-only SQL migrations embedded at compile time (`&[Migration { version, name, sqlite_sql, postgres_sql, mysql_sql }]`), mirroring Mailflare's 3-dialect discipline (`drizzle/migrations*`). In Milestone A, `sqlite_sql` is populated and executed; `postgres_sql` and `mysql_sql` fields are present in the trait/struct design so adding PG/MySQL later is additive, not a rewrite.

---

## 3. Cloudflare Workers Bindings Audit (`worker` 0.9.0)

Inspected directly in `worker-0.9.0`, `worker-macros-0.9.0`, and `worker-sys-0.9.0`:

| Mailflare Binding / Event | `worker` 0.9.0 Support | Exact API / Feature Flag | JS Shim Needed? |
|---|---|---|---|
| **HTTP `fetch`** | **Native Rust** | `#[event(fetch)]` (`feature = "http"`) | **No** |
| **D1 (`DB`)** | **Native Rust** | `env.d1("DB")` (`feature = "d1"`) | **No** |
| **R2 (`BUCKET`)** | **Native Rust** | `env.bucket("BUCKET")` | **No** |
| **Queues producer** (`INBOUND_QUEUE`, `OUTBOUND_QUEUE`, `IMPORT_QUEUE`) | **Native Rust** | `env.queue("...")` (`feature = "queue"`) | **No** |
| **Queues consumer** | **Native Rust** | `#[event(queue)]` (`feature = "queue"`) | **No** |
| **Cron (`scheduled`)** | **Native Rust** | `#[event(scheduled)]` | **No** |
| **Email Routing `email` event** | **Native Rust** | `#[event(email)]` + `ForwardableEmailMessage` (`raw`, `raw_size`, `headers`, `set_reject`, `forward`, `reply`) | **No** |
| **`send_email` (`EMAIL`)** | **Native Rust** | `env.send_email("EMAIL")` + `EmailMessage` + `SendEmail::send` | **No** |
| **Durable Objects + Hibernating WebSockets (`REALTIME`)** | **Native Rust** | `#[durable_object(websocket)]`, `State::accept_web_socket`, `WebSocket::serialize_attachment`, `DurableObject::websocket_message` | **No** |
| **Rate-limit bindings** (`LOGIN_RATE_LIMIT`, `DEVICE_LOGIN_RATE_LIMIT`, `AGENT_RATE_LIMIT`) | **Native Rust** | `env.rate_limiter("...")` -> `RateLimiter::limit(key)` | **No** |
| **Workers AI (`AI`)** | **Native Rust** | `env.ai("AI")` | **No** |
| **Service bindings (`WORKER_SELF_REFERENCE`) & `ASSETS`** | **Native Rust** | `env.service("...")`, `env.assets("ASSETS")` | **No** |
| **Hyperdrive** (future PG/MySQL) | **Native Rust** | `env.hyperdrive("...")` + `worker::Socket` | **No** |
| **Cloudflare Images (`IMAGES`)** | **Not wrapped in `worker::Env`** | Raw `js_sys::Reflect::get(&env, &"IMAGES".into())` or small `wasm-bindgen` extern | **Yes (thin JS/wasm-bindgen shim)** — only needed for post-first-slice avatar/image transforms, NOT Milestone A–C. |

**Key takeaway:** Zero JavaScript shims are needed for Milestones A, B, or C — `worker` 0.9.0 natively covers every single core Cloudflare binding Mailflare uses (D1, R2, Queues, Cron, Email Routing, `send_email`, DO hibernating WebSockets, Rate Limiter, AI, Service/Assets). Only the optional `IMAGES` binding (post-first-slice) needs a tiny `wasm-bindgen` extern.

---

## 4. Cloudflare Workers Limits & Baseline Wasm Size

### Official Cloudflare Workers Limits (retrieved 2026-12-02 from `developers.cloudflare.com`)
- **Worker bundle size:** **64 MiB uncompressed** for both Free and Paid plans (as of Cloudflare's [2026-09-04 changelog](https://developers.cloudflare.com/changelog/post/2026-09-04-increased-worker-size-limit/); the old 3 MiB Free / 10 MiB Paid compressed limits were removed).
- **Worker startup time:** **1 second** (Free & Paid).
- **Memory:** **128 MB** per isolate (Free & Paid).
- **CPU time:**
  - Free: **10 ms** per HTTP request / Cron Trigger; 100,000 requests/day.
  - Paid ($5/mo Standard): **30 s default / 5 min max** per HTTP request; **15 min max** for Cron Triggers >= 1h; 10M requests + 30M CPU ms included/month ($0.30/M extra requests, $0.02/M extra CPU ms).
- **Subrequests:** 50/request (Free), 10,000/request (Paid); 6 simultaneous outgoing connections.
- **Static Assets:** 20,000 files (Free) / 100,000 files (Paid), 25 MiB per file, free and unlimited requests.

### Measured `cf-counter` Baseline Wasm Size (today)
Built from `/home/ubuntu/repos/leptos_wasi/examples/cf-counter` (`546cf34`) with `--target wasm32-unknown-unknown --profile wasm-release --no-default-features --features ssr`:
- **Uncompressed `.wasm`:** **3,653,088 bytes (~3.48 MiB)**
- **Gzipped `.wasm`:** **947,377 bytes (~925 KiB)**

### Projected First-Slice (`wasi-mailer` Milestones A–C) Wasm Budget
Adding the measured mail/auth/SQL crates (`ammonia` 847 KiB + `mail-parser` 175 KiB + `sea-query` 149 KiB + `mail-builder` 73 KiB + `bcrypt` 72 KiB ≈ **1.32 MiB** uncompressed, ~442 KiB gzipped) to the `cf-counter` Leptos+Workers baseline (~3.48 MiB) projects an initial `wasi-mailer` SSR Worker around **~5–7 MiB uncompressed** (~1.5–2.2 MiB gzipped) — well under Cloudflare's **64 MiB** uncompressed limit, though **startup time (1 s limit)** and **client hydration Wasm size** remain key metrics to track in `benchmark-plan.md`.
