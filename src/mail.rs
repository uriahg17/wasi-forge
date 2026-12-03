//! Runtime-neutral outbound mail transport trait and in-memory fake provider.

use std::sync::Mutex;

use bytes::Bytes;

use crate::error::{ForgeError, Result};

/// Outbound RFC 5322 email envelope and raw MIME payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutboundEmail {
    /// Envelope sender address (`MAIL FROM`).
    pub envelope_from: String,
    /// Envelope recipient addresses (`RCPT TO`).
    pub envelope_to: Vec<String>,
    /// RFC 5322 `Message-ID` header value.
    pub message_id: String,
    /// Complete RFC 5322 raw MIME bytes.
    pub raw_mime: Bytes,
}

/// Receipt returned by a [`MailTransport`] after accepting an outbound message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SendReceipt {
    /// Provider-assigned or RFC message identifier.
    pub provider_message_id: String,
}

/// Runtime-neutral async outbound mail transport trait.
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
pub trait MailTransport: Send + Sync {
    /// Dispatches `email` and returns a [`SendReceipt`].
    async fn send(&self, email: OutboundEmail) -> Result<SendReceipt>;
}

/// Recording in-memory [`MailTransport`] for local development and tests.
#[derive(Debug, Default)]
pub struct MemoryMailTransport {
    sent: Mutex<Vec<OutboundEmail>>,
}

impl MemoryMailTransport {
    /// Creates an empty [`MemoryMailTransport`].
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns a snapshot of all sent emails recorded so far.
    pub fn sent_messages(&self) -> Result<Vec<OutboundEmail>> {
        let guard = self
            .sent
            .lock()
            .map_err(|_| ForgeError::Internal("memory mail transport lock poisoned".to_owned()))?;
        Ok(guard.clone())
    }
}

#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
impl MailTransport for MemoryMailTransport {
    async fn send(&self, email: OutboundEmail) -> Result<SendReceipt> {
        let id = email.message_id.clone();
        let mut guard = self
            .sent
            .lock()
            .map_err(|_| ForgeError::Internal("memory mail transport lock poisoned".to_owned()))?;
        guard.push(email);
        Ok(SendReceipt {
            provider_message_id: format!("mem:{id}"),
        })
    }
}
