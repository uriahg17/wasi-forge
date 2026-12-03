# ADR 0012: Cloudflare Workers Deployment

- **Status:** Accepted (Phase 1)

## Context
Cloudflare Workers is the primary deployment target for `wasi-mailer`. Track D verified `worker` 0.9.0 against every binding in Mailflare's `wrangler.jsonc` and measured `cf-counter` at `3.48 MiB` uncompressed (`925 KiB` gzipped) against Cloudflare's `64 MiB` uncompressed Worker limit.

## Decision
1. **Use `worker` 0.9.0 (`http`, `d1`, `queue`) directly in `wasi-forge`'s `workers` adapter:**
   - Exports `#[event(fetch)]` (Milestone A), `#[event(email)]` and `#[event(queue)]` (Milestone C), and `#[event(scheduled)]` + `#[durable_object(websocket)]` (Milestone D).
   - Zero JavaScript shims are needed for Milestones A–C (`D1`, `R2`, `Queues`, `Cron`, `Email Routing`, `send_email`, `DurableObject` hibernating WebSockets, `RateLimiter`, `AI`, `Service`, `Assets`, `Hyperdrive` are all natively supported in `worker` 0.9.0).
   - Only the optional `IMAGES` binding (post-first-slice avatars/media) requires a thin `wasm-bindgen` / `js_sys::Reflect` shim if used.
2. **Build & assets pipeline:**
   - Build server Wasm with `worker-build` + `wasm-release` profile (`opt-level = "z"`, LTO, `panic = "abort"`).
   - Build client hydration bundle with `cargo-leptos` and serve static assets via Cloudflare Workers Static Assets (`ASSETS` binding — free, unlimited requests, 25 MiB/file).
3. **Local emulation & safety:**
   - Local Workers testing uses `wrangler dev` (Miniflare) with local D1/R2/Queues.
   - No live Cloudflare deployments, DNS edits, or Email Routing changes without explicit user approval.

## Consequences
- Pure-Rust Worker entrypoint with minimal JS glue (only `wasm-bindgen` bootstrap).
- Bundle size stays well below the 64 MiB limit; startup time (<1 s) and CPU time are tracked via `benchmark-plan.md`.
