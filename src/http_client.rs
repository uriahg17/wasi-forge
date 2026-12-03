//! Runtime-neutral outbound HTTP client (`HttpClient`, `MemoryHttpClient`, `WorkersHttpClient`).

use std::collections::VecDeque;
use std::sync::Mutex;

use bytes::Bytes;

use crate::error::{ForgeError, Result};

/// Outbound HTTP request descriptor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpRequest {
    /// HTTP method (`"GET"`, `"POST"`, etc.).
    pub method: String,
    /// Full destination URL.
    pub url: String,
    /// Request headers as `(name, value)` pairs.
    pub headers: Vec<(String, String)>,
    /// Raw request body bytes.
    pub body: Bytes,
}

/// Outbound HTTP response payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpResponse {
    /// Numeric HTTP status code (e.g. 200, 201, 429).
    pub status: u16,
    /// Response headers as `(name, value)` pairs.
    pub headers: Vec<(String, String)>,
    /// Raw response body bytes.
    pub body: Bytes,
}

/// Runtime-neutral async outbound HTTP client.
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
pub trait HttpClient: Send + Sync {
    /// Executes an outbound HTTP request.
    async fn send(&self, req: HttpRequest) -> Result<HttpResponse>;
}

/// Deterministic recording/stubbing [`HttpClient`] for tests and offline development.
#[derive(Debug, Default)]
pub struct MemoryHttpClient {
    recorded: Mutex<Vec<HttpRequest>>,
    responses: Mutex<VecDeque<HttpResponse>>,
}

impl MemoryHttpClient {
    /// Creates an empty [`MemoryHttpClient`].
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Enqueues a canned [`HttpResponse`] to return on the next `send` call.
    pub fn push_response(&self, resp: HttpResponse) -> Result<()> {
        let mut guard = self
            .responses
            .lock()
            .map_err(|_| ForgeError::Internal("memory http responses lock poisoned".to_owned()))?;
        guard.push_back(resp);
        Ok(())
    }

    /// Returns a snapshot of all recorded outgoing [`HttpRequest`]s.
    pub fn recorded_requests(&self) -> Result<Vec<HttpRequest>> {
        let guard = self
            .recorded
            .lock()
            .map_err(|_| ForgeError::Internal("memory http recorded lock poisoned".to_owned()))?;
        Ok(guard.clone())
    }
}

#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
impl HttpClient for MemoryHttpClient {
    async fn send(&self, req: HttpRequest) -> Result<HttpResponse> {
        {
            let mut rec = self.recorded.lock().map_err(|_| {
                ForgeError::Internal("memory http recorded lock poisoned".to_owned())
            })?;
            rec.push(req);
        }
        let next = {
            let mut guard = self.responses.lock().map_err(|_| {
                ForgeError::Internal("memory http responses lock poisoned".to_owned())
            })?;
            guard.pop_front()
        };
        Ok(next.unwrap_or(HttpResponse {
            status: 200,
            headers: Vec::new(),
            body: Bytes::from_static(b"{}"),
        }))
    }
}

/// Cloudflare Workers outbound `fetch` client (`feature = "workers"`).
#[cfg(feature = "workers")]
#[derive(Debug, Default, Clone, Copy)]
pub struct WorkersHttpClient;

#[cfg(feature = "workers")]
#[async_trait::async_trait(?Send)]
impl HttpClient for WorkersHttpClient {
    async fn send(&self, req: HttpRequest) -> Result<HttpResponse> {
        let method = match req.method.to_ascii_uppercase().as_str() {
            "GET" => worker::Method::Get,
            "POST" => worker::Method::Post,
            "PUT" => worker::Method::Put,
            "DELETE" => worker::Method::Delete,
            "PATCH" => worker::Method::Patch,
            "HEAD" => worker::Method::Head,
            other => {
                return Err(ForgeError::BadRequest(format!(
                    "unsupported http method `{other}`"
                )));
            }
        };

        let headers = worker::Headers::new();
        for (k, v) in &req.headers {
            headers
                .set(k, v)
                .map_err(|e| ForgeError::Internal(format!("set fetch header failed: {e}")))?;
        }

        let mut init = worker::RequestInit::new();
        init.with_method(method).with_headers(headers);
        if !req.body.is_empty() {
            let arr = worker::js_sys::Uint8Array::from(req.body.as_ref());
            init.with_body(Some(arr.into()));
        }

        let wreq = worker::Request::new_with_init(&req.url, &init)
            .map_err(|e| ForgeError::Internal(format!("build worker request failed: {e}")))?;
        let mut wresp = worker::Fetch::Request(wreq)
            .send()
            .await
            .map_err(|e| ForgeError::Internal(format!("worker fetch failed: {e}")))?;

        let status = wresp.status_code();
        let body = wresp
            .bytes()
            .await
            .map_err(|e| ForgeError::Internal(format!("read worker fetch body failed: {e}")))?;
        let resp_headers = wresp.headers().entries().collect::<Vec<_>>();

        Ok(HttpResponse {
            status,
            headers: resp_headers,
            body: Bytes::from(body),
        })
    }
}
