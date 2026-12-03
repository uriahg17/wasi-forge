# ADR 0017: Realtime Mailbox Events

- **Status:** Accepted (Milestone D)

## Context
Webmail clients need near-real-time updates when new mail arrives or messages are sent, scoped strictly to mailboxes the user can access.

## Decision
1. Define `wasi_forge::realtime::EventPublisher` and `RealtimeEvent { topic, event_type, payload, timestamp }`, where mailbox topics use `mailbox:<mailbox_id>`.
2. Ship `MemoryEventBus` for native dev, SSE polling, and deterministic tests.
3. Cloudflare Workers Durable Objects with hibernating WebSockets plug into the same `EventPublisher` boundary in later production rollout without changing `wasi-mailer` domain handlers.
