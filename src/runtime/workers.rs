//! Cloudflare Workers runtime adapter (`feature = "workers"`).

use bytes::Bytes;
use http::{HeaderName, HeaderValue, Method, Uri};

use crate::config::{ConfigProvider, SecretString};
use crate::error::Result;
use crate::request::Request;
use crate::router::Router;

/// [`ConfigProvider`] backed by [`worker::Env`].
pub struct WorkersConfig {
    env: worker::Env,
}

impl WorkersConfig {
    /// Wraps a Cloudflare Workers [`worker::Env`].
    #[must_use]
    pub fn new(env: worker::Env) -> Self {
        Self { env }
    }
}

impl ConfigProvider for WorkersConfig {
    fn var(&self, key: &str) -> Result<Option<String>> {
        match self.env.var(key) {
            Ok(v) => Ok(Some(v.to_string())),
            Err(_) => Ok(None),
        }
    }

    fn secret(&self, key: &str) -> Result<Option<SecretString>> {
        match self.env.secret(key) {
            Ok(s) => Ok(Some(SecretString::new(s.to_string()))),
            Err(_) => Ok(None),
        }
    }
}

/// Handles a Cloudflare Workers [`worker::Request`] through a [`Router`].
pub async fn handle_worker_request(
    mut req: worker::Request,
    router: &Router,
) -> worker::Result<worker::Response> {
    let method = Method::from_bytes(req.method().to_string().as_bytes()).unwrap_or(Method::GET);
    let uri: Uri = req
        .url()?
        .as_str()
        .parse()
        .unwrap_or_else(|_| Uri::from_static("/"));

    let mut builder = http::Request::builder().method(method).uri(uri);
    for (k, v) in req.headers().entries() {
        if let (Ok(name), Ok(val)) = (
            HeaderName::from_bytes(k.as_bytes()),
            HeaderValue::from_str(&v),
        ) {
            builder = builder.header(name, val);
        }
    }

    let raw_bytes = req.bytes().await.unwrap_or_default();
    let http_req = builder
        .body(Bytes::from(raw_bytes))
        .map_err(|e| worker::Error::RustError(format!("request build failed: {e}")))?;

    let resp = router.handle(Request::new(http_req)).await;
    let status = resp.status().as_u16();
    let headers = resp.headers().clone();
    let body = resp.into_body().to_vec();

    let mut worker_resp = worker::Response::from_bytes(body)?.with_status(status);
    let w_headers = worker_resp.headers_mut();
    for (k, v) in &headers {
        if let Ok(val) = v.to_str() {
            let _ = w_headers.append(k.as_str(), val);
        }
    }
    Ok(worker_resp)
}
