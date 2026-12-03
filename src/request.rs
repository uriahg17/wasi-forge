//! HTTP request wrapper, extractors, and body-size policy.

use std::collections::BTreeMap;

use bytes::Bytes;
use cookie::Cookie;
use http::{HeaderMap, Method, Uri, header};
use serde::de::DeserializeOwned;

use crate::error::{ForgeError, Result};

/// Default maximum request body size (2 MiB).
pub const DEFAULT_MAX_BODY_BYTES: usize = 2 * 1024 * 1024;

/// Extracted route path parameters (e.g. `:id` -> `"msg_123"`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PathParams {
    params: BTreeMap<String, String>,
}

impl PathParams {
    /// Creates an empty parameter map.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts a path parameter.
    pub fn insert(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.params.insert(key.into(), value.into());
    }

    /// Gets a path parameter by name.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&str> {
        self.params.get(key).map(String::as_str)
    }

    /// Gets a required path parameter or returns `400 Bad Request`.
    pub fn require(&self, key: &str) -> Result<&str> {
        self.get(key)
            .ok_or_else(|| ForgeError::BadRequest(format!("missing path parameter `{key}`")))
    }
}

/// Framework HTTP request type carrying buffered bytes, headers, extensions, and route params.
#[derive(Debug)]
pub struct Request {
    inner: http::Request<Bytes>,
    path_params: PathParams,
}

impl Request {
    /// Wraps an `http::Request<Bytes>`.
    #[must_use]
    pub fn new(inner: http::Request<Bytes>) -> Self {
        Self {
            inner,
            path_params: PathParams::new(),
        }
    }

    /// Returns the HTTP method.
    #[must_use]
    pub fn method(&self) -> &Method {
        self.inner.method()
    }

    /// Returns the request URI.
    #[must_use]
    pub fn uri(&self) -> &Uri {
        self.inner.uri()
    }

    /// Returns the request path.
    #[must_use]
    pub fn path(&self) -> &str {
        self.inner.uri().path()
    }

    /// Returns the request headers.
    #[must_use]
    pub fn headers(&self) -> &HeaderMap {
        self.inner.headers()
    }

    /// Returns mutable request headers.
    pub fn headers_mut(&mut self) -> &mut HeaderMap {
        self.inner.headers_mut()
    }

    /// Returns the request body bytes.
    #[must_use]
    pub fn body(&self) -> &Bytes {
        self.inner.body()
    }

    /// Returns request extensions.
    #[must_use]
    pub fn extensions(&self) -> &http::Extensions {
        self.inner.extensions()
    }

    /// Returns mutable request extensions.
    pub fn extensions_mut(&mut self) -> &mut http::Extensions {
        self.inner.extensions_mut()
    }

    /// Returns extracted route path parameters.
    #[must_use]
    pub fn path_params(&self) -> &PathParams {
        &self.path_params
    }

    /// Sets route path parameters (used by the router).
    pub fn set_path_params(&mut self, params: PathParams) {
        self.path_params = params;
    }

    /// Reads a header as UTF-8 `&str`.
    #[must_use]
    pub fn header_str(&self, name: &header::HeaderName) -> Option<&str> {
        self.inner.headers().get(name).and_then(|v| v.to_str().ok())
    }

    /// Deserializes the JSON request body.
    pub fn json<T: DeserializeOwned>(&self) -> Result<T> {
        serde_json::from_slice(self.inner.body())
            .map_err(|err| ForgeError::BadRequest(format!("invalid json body: {err}")))
    }

    /// Deserializes an `application/x-www-form-urlencoded` body.
    pub fn form<T: DeserializeOwned>(&self) -> Result<T> {
        serde_urlencoded::from_bytes(self.inner.body())
            .map_err(|err| ForgeError::BadRequest(format!("invalid form body: {err}")))
    }

    /// Deserializes URL query parameters.
    pub fn query<T: DeserializeOwned>(&self) -> Result<T> {
        let q = self.inner.uri().query().unwrap_or("");
        serde_urlencoded::from_str(q)
            .map_err(|err| ForgeError::BadRequest(format!("invalid query string: {err}")))
    }

    /// Extracts a named cookie value from the `Cookie` header(s).
    #[must_use]
    pub fn cookie(&self, name: &str) -> Option<String> {
        for raw in self.inner.headers().get_all(header::COOKIE) {
            let Ok(s) = raw.to_str() else {
                continue;
            };
            for part in Cookie::split_parse_encoded(s) {
                if let Ok(c) = part
                    && c.name() == name
                {
                    return Some(c.value().to_owned());
                }
            }
        }
        None
    }

    /// Extracts a `Bearer <token>` from the `Authorization` header.
    #[must_use]
    pub fn bearer_token(&self) -> Option<&str> {
        let raw = self.header_str(&header::AUTHORIZATION)?;
        raw.strip_prefix("Bearer ")
            .or_else(|| raw.strip_prefix("bearer "))
            .map(str::trim)
            .filter(|t| !t.is_empty())
    }
}
