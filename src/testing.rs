//! Fast in-process [`TestApp`] harness for HTTP feature tests without a network server.

use bytes::Bytes;
use http::{HeaderName, HeaderValue, Method, header};
use serde::Serialize;

use crate::request::Request;
use crate::response::Response;
use crate::router::Router;

/// In-process test client driving a [`Router`] directly.
pub struct TestApp {
    router: Router,
}

impl TestApp {
    /// Wraps a [`Router`] for in-process testing.
    #[must_use]
    pub fn new(router: Router) -> Self {
        Self { router }
    }

    /// Sends an arbitrary [`Request`] through the router.
    pub async fn send(&self, req: Request) -> Response {
        self.router.handle(req).await
    }

    /// Sends a `GET` request with optional headers.
    pub async fn get(&self, uri: &str, headers: &[(&str, &str)]) -> Response {
        self.request(Method::GET, uri, headers, Bytes::new()).await
    }

    /// Sends a `POST` request with a JSON body.
    pub async fn post_json<T: Serialize>(
        &self,
        uri: &str,
        body: &T,
        headers: &[(&str, &str)],
    ) -> Response {
        let bytes = serde_json::to_vec(body).unwrap_or_default();
        let mut all_headers = vec![("content-type", "application/json")];
        all_headers.extend_from_slice(headers);
        self.request(Method::POST, uri, &all_headers, Bytes::from(bytes))
            .await
    }

    /// Sends a `PUT` request with a JSON body.
    pub async fn put_json<T: Serialize>(
        &self,
        uri: &str,
        body: &T,
        headers: &[(&str, &str)],
    ) -> Response {
        let bytes = serde_json::to_vec(body).unwrap_or_default();
        let mut all_headers = vec![("content-type", "application/json")];
        all_headers.extend_from_slice(headers);
        self.request(Method::PUT, uri, &all_headers, Bytes::from(bytes))
            .await
    }

    /// Sends a `DELETE` request with optional headers.
    pub async fn delete(&self, uri: &str, headers: &[(&str, &str)]) -> Response {
        self.request(Method::DELETE, uri, headers, Bytes::new())
            .await
    }

    /// Sends an HTTP request with method, URI, headers, and raw body.
    pub async fn request(
        &self,
        method: Method,
        uri: &str,
        headers: &[(&str, &str)],
        body: Bytes,
    ) -> Response {
        let mut builder = http::Request::builder().method(method).uri(uri);
        for (k, v) in headers {
            if let (Ok(name), Ok(val)) = (
                HeaderName::from_bytes(k.as_bytes()),
                HeaderValue::from_str(v),
            ) {
                builder = builder.header(name, val);
            }
        }
        let inner = builder
            .body(body)
            .unwrap_or_else(|_| http::Request::new(Bytes::new()));
        self.router.handle(Request::new(inner)).await
    }

    /// Extracts the `cookie_name=value` pair from `Set-Cookie` headers of a response.
    #[must_use]
    pub fn extract_cookie(resp: &Response, cookie_name: &str) -> Option<String> {
        for val in resp.headers().get_all(header::SET_COOKIE) {
            if let Ok(s) = val.to_str()
                && let Ok(parsed) = cookie::Cookie::parse(s)
                && parsed.name() == cookie_name
            {
                return Some(format!("{}={}", parsed.name(), parsed.value()));
            }
        }
        None
    }
}
