# Mailflare Capability Inventory

- **Reference repository:** `https://github.com/hexuria/mailflare` (fork of `hieunc229/mailflare`)
- **Branch & Commit SHA:** `fix/admin-mail-search-provider` @ `81de3a136e72d4ad122b64e9efff006424be4fd8`
- **Licence:** MIT (clean-room; no Mailflare code or assets copied) (`LICENSE`)
- **Scale verified:** 57 Drizzle tables in `src/db/schema/index.ts` (plus FTS5 virtual table `messages_fts` in `drizzle/migrations/0030_*.sql`), 205 API route files under `src/app/api/`, 97 `node:test` files under `tests/*.test.mjs`, 2 Playwright E2E files under `tests/e2e/`, 86 SQLite migrations (`drizzle/migrations/`), 8 PostgreSQL migrations (`drizzle/migrations-pg/`), 8 MySQL migrations (`drizzle/migrations-mysql/`), 34 UI locales (`src/lib/i18n/locales.ts`, 3 RTL: `ar`, `ur`, `fa`).

> **Licensing note:** This document is a specification inventory only. `wasi-mailer` will be licensed MIT (clean-room; no Mailflare code or assets copied) as a derivative port. `wasi-forge` must remain MIT-licensed and contain zero code derived from Mailflare.

---

## Summary Matrix

| # | Capability | First Slice? | Porting Complexity | Security / Correctness Risk | Performance Sensitivity |
|---|---|---|---|---|---|
| 1 | Auth, sessions, MFA, passkeys, device keys, reset, Turnstile, rate limits | Partial (login/logout/sessions in Milestone A; MFA/passkeys/device keys/reset/Turnstile later) | High (full); Low-Med (Milestone A) | Critical | High (session check on every req; bcrypt cost 12 on login) |
| 2 | Authorization & access control (incl. shared mailboxes) | Partial (owner mailbox access + role checks in Milestone A; shared mailboxes later) | Medium | Critical | High (every message/mailbox query) |
| 3 | Domains, mailboxes, aliases, folders, threads, messages, attachments | Yes (read path in Milestone A; CRUD & admin later) | Medium | High | High (inbox list, thread fetch, unread counts) |
| 4 | Inbound pipeline (Email Routing, MIME preflight/parse, routing rules, spam, storage) | Milestone C (MIME parse, routing, storage, queue); spam later | High | Critical | High (25 MiB MIME preflight/parse in Worker memory/CPU) |
| 5 | Outbound pipeline (per-domain providers, scheduling, DKIM, system mail) | Milestone B (provider trait + fake provider + persistence); CF/Resend/SES later | High | High | Medium |
| 6 | Webhooks & retries, SNS & Svix verification | Later | Medium | Critical | Low-Med |
| 7 | JMAP (incl. change log & retention) | Later | High | High | Medium-High |
| 8 | Composer, rich text, HTML sanitising, remote-image proxy, read tracking, unsubscribe | Partial (HTML sanitising in Milestone A read path; composer/drafts in Milestone B; proxy/tracking/unsubscribe later) | High | Critical (XSS, SSRF) | Medium |
| 9 | Contacts, search (FTS5 & triggers), templates | Later | Medium | Medium | High (search latency) |
| 10 | Realtime (`RealtimeHub` Durable Object) | Later | Medium | High (origin + session auth) | Medium (hibernating WS) |
| 11 | Queues & both crons | Partial (queue abstraction in Milestone C; crons later) | Medium | High (idempotency, retries) | Medium |
| 12 | Calendar, booking, follow-ups, Web Push & native push | Later | High | Medium-High | Low |
| 13 | Drive & shared files | Later | Medium | High (public share gating) | Medium (multipart uploads) |
| 14 | AI agents, agent queue, MCP server | Later | High | High (prompt/tool safety, SSRF) | Medium (streaming) |
| 15 | Imports (IMAP, Gmail Takeout, `.eml`, `.mbox`), backups/restore, export | Later | High | High (passwords in queue, FK order) | High (chunked memory/CPU) |
| 16 | Public API (`/api/v1/*`), API keys, audit logs, admin | Later | Medium | High | Medium |
| 17 | Internationalisation (34 languages, RTL) | Later (English first; i18n architecture planned early) | Low-Med | Low | Low (non-en loaded as static assets) |
| 18 | Multi-database behaviour & object-storage backends | Partial (D1/SQLite + R2/local in first slice; PG/MySQL/B2/S3 later) | High | High | High |
| 19 | Node/Docker runtime & SMTP server | Native server adapter in `wasi-forge` from Phase 2; SMTP listener later | High | High (SPF/DKIM/DMARC) | Medium |
| 20 | Licensing, branding, self-update | **Dropped (licensing/self-update); branding/multi-account/sharing/forwarding unlocked by default** | Low | Low | Low |
| 21 | Deployment & operations | Yes (local `wrangler dev` + templates in Milestone A) | Medium | Medium | Low |

---

## Detailed Capability Inventory

### 1. Authentication, Sessions, MFA, Passkeys, Device Keys, Password Reset, Turnstile, Login Rate Limiting

