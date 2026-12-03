# Local Benchmark Results (`wasi-mailer` Milestones A–C)

- **Date:** 2026-12-02
- **Revisions:** `wasi-forge` `bff2b9d`, `wasi-mailer` `d4be190`
- **Command:** `cargo run --release --example bench_local` (inside `/home/ubuntu/repos/wasi-mailer`)
- **Environment:** Native Linux `x86_64`, `rustc 1.99.1`, release profile, in-memory SQLite (`rusqlite`), `MemoryObjectStore`, `MemoryQueue`, in-process `wasi_forge::testing::TestApp` (no TCP/network I/O).
- **Important caveat:** These are **local native x86_64 in-process timings**, NOT Cloudflare Workers Wasm/V8 isolate CPU timings or live D1/R2 network latencies. Do not extrapolate them as Cloudflare Workers CPU claims without running the live Workers benchmark in `benchmark-plan.md`.

## Measured Latencies

| Benchmark | N | p50 | p95 | p99 | mean |
|---|---:|---:|---:|---:|---:|
| `GET /health` | 200 | 3 us | 3 us | 4 us | 3 us |
| `GET /api/folders` | 200 | 58 us | 73 us | 85 us | 59 us |
| `GET /api/messages?folder=inbox` | 200 | 74 us | 93 us | 100 us | 75 us |
| `GET /api/messages/:id (+ammonia)` | 200 | 57 us | 64 us | 76 us | 57 us |
| `GET /inbox (SSR HTML)` | 200 | 114 us | 144 us | 151 us | 116 us |
| `ammonia sanitize (~10 KiB HTML)` | 200 | 374 us | 420 us | 459 us | 373 us |
| `mail-builder MIME assembly` | 200 | 2 us | 2 us | 3 us | 2 us |
| `inbound ingest + parse + persist` | 100 | 52 us | 69 us | 222 us | 55 us |

## Wasm Artifact Size (`wasm-release`)

- `target/wasm32-unknown-unknown/wasm-release/wasi_mailer.wasm`: **3,242,023 B (3.09 MiB)** uncompressed / **870,545 B (850 KiB)** gzipped (4.8% of Cloudflare Workers' 64 MiB uncompressed limit).
