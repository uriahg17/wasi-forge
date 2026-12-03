# ADR 0006: Authorization

- **Status:** Accepted (Phase 1)

## Context
Mailflare enforces role checks (admin vs user) and shared-mailbox permission ranks (`read_only` < `send_on_behalf` < `send_as` < `full_access`), where every message/folder/attachment query must be scoped through accessible mailbox IDs rather than `user_id` alone. `wasi-auth`'s embedded Cedar / SpiceDB stack is heavier than needed for a Workers Wasm bundle and unnecessary for this permission model.

## Decision
1. **Explicit, fail-closed `Authorizer` / `Policy` trait in `wasi_forge::authz`:**
   - Policies are plain Rust types implementing `Policy<Actor, Resource, Action>` returning `Decision::Allow | Decision::Deny(Reason)`.
   - Unauthenticated requests fail closed with `401 Unauthorized`; denied requests fail closed with `403 Forbidden`.
   - No `inventory` macro registration and no external policy engine (Cedar/SpiceDB) in `wasi-forge` core.
2. **Application-owned access scoping (`wasi-mailer`):**
   - `wasi-mailer` defines `MailboxPermission` (`ReadOnly`, `SendOnBehalf`, `SendAs`, `FullAccess`) with a total ordering and helper `accessible_mailbox_ids(db, user_id, min_permission)`.
   - All message, thread, folder, and attachment queries take a validated `MailboxScope` token produced only by the access module (making unscoped queries a compile-time error).
   - Admin-controlled features (branding, multi-account, shared mailboxes, forwarding) use ordinary role/admin policies — no Paymug or paid-tier license checks.

## Consequences
- Zero policy-engine Wasm bloat and zero runtime reflection.
- Compile-time `MailboxScope` typing prevents the classic IDOR bug of querying messages by `message_id` without mailbox ownership verification.
