//! Runtime-neutral realtime event bus (`EventPublisher`, `RealtimeEvent`, `MemoryEventBus`).

use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::error::{ForgeError, Result};

/// A single mailbox/application realtime notification event.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RealtimeEvent {
    /// Logical topic (e.g. `"mailbox:mb_alice"`).
    pub topic: String,
    /// Event discriminator (e.g. `"message.received"`, `"message.sent"`).
    pub event_type: String,
    /// Event JSON payload.
    pub payload: serde_json::Value,
    /// Unix timestamp in seconds.
    pub timestamp: i64,
}

/// Runtime-neutral async event publisher.
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
pub trait EventPublisher: Send + Sync {
    /// Publishes an event to subscribers of `event.topic`.
    async fn publish(&self, event: RealtimeEvent) -> Result<()>;

    /// Lists recent events matching any topic in `topics` with `timestamp >= since_unix`.
    async fn recent_for_topics(
        &self,
        topics: &[String],
        since_unix: i64,
    ) -> Result<Vec<RealtimeEvent>>;
}

/// In-process bounded ring-buffer [`EventPublisher`] for native dev and tests.
#[derive(Debug)]
pub struct MemoryEventBus {
    max_events: usize,
    events: Mutex<Vec<RealtimeEvent>>,
}

impl Default for MemoryEventBus {
    fn default() -> Self {
        Self::new(1_024)
    }
}

impl MemoryEventBus {
    /// Creates a [`MemoryEventBus`] retaining up to `max_events` most recent events.
    #[must_use]
    pub fn new(max_events: usize) -> Self {
        Self {
            max_events: max_events.max(1),
            events: Mutex::new(Vec::new()),
        }
    }
}

#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
impl EventPublisher for MemoryEventBus {
    async fn publish(&self, event: RealtimeEvent) -> Result<()> {
        let mut guard = self
            .events
            .lock()
            .map_err(|_| ForgeError::Internal("event bus lock poisoned".to_owned()))?;
        guard.push(event);
        if guard.len() > self.max_events {
            let drain = guard.len() - self.max_events;
            guard.drain(0..drain);
        }
        Ok(())
    }

    async fn recent_for_topics(
        &self,
        topics: &[String],
        since_unix: i64,
    ) -> Result<Vec<RealtimeEvent>> {
        let guard = self
            .events
            .lock()
            .map_err(|_| ForgeError::Internal("event bus lock poisoned".to_owned()))?;
        Ok(guard
            .iter()
            .filter(|e| e.timestamp >= since_unix && topics.iter().any(|t| t == &e.topic))
            .cloned()
            .collect())
    }
}
