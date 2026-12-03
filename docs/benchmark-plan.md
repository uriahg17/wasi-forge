# Benchmark Plan: Mailflare vs `wasi-mailer` (`wasi-forge`)

> **Measurement rule:** Unmeasured hypotheses (such as "14 ms" vs "2 ms" CPU time) are **not** facts and must never be reported as results. Every claim about CPU time, latency, bundle size, or cost must come from a reproducible run recorded under this plan.

---

## 1. Objectives

Measure and compare `mailflare` (vinext/Vite + React + Drizzle + Node/Workers) against `wasi-mailer` (`wasi-forge` + Leptos SSR/hydration + `worker` 0.9.0) across:
1. **Worker CPU time** (p50, p95, p99 in milliseconds) — directly drives Cloudflare Workers Paid billing ($0.02 / 1M CPU ms) and Free-tier feasibility (10 ms limit).
2. **End-to-end wall-clock latency** (p50, p95, p99 in milliseconds) — cold isolate start and warm requests.
3. **Worker isolate startup time** (ms) — must stay comfortably under Cloudflare's 1,000 ms limit.
4. **Artifact sizes:**
   - Server Worker bundle size (uncompressed & gzipped; Cloudflare limit: 64 MiB uncompressed).
   - Client hydration bundle size (`.wasm` + JS glue + CSS, uncompressed & Brotli/gzipped).
5. **Database work:** D1 query count and rows read per route (ensuring any speedup is real runtime efficiency, not skipped authorization/DB queries).

---

## 2. Benchmark Scenarios (Matched Workloads)

Both systems run against the **same seeded dataset** (e.g., 1 domain, 5 users, 2 shared mailboxes, 500 messages across 80 threads, 50 attachments, identical schema/indexes):

| ID | Route / Event | What It Exercises | Milestone Available |
|---|---|---|---|
| **B1** | `POST /api/auth/login` | JSON parse, D1 user lookup, `bcrypt` verify (matched cost factor!), session insert, `Set-Cookie` | Milestone A |
| **B2** | `GET /inbox` (SSR HTML) | `ep_session` auth, mailbox access check, paginated message query (50 rows), full SSR HTML render | Milestone A |
| **B3** | `GET /api/messages/:id` | Session auth, mailbox permission check, message + attachment metadata lookup, HTML sanitization (`ammonia` vs Mailflare sanitizer) | Milestone A |
| **B4** | `POST /api/messages/send` | Request validation, threading lookup, MIME build, `Sent` persistence, fake `MailTransport` | Milestone B |
| **B5** | Inbound MIME ingest + queue consumer | Raw 25 KiB multipart/alternative + 1 attachment `.eml` read from R2, MIME parse, HTML sanitize, routing rules, D1 insert | Milestone C |
| **B6** | Cold start (`GET /health` or `GET /inbox`) | Isolate instantiation + Wasm module compilation + first request | Milestone A |

---

## 3. Environments & Execution Protocol

### Phase 1 — Local Reproducible Benchmarks (No Live Cloudflare Account Required)
- Run both `mailflare` (`wrangler dev` / local Miniflare) and `wasi-mailer` (`wrangler dev` / local Miniflare, plus `wasi-forge` native server as a reference point) on the same machine.
- Warmup: 100 requests discarded.
- Measurement: 1,000 sequential + 1,000 concurrent (concurrency=10) requests per scenario using `oha` or `wrk`/`hyperfine`.
- Record: p50/p95/p99 wall-clock latency, RSS memory, `.wasm` & JS bundle sizes (`stat` + `gzip -9`), and D1 query count.

### Phase 2 — Live Cloudflare Workers Benchmarks (Gated on User Approval)
- **Requires explicit user approval** and a **throwaway Cloudflare account / subdomain** (never touch production zones or real email).
- Deploy both `mailflare` (pinned commit `81de3a1`) and `wasi-mailer` (tagged milestone commit) to the same Cloudflare account & region, backed by identically seeded D1 databases and R2 buckets.
- Capture Cloudflare **Tail Workers / Workers Trace Events** (`cpuTime`, `wallTime`, `outcome`, cold-start flags) over 500 requests per scenario from a fixed client region.
- Compute monthly cost projection using Cloudflare's published Standard pricing ($0.30 / 1M requests + $0.02 / 1M CPU ms) at 1M, 10M, and 100M requests/month.

---

## 4. Baseline Already Measured (Phase 0)

| Artifact | Profile / Config | Uncompressed | Gzipped |
|---|---|---|---|
| `leptos_wasi/examples/cf-counter` (`546cf34`) | `wasm32-unknown-unknown`, `wasm-release` (`opt-level="z"`, LTO, `panic="abort"`) | `3,653,088 B` (3.48 MiB) | `947,377 B` (925 KiB) |
| Spike delta: `ammonia 4.2.5` | Same | `+867,386 B` | `+285,785 B` |
| Spike delta: `mail-parser 0.11.9` | Same | `+179,320 B` | `+58,397 B` |
| Spike delta: `sea-query 0.32.7` | Same | `+152,769 B` | `+49,794 B` |
| Spike delta: `mail-builder 0.4.4` | Same | `+74,679 B` | `+27,378 B` |
| Spike delta: `bcrypt 0.17.1` | Same | `+73,916 B` | `+29,959 B` |

---

## 5. Regression Budgets (CI-Tracked in `wasi-forge` & `wasi-mailer`)

- Server `.wasm` uncompressed size: alert if > **15 MiB** (hard Cloudflare limit: 64 MiB).
- Client hydration `.wasm` gzipped size: target < **400 KiB** (investigate `wasm-opt -Oz` + `leptos` islands / `wasm_split` if exceeded).
- No benchmark result is reported without: commit SHA, toolchain version, build profile, dataset size, warmup count, sample count, and p50/p95/p99.
