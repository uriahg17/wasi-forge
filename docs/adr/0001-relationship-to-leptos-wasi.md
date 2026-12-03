# ADR 0001: Relationship to `leptos_wasi`

- **Status:** Superseded original plan / Accepted (revised)
- **Reference:** `codeitlikemiley/leptos_wasi` (`fix/review-findings` @ `546cf34cade0f483815c3442f6b48d4d2e4e9ed3`, crate `leptos-wasi-runtime` `0.5.5`, MIT)

## Context
`rush` is an independent implementation. `leptos_wasi` provides a production-hardened Leptos SSR + `server_fn` + static-file + request-body-limit + multi-runtime (`wasip2`, `wasip3`, `workers`, `serve`, `aws`, `edge`) HTTP handler and served as a design reference for architecture and the lint/security bar (`unsafe_code = "forbid"`, `unwrap_used = "deny"`). `rush` implements its own application primitives and framework architecture.

## Decision
`rush` is an independent implementation. `leptos_wasi` is a design reference only; no `leptos_wasi` code, including `HandlerCore`, was absorbed. The reference project remains untouched. `rush` independently maintains the lint/security bar `unsafe_code = "forbid"` and `unwrap_used = "deny"`.

## Consequences
- `rush` owns and evolves its own router, middleware, runtime adapters, and application primitives.
- Existing `leptos-wasi-runtime` users are unaffected; `leptos_wasi` remains untouched.
- `rush` remains MIT-licensed and contains no Mailflare-derived code or assets.
