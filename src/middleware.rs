//! In-process async middleware pipeline (zero WASI component-hop overhead).

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use http::{HeaderName, HeaderValue, Method, header};

use crate::error::ForgeError;
use crate::request::Request;
use crate::response::{IntoResponse, Response};

/// Boxed future returned by handlers and middleware (`!Send` on `wasm32`, `Send` on native).
#[cfg(target_arch = "wasm32")]
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + 'a>>;

/// Boxed future returned by handlers and middleware (`!Send` on `wasm32`, `Send` on native).
#[cfg(not(target_arch = "wasm32"))]
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Type-erased async endpoint handler.
pub type HandlerFn = Arc<dyn Fn(Request) -> BoxFuture<'static, Response> + Send + Sync>;

/// Remaining middleware chain + final handler.
pub struct Next<'a> {
    middlewares: &'a [Arc<dyn Middleware>],
    handler: &'a HandlerFn,
}

impl<'a> Next<'a> {
    /// Creates a new [`Next`] runner.
    #[must_use]
    pub fn new(middlewares: &'a [Arc<dyn Middleware>], handler: &'a HandlerFn) -> Self {
        Self {
            middlewares,
            handler,
        }
    }

    /// Invokes the next middleware or the terminal handler.
    pub fn run(self, req: Request) -> BoxFuture<'a, Response> {
        if let Some((first, rest)) = self.middlewares.split_first() {
            let next = Next {
                middlewares: rest,
                handler: self.handler,
            };
            first.handle(req, next)
        } else {
            let fut = (self.handler)(req);
            Box::pin(fut)
        }
    }
}

/// In-process HTTP middleware trait.
pub trait Middleware: Send + Sync {
    /// Intercepts `req`, optionally delegating to `next.run(req)`.
    fn handle<'a>(&'a self, req: Request, next: Next<'a>) -> BoxFuture<'a, Response>;
}

/// Request ID attached to request extensions and echoed on `x-request-id`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestIdValue(pub String);

/// Middleware that ensures every request/response carries an `x-request-id` header.
#[derive(Debug, Default, Clone, Copy)]
pub struct RequestIdMiddleware;

impl Middleware for RequestIdMiddleware {
    fn handle<'a>(&'a self, mut req: Request, next: Next<'a>) -> BoxFuture<'a, Response> {
        Box::pin(async move {
            let header_name = HeaderName::from_static("x-request-id");
            let id = req
                .header_str(&header_name)
                .filter(|s| !s.is_empty() && s.len() <= 128)
                .map(ToOwned::to_owned)
                .unwrap_or_else(|| {
                    crate::auth::password::generate_opaque_token("req")
                        .unwrap_or_else(|_| "req_fallback".to_owned())
                });
            req.extensions_mut().insert(RequestIdValue(id.clone()));
            let mut resp = next.run(req).await;
            if let Ok(val) = HeaderValue::from_str(&id) {
                resp.headers_mut().insert(header_name, val);
            }
            resp
        })
    }
}

/// Middleware that attaches defensive HTTP security headers to every response.
#[derive(Debug, Clone)]
pub struct SecurityHeadersMiddleware {
    /// Content-Security-Policy header value.
    pub csp: String,
}

impl Default for SecurityHeadersMiddleware {
    fn default() -> Self {
        Self {
            csp: "default-src 'self'; img-src 'self' data:; style-src 'self' 'unsafe-inline'; frame-ancestors 'none'".to_owned(),
        }
    }
}

impl Middleware for SecurityHeadersMiddleware {
    fn handle<'a>(&'a self, req: Request, next: Next<'a>) -> BoxFuture<'a, Response> {
        Box::pin(async move {
            let mut resp = next.run(req).await;
            let headers = resp.headers_mut();
            headers.insert(
                HeaderName::from_static("x-content-type-options"),
                HeaderValue::from_static("nosniff"),
            );
            headers.insert(
                HeaderName::from_static("x-frame-options"),
                HeaderValue::from_static("DENY"),
            );
            headers.insert(
                HeaderName::from_static("referrer-policy"),
                HeaderValue::from_static("strict-origin-when-cross-origin"),
            );
            if let Ok(csp) = HeaderValue::from_str(&self.csp) {
                headers.insert(HeaderName::from_static("content-security-policy"), csp);
            }
            resp
        })
    }
}

/// Middleware that rejects cross-origin state-changing requests authenticated via cookies.
#[derive(Debug, Clone)]
pub struct OriginCsrfMiddleware {
    allowed_origins: Vec<String>,
}

impl OriginCsrfMiddleware {
    /// Creates an origin-check middleware permitting the given origins (e.g. `["http://127.0.0.1:8787"]`).
    #[must_use]
    pub fn new(allowed_origins: Vec<String>) -> Self {
        Self { allowed_origins }
    }

    fn is_safe_method(method: &Method) -> bool {
        matches!(method, &Method::GET | &Method::HEAD | &Method::OPTIONS)
    }

    fn is_allowed_origin(&self, origin: &str) -> bool {
        self.allowed_origins.iter().any(|allowed| allowed == origin)
    }
}

impl Middleware for OriginCsrfMiddleware {
    fn handle<'a>(&'a self, req: Request, next: Next<'a>) -> BoxFuture<'a, Response> {
        Box::pin(async move {
            if !Self::is_safe_method(req.method())
                && req.bearer_token().is_none()
                && req.headers().contains_key(header::COOKIE)
                && !self.allowed_origins.is_empty()
            {
                let origin = req
                    .header_str(&header::ORIGIN)
                    .map(ToOwned::to_owned)
                    .or_else(|| {
                        req.header_str(&header::REFERER)
                            .and_then(|r| url::Url::parse(r).ok())
                            .map(|u| u.origin().ascii_serialization())
                    });

                match origin {
                    Some(ref o) if self.is_allowed_origin(o) => {}
                    _ => {
                        return ForgeError::Forbidden("invalid request origin".to_owned())
                            .into_response();
                    }
                }
            }
            next.run(req).await
        })
    }
}
