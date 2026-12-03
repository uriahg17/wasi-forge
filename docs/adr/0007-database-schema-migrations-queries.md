# ADR 0007: Database, Schema, Migrations, and Queries

- **Status:** Accepted (Phase 1)

## Context
Mailflare runs on Cloudflare D1 (SQLite) in Workers, local SQLite in Node dev, and PostgreSQL/MySQL via `DATABASE_URL`. `sqlx` cannot compile to `wasm32-unknown-unknown` or `wasm32-wasip2`, and `worker::D1Database` is Workers-only.

## Decision
1. **Single `wasi_forge::db::Database` trait:**
   - Core types: `SqlDialect` (`Sqlite`, `Postgres`, `Mysql`), `SqlValue` (`Null`, `Integer`, `Real`, `Text`, `Blob`), `Row`, `FromRow`, and async methods `query`, `query_one`, `execute`, `batch`.
   - Optional `sea-query` (`0.32`, verified on both Wasm targets, ~149 KiB raw / ~49 KiB gz) for dynamic parameterized SQL across all three dialects (`?` vs `$1`).
2. **Drivers:**
   - **Milestone A:** Cloudflare D1 (`worker::D1Database`, `workers` feature), native SQLite (`rusqlite` bundled, `native-sqlite` feature for dev/tests), and Spin SQLite (`spin_sdk::sqlite`, `spin-sqlite` feature for WASI compatibility).
   - **Milestone H (route back to full Mailflare parity):** PostgreSQL and MySQL adapters (`sqlx` on native; Cloudflare Hyperdrive + `worker::Socket` on Workers).
3. **Migrations:**
   - Embedded forward-only SQL migrations: `Migration { version: &'static str, name: &'static str, sqlite_sql: &'static str, postgres_sql: Option<&'static str>, mysql_sql: Option<&'static str> }`.
   - Tracked in a `d1_migrations`-compatible table; never mutate an applied migration.
   - Temporary Milestone A–C limitation (SQLite/D1 only) is explicitly documented; schema types avoid SQLite-only quirks that cannot map cleanly to PG/MySQL.

## Consequences
- Application repositories write SQL/queries once against `wasi_forge::db::Database` and test instantaneously against in-memory `rusqlite` in `cargo test`.
- Adding PostgreSQL and MySQL in Milestone H is strictly additive.
