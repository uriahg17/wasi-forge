# ADR 0004: Routing and Middleware

- **Status:** Accepted (Phase 1)

## Context
Mailflare serves both SSR HTML pages and 205 JSON/REST/JMAP API endpoints, plus a `/api/realtime` WebSocket upgrade route. `leptos_wasi` dispatches `server_fn`s, static files, and Leptos SSR via `routefinder`; it served only as a design reference, not as a source of copied code. `wasi-http-middleware`'s benchmarks show severe p99 latency regressions when composing separate WASI guest middleware components, and `laravel-rust`'s `inventory` route auto-registration breaks on Wasm.

## Decision
1. **Unified explicit router in `HandlerCore`:** Implement an independent `routefinder`-based dispatcher, informed by the `leptos_wasi` design reference, to register:
   - Custom HTTP API routes (method + path pattern -> typed async handler with `Json<T>`, `Query<T>`, `Path<T>`, `CookieJar`, `Auth<U>` extractors and `IntoResponse`).
   - Leptos `server_fn` endpoints.
   - Leptos SSR routes (with static assets served by the platform in Workers/Spin and by `wasi-forge` in native dev).
   - All routes registered explicitly in Rust (zero `inventory` / linker-section magic).
2. **In-process async middleware pipeline:** Implement a lightweight `Middleware` trait (`async fn handle(&self, req: Request<Bytes>, next: Next<'_>) -> Response<Body>`) running inside the same Wasm instance. Built-in first-slice middleware:
   - Request ID propagation (`x-request-id`).
   - Security headers (`X-Content-Type-Options`, `X-Frame-Options`, `Referrer-Policy`, `CSP`).
   - Origin/Referer CSRF verification for cookie-authenticated mutations.
   - Session loader populating `VerifiedSession` into `http::Extensions`.

## Consequences
- Zero cross-component WASI hop overhead.
- Same middleware and extractors protect both REST APIs and Leptos SSR/server functions.
- Dead-code elimination works cleanly for Wasm size.