- **Where it lives:** `src/lib/auth/` (`session.ts`, `cookies.ts`, `password.ts`, `mfa.ts`, `totp.ts`, `recovery-codes.ts`, `login-challenge.ts`, `password-reset.ts`, `device-keys.ts`, `turnstile.ts`, `rate-limit.ts`, `origin.ts`, `webauthn/`), `src/app/api/auth/` (21 routes), `src/app/api/devices/` (2 routes).
- **What the user sees:** Login/setup pages, session management ("sign out everywhere"), TOTP QR enrolment + recovery codes, passkey registration/login/recovery links, password reset flow, mobile device key management under Settings -> Security.
- **External services:** Cloudflare Turnstile (`challenges.cloudflare.com/turnstile/v0/siteverify`), outbound email provider for password reset links via `sendSystemEmail`.
- **Cloudflare-specific dependencies:** `LOGIN_RATE_LIMIT` (20/60s, ns `1001`), `DEVICE_LOGIN_RATE_LIMIT` (10/60s, ns `1003`) rate-limit bindings; Web Crypto (`crypto.subtle` for SHA-256 session hashing, HMAC-SHA1 TOTP); `bcryptjs` (cost 12, pure JS).
- **Tables touched:** `users`, `sessions`, `login_challenges`, `mfa_recovery_codes`, `password_reset_tokens`, `passkey_credentials`, `webauthn_challenges`, `passkey_enrollment_grants`, `auth_step_ups`, `api_keys` (`kind = 'device'`).
- **Existing tests:** `account-password-race.test.mjs`, `password-change-race.test.mjs`, `password-enrollment.test.mjs`, `password-reset-email.test.mjs`, `password-reset-race.test.mjs`, `passkey-auth-db.test.mjs`, `step-up-grant-race.test.mjs`, `landing-account-auth.test.mjs`, `tests/e2e/passkeys.spec.ts`.
- **First slice:** Milestone A includes email+password login, logout, `ep_session` HTTP-only cookie + Bearer header, SHA-256 hashed session tokens in `sessions`, and CSRF origin check (`hasValidSessionMutationOrigin`). Passwordless sentinel (`!passkey-only`) is rejected on password check. MFA, passkeys, device keys, password reset, Turnstile, and rate-limit bindings are deferred to later milestones.
- **Porting complexity:** Low-Medium for Milestone A; High for WebAuthn/passkeys and step-up grants.
- **Security/correctness risk:** Critical. Session token hashing, timing-safe comparisons, session invalidation on password/MFA change (`deleteUserSessions` revokes sessions + device keys), race conditions on password reset/change, and origin checks must never be weakened.
- **Performance sensitivity:** High. Session lookup runs on every authenticated request. Bcrypt cost 12 is intentionally expensive (~50-250ms CPU in JS/Wasm) and must be excluded from or isolated in CPU benchmarks.

### 2. Authorization and Access Control (Including Shared Mailboxes)

