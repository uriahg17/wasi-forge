//! HTTP response types and `IntoResponse` conversions.

use bytes::Bytes;
use http::{HeaderName, HeaderValue, StatusCode, header};
use serde::Serialize;

use crate::error::ForgeError;

/// Framework HTTP response type with a buffered `Bytes` body.
pub type Response = http::Response<Bytes>;

/// Conversion into a framework HTTP [`Response`].
pub trait IntoResponse {
    /// Converts `self` into an HTTP response.
    fn into_response(self) -> Response;
}

impl IntoResponse for Response {
    fn into_response(self) -> Response {
        self
    }
}

impl IntoResponse for StatusCode {
    fn into_response(self) -> Response {
        build_response(self, None, Bytes::new())
    }
}

impl IntoResponse for String {
    fn into_response(self) -> Response {
        build_response(
            StatusCode::OK,
            Some("text/plain; charset=utf-8"),
            Bytes::from(self),
        )
    }
}

impl IntoResponse for &'static str {
    fn into_response(self) -> Response {
        build_response(
            StatusCode::OK,
            Some("text/plain; charset=utf-8"),
            Bytes::from_static(self.as_bytes()),
        )
    }
}

impl IntoResponse for ForgeError {
    fn into_response(self) -> Response {
        if let Self::Internal(ref detail) = self {
            tracing::error!(error = %detail, "internal error returned to client");
        }
        let mut resp = build_response(
            self.status_code(),
            Some("application/json; charset=utf-8"),
            Bytes::from(self.to_json_body()),
        );
        if let Self::TooManyRequests { retry_after_secs } = self
            && let Ok(val) = HeaderValue::from_str(&retry_after_secs.to_string())
        {
            resp.headers_mut().insert(header::RETRY_AFTER, val);
        }
        resp
    }
}

impl<T: IntoResponse, E: IntoResponse> IntoResponse for std::result::Result<T, E> {
    fn into_response(self) -> Response {
        match self {
            Ok(v) => v.into_response(),
            Err(e) => e.into_response(),
        }
    }
}

/// JSON response wrapper (`Content-Type: application/json; charset=utf-8`).
#[derive(Debug, Clone)]
pub struct Json<T>(pub T);

impl<T: Serialize> IntoResponse for Json<T> {
    fn into_response(self) -> Response {
        match serde_json::to_vec(&self.0) {
            Ok(bytes) => build_response(
                StatusCode::OK,
                Some("application/json; charset=utf-8"),
                Bytes::from(bytes),
            ),
            Err(err) => {
                ForgeError::Internal(format!("json serialize error: {err}")).into_response()
            }
        }
    }
}

/// HTML response wrapper (`Content-Type: text/html; charset=utf-8`).
#[derive(Debug, Clone)]
pub struct Html(pub String);

impl IntoResponse for Html {
    fn into_response(self) -> Response {
        build_response(
            StatusCode::OK,
            Some("text/html; charset=utf-8"),
            Bytes::from(self.0),
        )
    }
}

/// Binary response with explicit content type and optional `Content-Disposition`.
#[derive(Debug, Clone)]
pub struct Binary {
    /// MIME content type.
    pub content_type: String,
    /// Raw response bytes.
    pub body: Bytes,
    /// Optional `Content-Disposition` header value.
    pub content_disposition: Option<String>,
}

impl IntoResponse for Binary {
    fn into_response(self) -> Response {
        let mut resp = build_response(StatusCode::OK, Some(&self.content_type), self.body);
        if let Some(disp) = self.content_disposition
            && let Ok(val) = HeaderValue::from_str(&disp)
        {
            resp.headers_mut().insert(header::CONTENT_DISPOSITION, val);
        }
        resp
    }
}

/// HTTP redirect response (`302 Found` or `303 See Other`).
#[derive(Debug, Clone)]
pub struct Redirect {
    status: StatusCode,
    location: String,
}

impl Redirect {
    /// Creates a `303 See Other` redirect (recommended after POST).
    #[must_use]
    pub fn see_other(location: impl Into<String>) -> Self {
        Self {
            status: StatusCode::SEE_OTHER,
            location: location.into(),
        }
    }

    /// Creates a `302 Found` redirect.
    #[must_use]
    pub fn found(location: impl Into<String>) -> Self {
        Self {
            status: StatusCode::FOUND,
            location: location.into(),
        }
    }
}

impl IntoResponse for Redirect {
    fn into_response(self) -> Response {
        let mut resp = build_response(self.status, None, Bytes::new());
        if let Ok(val) = HeaderValue::from_str(&self.location) {
            resp.headers_mut().insert(header::LOCATION, val);
        }
        resp
    }
}

/// Helper to build a [`Response`] safely without panicking.
#[must_use]
pub fn build_response(status: StatusCode, content_type: Option<&str>, body: Bytes) -> Response {
    let mut resp = http::Response::new(body);
    *resp.status_mut() = status;
    if let Some(ct) = content_type
        && let Ok(val) = HeaderValue::from_str(ct)
    {
        resp.headers_mut().insert(header::CONTENT_TYPE, val);
    }
    resp
}

/// Appends a header to a [`Response`] if the value is valid.
pub fn append_header(resp: &mut Response, name: HeaderName, value: &str) {
    if let Ok(val) = HeaderValue::from_str(value) {
        resp.headers_mut().append(name, val);
    }
}
