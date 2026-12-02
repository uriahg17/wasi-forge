# ADR 0001: Relationship to `leptos_wasi`

- **Status:** Accepted (Phase 1)
- **Reference:** `codeitlikemiley/leptos_wasi` (`fix/review-findings` @ `546cf34cade0f483815c3442f6b48d4d2e4e9ed3`, crate `leptos-wasi-runtime` `0.5.5`, MIT)

## Context
`leptos_wasi` provides a production-hardened Leptos SSR + `server_fn` + static-file + request-body-limit + multi-runtime (`wasip2`, `wasip3`, `workers`, `serve`, `aws`, `edge`) HTTP handler, with a strict lint/security bar (`unsafe_code = "forbid"`, `unwrap_used = "deny"`, `missing_docs = "deny"`). However, it only handles HTTP `fetch` and lacks the application primitives `mail-gol` needs (custom API routing alongside SSR, in-process middleware, auth/sessions, authorization, database, object storage, queues, email/cron handlers, and `TestApp`).

Options considered:
1. **Depend on `leptos-wasi-runtime` as an external crate** — forces awkward wrapper layers around `HandlerCore` (which isn't designed for custom API routes + middleware hooks) and splits bug fixes across two repos.
2. **Vendor `leptos_wasi` untouched** — duplicates code without allowing core refactoring.
3. **Absorb `leptos_wasi`'s reusable core into `gol`** (preserving MIT copyright/attribution) and evolve `HandlerCore` cleanly into `gol`.

## Decision
**Absorb `leptos_wasi`'s reusable HTTP/SSR/adapter core directly into `gol`** under the MIT license, preserving its lint/security bar and attribution in `THIRD_PARTY.md`.

## Consequences
- `gol` owns `HandlerCore` directly, enabling unified SSR + `server_fn` + REST API routing, in-process middleware, and non-fetch Workers handlers (`email`, `queue`, `scheduled`, `durable_object`).
- Existing `leptos-wasi-runtime` users are unaffected immediately (`leptos_wasi` remains untouched); once `gol` stabilizes, `leptos-wasi-runtime` can optionally ship a thin compatibility re-export crate backed by `gol` or document a direct migration guide.
- `gol` must remain 100% MIT and contain zero Mailflare-derived (MIT (clean-room; no Mailflare code or assets copied)) code.
