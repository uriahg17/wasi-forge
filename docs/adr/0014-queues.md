# ADR 0014: Queues and Background Jobs

- **Status:** Accepted (Milestone C)

## Context
Inbound email processing (`mail-parser` + `ammonia` + attachment storage + routing rules) must decouple SMTP/Email-Routing acceptance from heavier parsing and DB writes so transient D1/R2 errors can retry safely without losing mail, and duplicate deliveries never create duplicate messages.

## Decision
1. **Define `wasi_forge::queue` traits:**
   - `QueueMessage { id, queue, payload: Bytes, attempts: u32, idempotency_key: Option<String> }`
   - `QueueOutcome { Ack, Retry { delay_secs: u32, reason: String }, DeadLetter { reason: String } }`
   - `QueueProducer` (`enqueue(queue, payload, idempotency_key)`)
   - `QueueConsumer` (`process(msg) -> Result<QueueOutcome>`)
2. **Idempotency & retry semantics:**
   - Producers attach a deterministic `idempotency_key` (e.g., SHA-256 of raw `.eml` + recipient).
   - Consumers record processed keys in a database ledger (`inbound_events`) so at-least-once delivery is safely idempotent.
   - Transient errors return `QueueOutcome::Retry`; permanent/unroutable failures return `QueueOutcome::DeadLetter`.
3. **Runtime adapters:**
   - **Workers (`feature = "workers"`):** `WorkersQueueProducer` wraps `worker::Queue` (`env.queue("INBOUND_QUEUE")`); consumers run via `#[worker::event(queue)]` mapping `Ack` -> `msg.ack()`, `Retry` -> `msg.retry()`, `DeadLetter` -> `msg.ack()` after recording dead-letter status.
   - **Native / Tests (`MemoryQueue`):** In-process FIFO queue with `drain_with(consumer, max_attempts)` for deterministic retry and dead-letter testing.

## Consequences
- Inbound mail logic is 100% testable in-process on native `cargo test` without Wrangler, while deploying natively to Cloudflare Queues via `worker` 0.9.0 with zero JS shims.
