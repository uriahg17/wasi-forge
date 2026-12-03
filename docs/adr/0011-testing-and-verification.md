# ADR 0011: Testing and Verification

- **Status:** Accepted (Phase 1)

## Context
Mailflare's security-critical logic (auth/sessions, mailbox permission scoping, MIME parsing, HTML sanitization, threading, routing rules) must be verified rigorously without waiting on slow `wrangler` loops for every change.

## Decision
1. **Fast native `wasi_forge::testing::TestApp`:**
   - Drives `HandlerCore` directly in-process on native `cargo test` with in-memory `rusqlite`, `MemoryObjectStore`, `MemoryMailTransport`, and `MemoryQueue`.
   - Supports full HTTP request/response assertions (`get`, `post_json`, cookie jar, headers, status) in milliseconds.
2. **Mandatory CI / pre-commit verification gates:**
   - `cargo fmt --check`
   - `cargo clippy --all-targets -- -D warnings`
   - `cargo test`
   - `cargo check --target wasm32-unknown-unknown` (with `getrandom_backend="wasm_js"`)
   - `cargo check --target wasm32-wasip2`
   - Local `wrangler dev` E2E smoke test on Workers milestones.
3. **Property-based & differential testing:**
   - Use `proptest` for parsers, sanitizers, path/key validators, and permission lattices.
   - Run differential tests against Mailflare's `node:test` fixtures for threading, MIME extraction, and search query parsing.
4. **Formal verification (Kani / TLA+ / Lean):**
   - Reserved strictly for high-risk invariants (e.g., mailbox access-control lattice or queue idempotency state machine) where the risk justifies the maintenance cost.

## Consequences
- Fast inner feedback loop on native host with guaranteed Wasm compilation across both targets.
- High confidence in parity with Mailflare on subtle mail/security edge cases.
