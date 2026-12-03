//! Runtime-neutral async queue producer/consumer traits, in-memory queue, and Workers adapter.

use std::collections::VecDeque;
use std::sync::Mutex;

use bytes::Bytes;

use crate::auth::password::generate_opaque_token;
use crate::error::{ForgeError, Result};

/// A single message delivered to a [`QueueConsumer`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueueMessage {
    /// Unique queue message ID.
    pub id: String,
    /// Logical queue name (e.g. `"inbound"`).
    pub queue: String,
    /// Raw payload bytes (typically JSON).
    pub payload: Bytes,
    /// 1-based delivery attempt counter.
    pub attempts: u32,
    /// Optional caller-supplied idempotency key.
    pub idempotency_key: Option<String>,
}

/// Processing disposition returned by a [`QueueConsumer`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QueueOutcome {
    /// Message processed successfully (or safely skipped as duplicate).
    Ack,
    /// Transient failure; redeliver after `delay_secs`.
    Retry {
        /// Suggested retry backoff in seconds.
        delay_secs: u32,
        /// Diagnostic reason for logs.
        reason: String,
    },
    /// Permanent failure; do not retry, record as dead-lettered.
    DeadLetter {
        /// Diagnostic reason for logs.
        reason: String,
    },
}

/// Runtime-neutral async queue producer.
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
pub trait QueueProducer: Send + Sync {
    /// Enqueues `payload` onto `queue_name`, returning the assigned message ID.
    async fn enqueue(
        &self,
        queue_name: &str,
        payload: Bytes,
        idempotency_key: Option<&str>,
    ) -> Result<String>;
}

/// Runtime-neutral async queue consumer.
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
pub trait QueueConsumer: Send + Sync {
    /// Processes a single [`QueueMessage`].
    async fn process(&self, msg: &QueueMessage) -> Result<QueueOutcome>;
}

/// Summary returned by [`MemoryQueue::drain_with`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DrainReport {
    /// Messages acknowledged.
    pub acked: usize,
    /// Total retry attempts performed.
    pub retried: usize,
    /// Messages moved to dead-letter storage.
    pub dead_lettered: usize,
}

/// In-process FIFO queue for native development and deterministic tests.
#[derive(Debug, Default)]
pub struct MemoryQueue {
    pending: Mutex<VecDeque<QueueMessage>>,
    dead_letters: Mutex<Vec<(QueueMessage, String)>>,
}

impl MemoryQueue {
    /// Creates an empty [`MemoryQueue`].
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the number of currently queued messages.
    pub fn pending_len(&self) -> Result<usize> {
        let guard = self
            .pending
            .lock()
            .map_err(|_| ForgeError::Internal("memory queue lock poisoned".to_owned()))?;
        Ok(guard.len())
    }

    /// Returns a snapshot of dead-lettered messages and their reasons.
    pub fn dead_letters(&self) -> Result<Vec<(QueueMessage, String)>> {
        let guard = self
            .dead_letters
            .lock()
            .map_err(|_| ForgeError::Internal("memory queue dlq lock poisoned".to_owned()))?;
        Ok(guard.clone())
    }

    /// Drains all pending messages through `consumer`, retrying up to `max_attempts` before dead-lettering.
    pub async fn drain_with(
        &self,
        consumer: &dyn QueueConsumer,
        max_attempts: u32,
    ) -> Result<DrainReport> {
        let max_attempts = max_attempts.max(1);
        let mut report = DrainReport::default();

        loop {
            let next = {
                let mut guard = self
                    .pending
                    .lock()
                    .map_err(|_| ForgeError::Internal("memory queue lock poisoned".to_owned()))?;
                guard.pop_front()
            };
            let Some(mut msg) = next else {
                break;
            };
            msg.attempts = msg.attempts.saturating_add(1);

            match consumer.process(&msg).await {
                Ok(QueueOutcome::Ack) => {
                    report.acked += 1;
                }
                Ok(QueueOutcome::Retry { reason, .. }) => {
                    if msg.attempts < max_attempts {
                        report.retried += 1;
                        let mut guard = self.pending.lock().map_err(|_| {
                            ForgeError::Internal("memory queue lock poisoned".to_owned())
                        })?;
                        guard.push_back(msg);
                    } else {
                        report.dead_lettered += 1;
                        let mut dlq = self.dead_letters.lock().map_err(|_| {
                            ForgeError::Internal("memory queue dlq lock poisoned".to_owned())
                        })?;
                        dlq.push((
                            msg,
                            format!("max attempts ({max_attempts}) exceeded: {reason}"),
                        ));
                    }
                }
                Ok(QueueOutcome::DeadLetter { reason }) => {
                    report.dead_lettered += 1;
                    let mut dlq = self.dead_letters.lock().map_err(|_| {
                        ForgeError::Internal("memory queue dlq lock poisoned".to_owned())
                    })?;
                    dlq.push((msg, reason));
                }
                Err(err) => {
                    if msg.attempts < max_attempts {
                        report.retried += 1;
                        let mut guard = self.pending.lock().map_err(|_| {
                            ForgeError::Internal("memory queue lock poisoned".to_owned())
                        })?;
                        guard.push_back(msg);
                    } else {
                        report.dead_lettered += 1;
                        let mut dlq = self.dead_letters.lock().map_err(|_| {
                            ForgeError::Internal("memory queue dlq lock poisoned".to_owned())
                        })?;
                        dlq.push((msg, err.to_string()));
                    }
                }
            }
        }

        Ok(report)
    }
}

#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
impl QueueProducer for MemoryQueue {
    async fn enqueue(
        &self,
        queue_name: &str,
        payload: Bytes,
        idempotency_key: Option<&str>,
    ) -> Result<String> {
        let id = generate_opaque_token("qmsg")?;
        let msg = QueueMessage {
            id: id.clone(),
            queue: queue_name.to_owned(),
            payload,
            attempts: 0,
            idempotency_key: idempotency_key.map(ToOwned::to_owned),
        };
        let mut guard = self
            .pending
            .lock()
            .map_err(|_| ForgeError::Internal("memory queue lock poisoned".to_owned()))?;
        guard.push_back(msg);
        Ok(id)
    }
}

/// Cloudflare Queues producer adapter (`feature = "workers"`).
#[cfg(feature = "workers")]
pub struct WorkersQueueProducer {
    queue: worker::Queue,
}

#[cfg(feature = "workers")]
impl WorkersQueueProducer {
    /// Wraps a Cloudflare [`worker::Queue`] binding.
    #[must_use]
    pub fn new(queue: worker::Queue) -> Self {
        Self { queue }
    }
}

#[cfg(feature = "workers")]
#[async_trait::async_trait(?Send)]
impl QueueProducer for WorkersQueueProducer {
    async fn enqueue(
        &self,
        _queue_name: &str,
        payload: Bytes,
        idempotency_key: Option<&str>,
    ) -> Result<String> {
        let id = generate_opaque_token("qmsg")?;
        let text = String::from_utf8(payload.to_vec()).map_err(|e| {
            ForgeError::BadRequest(format!("queue payload must be utf-8 json: {e}"))
        })?;
        let envelope = serde_json::json!({
            "id": id,
            "idempotency_key": idempotency_key,
            "payload": text,
        });
        self.queue
            .send(envelope)
            .await
            .map_err(|e| ForgeError::Internal(format!("workers queue send failed: {e}")))?;
        Ok(id)
    }
}