- **Where it lives:** `src/lib/api/auth.ts`, `src/lib/api/key-auth.ts`, `src/lib/auth/admin.ts`, `src/lib/mailboxes/access.ts`, `src/lib/mailboxes/settings-access.ts`.
- **What the user sees:** Role-based admin UI (`admin` vs `user`, `isPrimaryAdmin`, granular `canManageMailboxes`, `canManageDomains`, `canManageUsers`), per-user app toggles (`calendarEnabled`, `driveEnabled`), shared mailbox delegation (`read_only` < `send_on_behalf` < `send_as` < `full_access`), scoped API keys.
- **External services:** None (except license entitlement check for `canShareMailboxes` / `canManageAccounts`).
- **Cloudflare-specific dependencies:** None.
- **Tables touched:** `users`, `mailboxes`, `mailbox_access`, `api_keys`, `mcp_key_mailboxes`, `license_settings`.
- **Existing tests:** `current-user-permission-reset.test.mjs`, `domain-routing-permissions.test.mjs`, `mailbox-identity-scope.test.mjs`, `mailbox-settings-management.test.mjs`.
- **First slice:** Milestone A implements `require_session_user` (returning clean 401, fixing Mailflare's legacy `requireUser` 500 quirk) and `list_accessible_mailbox_ids` / `get_mailbox_access_level` for owned mailboxes. Shared mailboxes and API key scopes come later.
- **Porting complexity:** Medium.
- **Security/correctness risk:** Critical. Every message query must scope by accessible mailbox IDs, never `userId` directly.
- **Performance sensitivity:** High (runs on every mailbox/message request).

### 3. Domains, Mailboxes, Aliases, Folders (Mostly Virtual), Threads, Messages, Attachments

- **Where it lives:** `src/lib/domains/`, `src/lib/mailboxes/`, `src/lib/folders/`, `src/lib/messages/`, `src/lib/email/threading.ts`, `src/lib/email/thread-lookup.ts`, `src/lib/email/thread-view.ts`, `src/lib/email/attachments.ts`, `src/lib/email/attachment-risk.ts`, `src/app/api/{domains,mailboxes,folders,messages}/` (39 routes).
- **What the user sees:** Sidebar with virtual folders (`received`/Inbox, `sent`, `draft`, `spam`, `trash`, `archived`, plus `starred` and `snoozedUntil` views) and user-created `folders`; message list (flat or `group=thread` conversation view with `threadMessageIds`); message detail with headers, sanitized HTML/plain body, quoted-text folding, and attachment metadata/download with risk warning modal (HTTP 409 unless acknowledged).
- **External services:** Cloudflare Zones / DNS / Email Routing API (`src/lib/cloudflare-api.ts`) for domain/mailbox lifecycle; optional Resend / AWS SES APIs for provider setup.
- **Cloudflare-specific dependencies:** `CF_TOKEN` / `CF_API_KEY` calls to Cloudflare REST API; `BUCKET` (R2) for attachments and raw MIME.
- **Tables touched:** `domains`, `mailboxes`, `mailbox_aliases`, `auto_reply_deliveries`, `folders`, `messages`, `message_attachments`, `shared_attachment_links`.
- **Existing tests:** `account-alias-selection.test.mjs`, `attachment-risk.test.mjs`, `conversation-page.test.mjs`, `domain-add-retry.test.mjs`, `domain-receiving-status.test.mjs`, `folder-client-cache.test.mjs`, `inline-content-type.test.mjs`, `manual-dns-checks.test.mjs`, `message-action-redirect.test.mjs`, `message-actions-overflow.test.mjs`, `message-detail-cache.test.mjs`, `message-details.test.mjs`, `message-list-unread.test.mjs`, `message-selection-navigation.test.mjs`, `message-thread-cache.test.mjs`, `messages-route-performance.test.mjs`, `permanent-delete.test.mjs`, `recipient-display.test.mjs`, `thread-lookup.test.mjs`.
- **First slice:** Milestone A delivers folder navigation (virtual + custom folders), message list (paginated, unread counts), message detail, and attachment metadata from seeded fixtures in D1/SQLite. Threading write-path is Milestone B/C; domain/mailbox Cloudflare provisioning is later.
- **Porting complexity:** Medium.
- **Security/correctness risk:** High (mailbox scoping, attachment risk checks including ZIP central directory bounded inspection, permanent delete vs trash retention).
- **Performance sensitivity:** High (primary hot path of the entire application; see `messages-route-performance.test.mjs`).

### 4. Inbound Pipeline (Email Routing, MIME Preflight & Limits, Parsing, Routing Rules, Spam Scoring, Storage)

- **Where it lives:** `worker.ts` (`email()` and `queue()`), `src/lib/email/incoming.ts`, `inbound.ts`, `inbound-limits.ts`, `inbound-attachments.ts`, `mime-preflight.ts`, `parse.ts`, `routing.ts`, `account-forwarding.ts`, `provider-intake.ts`, `provider-trace.ts`, `intake.ts`, `raw-sweeper.ts`, `src/lib/spam/` (`engine.ts`, `weights.ts`, `analyzers/`, `settings.ts`, `impersonation.ts`).
- **What the user sees:** Incoming mail delivered to Inbox/custom folder/Spam/Trash, domain-level catch-all/forward/reject rules, mailbox-level inbox filter rules, authentication badges (SPF/DKIM/DMARC), spam scoring and user spam feedback.
- **External services:** Optional Spamhaus DQS (ZEN, DBL), abuse.ch URLhaus, RDAP domain age, DoH resolver.
- **Cloudflare-specific dependencies:** Cloudflare Email Routing `email(message, env, ctx)` handler (`message.rawSize`, `message.raw`, `message.headers`, `message.setReject()`, `message.forward()`), `BUCKET` (R2 raw MIME + `spam-cache/`), `INBOUND_QUEUE`.
- **Tables touched:** `domains`, `mailboxes`, `mailbox_aliases`, `routing_rules`, `messages`, `message_attachments`, `contacts`, `spam_token_stats`, `spam_reputation`, `spam_feedback`, `app_settings`.
- **Existing tests:** `authentication-details.test.mjs`, `domain-routing-rule-validation.test.mjs`, `inbound-hardening.test.mjs`, `inbound-key.test.mjs`, `intake-signature.test.mjs`, `mime-bounds.test.mjs`, `spam-intelligence.test.mjs`.
- **First slice:** Milestone C covers raw MIME ingestion, 25 MiB + attachment preflight limits, pure-Rust MIME parsing, two-scope routing rules (preserving the 3-phase `domain` scope: reject -> exact mailbox/alias -> forward/store catch-all; and post-delivery `mailbox` scope), message & attachment persistence, and queue processing/retries. Spam scoring engine and external intelligence come later.
- **Porting complexity:** High.
- **Security/correctness risk:** Critical. Untrusted MIME bombs, header injection, forwarding loops (`X-Mailflare-Forwarded` HMAC), spoofing `Authentication-Results`, and routing rule precedence.
- **Performance sensitivity:** High. Parsing up to 25 MiB raw MIME inside Workers 128 MiB RAM and CPU limits.

### 5. Outbound Pipeline (Per-Domain Providers, Scheduling, DKIM, System Mail)

- **Where it lives:** `src/lib/email/send.ts`, `sender.ts`, `outbound-provider.ts`, `resend-api.ts`, `scheduled.ts`, `system-mail.ts`, `cloud-attachment-utils.ts`, `src/lib/aws/` (`sigv4.ts`, `ses.ts`), `src/app/api/send/route.ts`, `src/app/api/drafts/` (4 routes).
- **What the user sees:** Sending mail (immediate, undo-send window 0/5/10/15/30s, or scheduled send), per-domain sending provider selection (`none | cloudflare | resend | ses`), Cloudflare 5 MiB attachment link fallback, system emails (password reset).
- **External services:** Cloudflare Email Sending (`EMAIL` binding or REST API), Resend REST API, AWS SESv2 API (hand-rolled SigV4).
- **Cloudflare-specific dependencies:** `send_email` binding `EMAIL`, `OUTBOUND_QUEUE` (for undo-send/scheduled delivery), `BUCKET` (cloud attachment fallback links).
- **Tables touched:** `domains`, `mailboxes`, `messages`, `message_attachments`, `outbound_jobs`, `shared_attachment_links`, `user_compose_preferences`, `app_settings`.
- **Existing tests:** `aws-credentials-panel.test.mjs`, `compose-preferences.test.mjs`, `email-address-quoting.test.mjs`, `provider-aws-resend.test.mjs`, `reply-recipients.test.mjs`, `schedule-past.test.mjs`, `send-notice.test.mjs`, `send-view-status.test.mjs`, `sender-check-notice.test.mjs`.
- **First slice:** Milestone B covers composer, drafts, sending through a provider trait with a fake/recording provider, outbound persistence (`messages` + `outbound_jobs`), and threading. Real Cloudflare/Resend/SES providers and DKIM signing come after Milestone C.
- **Porting complexity:** High (especially MIME assembly, AWS SigV4, provider quirks on `providerMessageId`).
- **Security/correctness risk:** High (header injection, recipient splitting via `splitEmailAddressList`, sender identity verification, credential storage).
- **Performance sensitivity:** Medium.

### 6. Webhooks and Retries, SNS and Svix Signature Verification

- **Where it lives:** `src/lib/email/webhooks.ts`, `src/lib/email/svix.ts`, `src/lib/aws/sns.ts` (and `src/app/api/inbound/{resend,ses}/route.ts`), `src/app/api/webhooks/` (5 routes).
- **What the user sees:** Outbound webhook configuration, delivery logs, manual retry; inbound Resend/SES provider webhooks.
- **External services:** User-configured HTTPS webhook endpoints; Resend (Svix); AWS SNS/S3.
- **Cloudflare-specific dependencies:** `OUTBOUND_QUEUE` (retries with `delaySeconds` backoff).
- **Tables touched:** `webhooks`, `webhook_deliveries`, `app_settings`.
- **Existing tests:** `sns-signature.test.mjs`, `provider-aws-resend.test.mjs`, `intake-signature.test.mjs`.
- **First slice:** Deferred (post-Milestone C).
- **Porting complexity:** Medium.
- **Security/correctness risk:** Critical (SSRF on webhook URLs — must enforce `https://`, public host, no redirects; HMAC-SHA256 Svix verification; X.509/RSA SNS signature verification).
- **Performance sensitivity:** Low-Medium.

### 7. JMAP (Including Change Log and Retention)

- **Where it lives:** `src/lib/jmap/` (`handler.ts`, `ids.ts`, `email-query.ts`, `email-objects.ts`, `emails.ts`, `email-import-utils.ts`, `changes.ts`), `src/app/jmap/[[...segments]]/`, `src/app/.well-known/jmap/`.
- **What the user sees:** Standards-compliant JMAP server (RFC 8620 / 8621) for mobile/desktop mail clients, authenticated via `jmap`-scoped API/device keys.
- **External services:** None.
- **Cloudflare-specific dependencies:** `BUCKET` (JMAP blob uploads `jmap-uploads/` and downloads), daily cron for 30-day change retention (`runJmapChangeRetention`).
- **Tables touched:** `jmap_mailbox_revisions`, `jmap_changes`, `jmap_change_floor` (trigger-maintained, excluded from backups), `messages`, `folders`, `mailboxes`, `mailbox_aliases`, `api_keys`.
- **Existing tests:** `jmap-batch-limit.test.mjs`, `jmap-capabilities.test.mjs`, `jmap-email-import.test.mjs`, `jmap-request-memo.test.mjs`.
- **First slice:** Deferred (later milestone). Note: `handler.ts` is already framework-free in Mailflare — good model for `wasi-forge`.
- **Porting complexity:** High.
- **Security/correctness risk:** High (must never silently drop unsupported `Email/query` header filters per RFC 8620 §5.5; access fingerprint invalidation on sharing changes).
- **Performance sensitivity:** Medium-High (per-request read memoization `ctx.memo`).

### 8. Composer, Rich Text, HTML Sanitising, Remote-Image Proxy, Read Tracking, Unsubscribe

- **Where it lives:** `src/components/compose/`, `src/lib/compose/`, `src/lib/email/html.ts`, `reply-content-utils.ts`, `unsubscribe.ts`, `src/lib/remote-images/`, `src/lib/tracking/`, `src/app/api/{remote-images,i,templates}/`.
- **What the user sees:** Rich-text composer, reply/forward with quoted-text folding, safe HTML email rendering (sanitized HTML + CSS), remote image privacy gate (`ask | new_sender | allow`) via proxy, optional open-tracking pixel (`/api/i/<token>.gif`), one-click RFC 8058 unsubscribe.
- **External services:** Remote image hosts (fetched by proxy).
- **Cloudflare-specific dependencies:** Optional `IMAGES` binding; custom tracking domains in `domain_tracking_hosts`; Apple ASN detection on `request.cf`.
- **Tables touched:** `messages`, `message_tracking`, `domain_tracking_hosts`, `message_opens`, `user_compose_preferences`.
- **Existing tests:** `compose-insert-link.test.mjs`, `email-html.test.mjs`, `image-response-cache.test.mjs`, `read-tracking.test.mjs`, `remote-images-fetch.test.mjs`, `remote-images-reader.test.mjs`, `remote-images-route.test.mjs`, `unsubscribe.test.mjs`.
- **First slice:** HTML sanitising is required in **Milestone A** (safe rendering of HTML email bodies in message detail). Plain/basic HTML composer + drafts are **Milestone B**. Remote-image proxy, read tracking, and unsubscribe are deferred.
- **Porting complexity:** High (HTML/CSS sanitising uses `dompurify` + `parse5` + `css-tree` in TS; Rust uses `ammonia` + custom CSS/CID rewriting).
- **Security/correctness risk:** Critical (stored XSS in HTML email viewer; SSRF and IP leakage in remote-image proxy).
- **Performance sensitivity:** Medium.

### 9. Contacts, Search (FTS5 and Triggers), Templates

- **Where it lives:** `src/lib/contacts/`, `src/lib/search/` (`conditions.ts`, `query-utils.ts`), `src/app/api/{contacts,templates}/`.
- **What the user sees:** Auto-populated + manual contacts autocomplete, Gmail-style search grammar (`from:`, `to:`, `has:attachment`, `is:unread`, etc.), reusable email templates.
- **External services:** None.
- **Cloudflare-specific dependencies:** D1/SQLite FTS5 (`messages_fts` + 3 sync triggers; PG/MySQL fall back to `LIKE` / `pg_trgm`). Note: `wrangler d1 export` fails on FTS5 virtual tables.
- **Tables touched:** `contacts`, `email_templates`, `messages`, `messages_fts` (virtual).
- **Existing tests:** `import-contact-failure.test.mjs`, `database-dialects.test.mjs`.
- **First slice:** Deferred (search is a dedicated post-slice milestone; contacts/templates follow).
- **Porting complexity:** Medium.
- **Security/correctness risk:** Medium (FTS5 query syntax injection / escaping; LIKE escaping).
- **Performance sensitivity:** High (interactive search latency).

### 10. Realtime (`RealtimeHub` Durable Object)

- **Where it lives:** `src/lib/realtime/hub.ts`, `revision.ts`, `utils.ts`, `worker.ts` (`/api/realtime`), `server/runtime/realtime.ts`.
- **What the user sees:** Live inbox updates on new mail and agent drafts without polling; revision ping/pong reconciliation after reconnect.
- **External services:** None.
- **Cloudflare-specific dependencies:** Durable Object `REALTIME` (`RealtimeHub`, `new_sqlite_classes` migration `v1`, hibernating WebSockets via `ctx.acceptWebSocket` / `serializeAttachment` / `webSocketMessage`).
- **Tables touched:** Reads `messages` / revision state via `getUserMailRevision`.
- **Existing tests:** None dedicated in `tests/*.test.mjs` (noted as gap in `docs/notes/vinext-migration-report.md`).
- **First slice:** Deferred (post-Milestone C).
- **Porting complexity:** Medium.
- **Security/correctness risk:** High (WebSocket upgrade must validate `Origin` and authenticate session cookie before forwarding to per-user DO).
- **Performance sensitivity:** Medium (hibernation avoids idle duration billing on Workers).

### 11. Queues and Both Crons

- **Where it lives:** `worker.ts` (`queue()`, `scheduled()`), `worker-utils.ts`, `server/runtime/{queue.ts,scheduler.ts}`, `wrangler.jsonc`.
- **What the user sees:** Background processing for inbound mail, scheduled/undo-send outbound mail, webhook retries, import chunks, AI agent draft jobs; daily (`0 2 * * *`) backups/retention/sweeps and 5-minute (`*/5 * * * *`) reminders/maintenance.
- **External services:** None directly.
- **Cloudflare-specific dependencies:** Three Cloudflare Queues (`mailflare-inbound`, `mailflare-outbound`, `mailflare-agent`); two Cron Triggers (`0 2 * * *`, `*/5 * * * *`); `ctx.waitUntil()`.
- **Tables touched:** All job/retention tables (`outbound_jobs`, `webhook_deliveries`, `import_jobs`, `agent_jobs`, `follow_ups`, `calendar_events`, `messages`, `drive_items`, `users`, `jmap_changes`, `backups`).
- **Existing tests:** Covered indirectly via `follow-ups.test.mjs`, `calendar-reminders.test.mjs`, `import-staging.test.mjs`.
- **First slice:** Milestone C introduces the `wasi-forge` queue abstraction for inbound mail processing; crons and other queue job types follow in later milestones.
- **Porting complexity:** Medium.
- **Security/correctness risk:** High (idempotent job claiming, conditional updates to prevent duplicate reminders/sends, retry/DLQ semantics).
- **Performance sensitivity:** Medium (`max_batch_timeout: 1` on outbound for undo-send responsiveness; `max_batch_size: 1` on agent).

### 12. Calendar, Booking, Follow-Up Reminders, Web Push and Native Push

- **Where it lives:** `src/lib/calendar/`, `src/lib/booking/`, `src/lib/follow-ups/`, `src/lib/push/` (`server.ts`, `native.ts`, `native-crypto.ts`, `relay.ts`), `src/app/api/{calendar,booking,follow-ups,push,mobile}/`.
- **What the user sees:** Calendar events with recurring expansion & push reminders, public booking pages (`/api/public/...`), unanswered-send follow-up reminders pinned above inbox, Web Push (VAPID) and iOS APNs native push (direct or via `mailflare-relay`, P-256 payload encryption).
- **External services:** Web Push endpoints (RFC 8291/8292), Apple APNs (`api.push.apple.com`), optional `APNS_RELAY_URL`.
- **Cloudflare-specific dependencies:** 5-minute cron for reminders; Web Crypto P-256 ECDH/AES-GCM for push encryption.
- **Tables touched:** `calendar_events`, `booking_events`, `follow_ups`, `push_subscriptions`, `push_devices`.
- **Existing tests:** `apns-key-import.test.mjs`, `calendar-confirmation.test.mjs`, `calendar-reminders.test.mjs`, `follow-ups.test.mjs`, `mobile-sync-push.test.mjs`, `push-devices-migration.test.mjs`, `push-relay.test.mjs`, `pwa-app-badge.test.mjs`.
- **First slice:** Deferred (non-core mail / later milestones).
- **Porting complexity:** High.
- **Security/correctness risk:** Medium-High (VAPID/APNs keys, E2E push encryption, public booking validation).
- **Performance sensitivity:** Low.

### 13. Drive and Shared Files

- **Where it lives:** `src/lib/drive/`, `src/app/api/drive/` (13 routes), `src/app/api/shared-files/route.ts`.
- **What the user sees:** Personal cloud drive with folders, multipart uploads, trash retention, and expirable public share links; shared attachment links.
- **External services:** S3/B2 if configured instead of R2.
- **Cloudflare-specific dependencies:** `BUCKET` multipart upload API; daily cron `runDriveTrashRetention`.
- **Tables touched:** `drive_items`, `drive_upload_parts`, `drive_shares`, `shared_attachment_links`.
- **Existing tests:** None dedicated in `tests/*.test.mjs`.
- **First slice:** Deferred (non-mail product).
- **Porting complexity:** Medium.
- **Security/correctness risk:** High (public share link revocation when parent message is trashed/spammed or mailbox disabled; path/size limits).
- **Performance sensitivity:** Medium (streaming large uploads).

### 14. AI Agents, Agent Queue, MCP Server

- **Where it lives:** `src/lib/agent/`, `src/lib/ai/`, `src/lib/mcp/`, `src/app/api/agent/` (13 routes), `src/app/mcp/`.
- **What the user sees:** AI email assistant chat, compose review, automatic agent draft jobs with send-approval workflow, Model Context Protocol (`/mcp`) server for external AI tools.
- **External services:** Cloudflare Workers AI (`env.AI`) or OpenAI-compatible endpoints (`AI_BASE_URL`, `AI_API_KEY`, `AI_MODEL`).
- **Cloudflare-specific dependencies:** `AI` binding (`remote: true`), `AGENT_QUEUE`, `AGENT_RATE_LIMIT` (120/60s, ns `1002`), 5-minute `runAgentMaintenance`.
- **Tables touched:** `mailbox_agent_settings`, `ai_usage`, `agent_conversations`, `agent_chat_messages`, `agent_jobs`, `agent_draft_metadata`, `agent_send_approvals`, `mcp_key_mailboxes`.
- **Existing tests:** `agent-draft-actions.test.mjs`, `agent-email-tools.test.mjs`, `agent-openai-parameters.test.mjs`, `agent-tool-schemas.test.mjs`, `compose-ai-review-behavior.test.mjs`, `mcp-host-validation.test.mjs`, `workers-ai-stream.test.mjs`.
- **First slice:** Deferred (non-core product).
- **Porting complexity:** High.
- **Security/correctness risk:** High (host validation on MCP, scoped mailbox access, explicit send approvals, prompt injection from untrusted mail).
- **Performance sensitivity:** Medium (SSE streaming responses).

### 15. Imports (IMAP, Gmail Takeout, `.eml`, `.mbox`), Backups and Restore, Export

- **Where it lives:** `src/lib/import/`, `src/lib/backups/`, `src/lib/export/`, `src/app/api/{import,backups,export}/` (11 routes).
- **What the user sees:** Background import jobs from IMAP servers (adaptive chunking, `RFC822.SIZE` pipelining) or uploaded `.eml`/`.mbox`/Gmail Takeout; scheduled & manual JSON database backups to R2 with full restore; mailbox export.
- **External services:** External IMAP servers (TCP/TLS — requires Workers `cloudflare:sockets` or native TCP).
- **Cloudflare-specific dependencies:** `OUTBOUND_QUEUE` (for `import.run` chunks), `BUCKET` (`import-jobs/<id>/<n>.bin` staging + backup blobs), daily cron (`runScheduledDatabaseBackup`), 5-minute cron (`sweepImportJobs`).
- **Tables touched:** `import_jobs` (`INTERNAL_TABLES`), `backup_settings`, `backups`, plus all backed-up tables in FK order (`BACKUP_TABLES`).
- **Existing tests:** `backup-restore-passkeys.test.mjs`, `backup-table-list.test.mjs`, `gmail-takeout-import.test.mjs`, `imap-chunk-size.test.mjs`, `imap-fetch.test.mjs`, `imap-import-batch.test.mjs`, `import-contact-failure.test.mjs`, `import-message-hints.test.mjs`, `import-staging.test.mjs`.
- **First slice:** Deferred (post-Milestone C).
- **Porting complexity:** High (IMAP client over Workers sockets, streaming mbox/takeout parsing, FK-ordered backup/restore).
- **Security/correctness risk:** High (IMAP passwords ride queue messages and must never hit DB; backup restore must keep older formats restorable and respect FK order).
- **Performance sensitivity:** High (adaptive chunking specifically exists to avoid Workers resource-limit 503s).

### 16. Public API, API Keys, Audit Logs, Admin

- **Where it lives:** `src/lib/api/`, `src/lib/api-keys.ts`, `src/app/api/v1/` (11 routes), `src/app/api/{api-keys,audit-logs,admin,accounts,activity,settings,profile,setup,seed}/` (53 routes).
- **What the user sees:** REST API `/api/v1/*` with SHA-256 hashed scoped API keys, audit log viewer, admin panel (users, domains, migrations, spam settings, storage test, update status), initial setup wizard (`/api/setup/*`).
- **External services:** Optional GitHub Actions dispatch (self-update).
- **Cloudflare-specific dependencies:** `WORKER_SELF_REFERENCE` service binding, D1 migration runner.
- **Tables touched:** `api_keys`, `audit_logs`, `app_settings`, `users`, `domains`, `mailboxes`.
- **Existing tests:** `api-key-sha256.test.mjs`, `setup-bootstrap-schema.test.mjs`, `seed-raw.test.mjs`.
- **First slice:** Milestone A includes fixture seeding for local dev; setup wizard, admin panel, public `/api/v1/*`, API keys, and audit logs come in later milestones.
- **Porting complexity:** Medium.
- **Security/correctness risk:** High (API key hashing/scoping, setup endpoint must refuse to touch non-empty DBs).
- **Performance sensitivity:** Medium.

### 17. Internationalisation (34 Languages, Right-to-Left)

- **Where it lives:** `src/lib/i18n/` (`locales.ts`, `en.json`, `server.ts`, `utils.ts`), `public/locales/*.json`, `docs/localization.md`.
- **What the user sees:** UI translated into 34 languages, with `dir="rtl"` for Arabic (`ar`), Urdu (`ur`), and Persian (`fa`).
- **External services:** None.
- **Cloudflare-specific dependencies:** Non-English JSON catalogs are served from static `ASSETS` so they do not bloat the Worker bundle.
- **Tables touched:** Cookie/preference driven.
- **Existing tests:** `i18n.test.mjs`.
- **First slice:** Deferred (English-only in Milestone A; design system in Phase 3 accounts for RTL logical CSS properties so adding locales later is clean).
- **Porting complexity:** Low-Medium.
- **Security/correctness risk:** Low.
- **Performance sensitivity:** Low (critical constraint: keep non-English catalogs out of the Wasm binary!).

### 18. Multi-Database Behaviour and Object-Storage Backends

- **Where it lives:** `src/db/` (`dialect.ts`, `with-database.ts`, `external.ts`, `d1-compat.ts`, `compat.ts`, `sql.ts`, `introspect.ts`, `drivers/`, `schema/kits.ts`, `schema/index.ts`), `src/lib/migrations/`, `src/lib/storage/` (`index.ts`, `b2-bucket.ts`), `docs/databases.md`.
- **What the user sees:** Zero-config D1 on Workers or local SQLite file self-hosted; optional `DATABASE_URL` for PostgreSQL (incl. Hyperdrive, Neon, PGlite), MySQL (incl. PlanetScale), or Turso/libSQL; optional R2, Backblaze B2, or AWS S3 for object storage.
- **External services:** External Postgres/MySQL/Turso DBs; Backblaze B2 / AWS S3.
- **Cloudflare-specific dependencies:** D1 binding `DB`, optional `HYPERDRIVE` binding, R2 binding `BUCKET`.
- **Tables touched:** All 57 tables; migration ledgers `d1_migrations` / `mailflare_migrations`.
- **Existing tests:** `database-dialects.test.mjs`, `database-errors.test.mjs`, `sqlite-defaults.test.mjs`, `b2-bucket.test.mjs`.
- **First slice:** Milestone A targets **D1 (Workers) and SQLite (Spin/native)** behind `wasi-forge`'s runtime-neutral database trait, and **R2 (Workers) + filesystem (native)** behind `wasi-forge`'s object-storage trait. PostgreSQL, MySQL, libSQL, and S3/B2 adapters are documented as temporary limitations with a clear trait-based path back.
- **Porting complexity:** High (Rust has no single Wasm+native driver for D1+SQLite+PG+MySQL; see Track D and ADR-0007).
- **Security/correctness risk:** High (parameter binding, SQL dialect divergence, transaction/locking semantics).
- **Performance sensitivity:** High.

### 19. Node/Docker Runtime and SMTP Server

- **Where it lives:** `server/index.ts`, `server/runtime/` (`env.ts`, `sqlite-database.ts`, `file-bucket.ts`, `mailer.ts`, `queue.ts`, `realtime.ts`, `scheduler.ts`, `smtp.ts`, `smtp-auth.ts`, `migrate.ts`, `misc.ts`, `cloudflare-workers.ts`), `deploy/cloudflare-email-relay/`, `docs/self-hosting.md`.
- **What the user sees:** Single-container self-hosted deployment with built-in SQLite, local blob directory, in-process queues/scheduler/WebSocket hub, nodemailer/CF-API outbound, and an inbound SMTP listener (verifying SPF/DKIM/DMARC via `mailauth`).
- **External services:** Remote SMTP relays/MX peers.
- **Cloudflare-specific dependencies:** None (replaces every CF binding with a local implementation).
- **Tables touched:** All tables via `sqlite-database.ts` or external DB.
- **Existing tests:** `provision-node-catchall.test.mjs`.
- **First slice:** `server/runtime/env.ts` directly informs `wasi-forge`'s native adapter seam (SQLite, local file bucket, in-process queue, hyper/tokio HTTP server). The inbound SMTP server itself is deferred to a post-slice self-hosting milestone.
- **Porting complexity:** High (SMTP + SPF/DKIM/DMARC verification).
- **Security/correctness risk:** High (SMTP must reject unknown domains before DATA and never trust sender-supplied `Authentication-Results`).
- **Performance sensitivity:** Medium.

### 20. Licensing, Branding, Self-Update — **FLAGGED**

- **Where it lives:** `src/lib/licenses/` (`service.ts`, `paymug.ts`, `seats.ts`, `constants.ts`, `utils.ts`), `src/lib/branding/`, `src/app/api/{licenses,branding}/`, `src/app/api/admin/update/`.
- **How it works:**
  - `license_settings` table stores a singleton row (`id = 'default'`) with `instance_id`, `plan` (`community | pro | team`), `state`, `seat_limit`, and a one-way SHA-256 `license_key_hash`.
  - Keys are validated remotely against Paymug (`src/lib/licenses/paymug.ts`).
  - `getLicenseEntitlements(env)` (`src/lib/licenses/service.ts:55-70`) gates **four** capabilities, not just branding:
    1. `canCustomizeBranding` (active Pro or Team)
    2. `canManageAccounts` (active Pro or Team; Pro enforces `accountSeatLimit`)
    3. `canShareMailboxes` (active Team only)
    4. `canForwardEmail` (active Pro or Team)
  - Self-update dispatches `deploy-update.yml` via GitHub API (`GITHUB_UPDATE_TOKEN`) to merge upstream and trigger Cloudflare Git deployment.
- **Status:** **User-decided (2026-12-02):** `wasi-mailer` will **not** port Paymug licensing or paid-tier entitlement gates. Branding customization, multi-account management, shared mailboxes, and email forwarding will be standard built-in features gated only by normal admin/role permissions (retaining MIT (clean-room; no Mailflare code or assets copied) licence and Mailflare attribution). GitHub Actions self-update remains excluded from the first slice.
- **Tables touched:** `license_settings` (dropped in `wasi-mailer`), `app_settings`.
- **Existing tests:** None dedicated in `tests/*.test.mjs`.
- **First slice:** Excluded (branding & multi-account come in later admin milestones without license gates).

### 21. Deployment and Operations

- **Where it lives:** `wrangler.jsonc`, `package.json`, `docs/deployment.md`, `docs/troubleshooting.md`, `Dockerfile`.
- **What the user sees:** One-command `wrangler deploy` on Cloudflare Workers, or Docker Compose self-hosting; built-in admin migration runner; observability traces + source maps.
- **External services:** Cloudflare Workers / Git integration.
- **Cloudflare-specific dependencies:** `wrangler.jsonc` bindings (D1, R2, 3 Queues, 2 Crons, 3 Rate Limits, DO `RealtimeHub`, `send_email`, `AI`, `IMAGES`, `ASSETS`, `WORKER_SELF_REFERENCE`).
- **Tables touched:** `d1_migrations` / `mailflare_migrations`.
- **First slice:** Milestone A includes `wrangler.toml`/`wrangler.jsonc` template for local `wrangler dev` with D1 + static assets.
- **Porting complexity:** Medium.
- **Security/correctness risk:** Medium (binding name alignment, secret hygiene).
- **Performance sensitivity:** Low.

---

## Discrepancies Noted vs. Prompt

1. **Rate limiters in `wrangler.jsonc`:** The prompt listed two rate limiters (`LOGIN_RATE_LIMIT`, `AGENT_RATE_LIMIT`); `wrangler.jsonc:52-56` actually declares **three**, adding `DEVICE_LOGIN_RATE_LIMIT` (`namespace_id: "1003"`, 10 req / 60 s) for `/api/auth/device`.
2. **Licensing scope:** `getLicenseEntitlements` in `src/lib/licenses/service.ts:55-70` gates not only branding (`canCustomizeBranding`), but also account management (`canManageAccounts` + `accountSeatLimit`), shared mailboxes (`canShareMailboxes`), and email forwarding (`canForwardEmail`).
3. **Test count:** `tests/` contains **97** `*.test.mjs` files (prompt said "about 100") and 2 files under `tests/e2e/` (`README.md`, `passkeys.spec.ts`).
