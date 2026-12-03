# ADR 0010: Errors, Logging, and Tracing

- **Status:** Accepted (Phase 1)

## Context
Application handlers need consistent HTTP status mapping, structured JSON error responses for API routes, safe HTML error pages for SSR routes, and structured logs across Cloudflare Workers (`console_log` / Workers Logs) and native/WASI (`tracing` / `stderr`), without leaking stack traces, SQL queries, or secrets to clients.

## Decision
1. **Typed `ForgeError` (`thiserror` 2):**
   - Core variants: `BadRequest`, `Unauthorized`, `Forbidden`, `NotFound`, `Conflict`, `UnprocessableEntity(ValidationErrors)`, `TooManyRequests`, `PayloadTooLarge`, `Internal`.
   - Application errors implement `Into<ForgeError>` or `HttpError` (`status()`, `code()`, `public_message()`).
   - `Internal` errors log full context server-side (with `request_id`) and return a generic `500 Internal Server Error` body to clients in non-debug builds.
2. **Logging & tracing facade:**
   - Emit structured events via `tracing` (lightweight subscriber on Workers forwarding to `worker::console_log!` / `console_error!`; `tracing-subscriber` JSON/pretty output on native `serve`).
   - Always attach `request_id` from request middleware; never log `SecretString`, `Authorization` headers, or `ep_session` cookies.

## Consequences
- Uniform error contract across REST endpoints, `server_fn`s, and SSR pages.
- Zero `unwrap()`/`panic!()` in request paths (enforced by workspace Clippy lints).
