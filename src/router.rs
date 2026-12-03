//! Explicit `routefinder`-backed HTTP router uniting API routes, SSR pages, and middleware.

use std::collections::HashMap;
use std::future::Future;
use std::sync::Arc;

use http::Method;
use routefinder::Router as RouteFinder;

use crate::error::ForgeError;
use crate::middleware::{BoxFuture, HandlerFn, Middleware, Next};
use crate::request::{DEFAULT_MAX_BODY_BYTES, PathParams, Request};
use crate::response::{IntoResponse, Response};

/// Explicit HTTP router supporting method-scoped routes, middleware, body limits, and a fallback.
pub struct Router {
    routes: HashMap<Method, RouteFinder<HandlerFn>>,
    middlewares: Vec<Arc<dyn Middleware>>,
    fallback: HandlerFn,
    max_body_bytes: usize,
}

impl Default for Router {
    fn default() -> Self {
        Self::new()
    }
}

impl Router {
    /// Creates an empty router with a `404 Not Found` fallback and default 2 MiB body limit.
    #[must_use]
    pub fn new() -> Self {
        let fallback: HandlerFn = Arc::new(|req: Request| {
            let path = req.path().to_owned();
            Box::pin(async move {
                ForgeError::NotFound(format!("no route for `{path}`")).into_response()
            })
        });
        Self {
            routes: HashMap::new(),
            middlewares: Vec::new(),
            fallback,
            max_body_bytes: DEFAULT_MAX_BODY_BYTES,
        }
    }

    /// Sets the maximum accepted request body size in bytes.
    #[must_use]
    pub const fn max_body_bytes(mut self, max_bytes: usize) -> Self {
        self.max_body_bytes = max_bytes;
        self
    }

    /// Returns the configured maximum request body size in bytes.
    #[must_use]
    pub const fn get_max_body_bytes(&self) -> usize {
        self.max_body_bytes
    }

    /// Appends a middleware to the execution pipeline (runs in registration order).
    #[must_use]
    pub fn layer<M: Middleware + 'static>(mut self, middleware: M) -> Self {
        self.middlewares.push(Arc::new(middleware));
        self
    }

    /// Registers a handler for `method` and `pattern` (e.g. `"/api/messages/:id"`).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn route<F, Fut, R>(
        mut self,
        method: Method,
        pattern: &str,
        handler: F,
    ) -> crate::error::Result<Self>
    where
        F: Fn(Request) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = R> + Send + 'static,
        R: IntoResponse + 'static,
    {
        let wrapped: HandlerFn = Arc::new(move |req| {
            let fut = handler(req);
            Box::pin(async move { fut.await.into_response() })
        });
        self.routes
            .entry(method)
            .or_default()
            .add(pattern, wrapped)
            .map_err(|e| ForgeError::Internal(format!("invalid route `{pattern}`: {e}")))?;
        Ok(self)
    }

    /// Registers a handler for `method` and `pattern` (e.g. `"/api/messages/:id"`).
    #[cfg(target_arch = "wasm32")]
    pub fn route<F, Fut, R>(
        mut self,
        method: Method,
        pattern: &str,
        handler: F,
    ) -> crate::error::Result<Self>
    where
        F: Fn(Request) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = R> + 'static,
        R: IntoResponse + 'static,
    {
        let wrapped: HandlerFn = Arc::new(move |req| {
            let fut = handler(req);
            Box::pin(async move { fut.await.into_response() })
        });
        self.routes
            .entry(method)
            .or_default()
            .add(pattern, wrapped)
            .map_err(|e| ForgeError::Internal(format!("invalid route `{pattern}`: {e}")))?;
        Ok(self)
    }

    /// Registers a `GET` route.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn get<F, Fut, R>(self, pattern: &str, handler: F) -> crate::error::Result<Self>
    where
        F: Fn(Request) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = R> + Send + 'static,
        R: IntoResponse + 'static,
    {
        self.route(Method::GET, pattern, handler)
    }

    /// Registers a `GET` route.
    #[cfg(target_arch = "wasm32")]
    pub fn get<F, Fut, R>(self, pattern: &str, handler: F) -> crate::error::Result<Self>
    where
        F: Fn(Request) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = R> + 'static,
        R: IntoResponse + 'static,
    {
        self.route(Method::GET, pattern, handler)
    }

    /// Registers a `POST` route.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn post<F, Fut, R>(self, pattern: &str, handler: F) -> crate::error::Result<Self>
    where
        F: Fn(Request) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = R> + Send + 'static,
        R: IntoResponse + 'static,
    {
        self.route(Method::POST, pattern, handler)
    }

    /// Registers a `POST` route.
    #[cfg(target_arch = "wasm32")]
    pub fn post<F, Fut, R>(self, pattern: &str, handler: F) -> crate::error::Result<Self>
    where
        F: Fn(Request) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = R> + 'static,
        R: IntoResponse + 'static,
    {
        self.route(Method::POST, pattern, handler)
    }

    /// Registers a `PUT` route.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn put<F, Fut, R>(self, pattern: &str, handler: F) -> crate::error::Result<Self>
    where
        F: Fn(Request) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = R> + Send + 'static,
        R: IntoResponse + 'static,
    {
        self.route(Method::PUT, pattern, handler)
    }

    /// Registers a `PUT` route.
    #[cfg(target_arch = "wasm32")]
    pub fn put<F, Fut, R>(self, pattern: &str, handler: F) -> crate::error::Result<Self>
    where
        F: Fn(Request) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = R> + 'static,
        R: IntoResponse + 'static,
    {
        self.route(Method::PUT, pattern, handler)
    }

    /// Registers a `DELETE` route.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn delete<F, Fut, R>(self, pattern: &str, handler: F) -> crate::error::Result<Self>
    where
        F: Fn(Request) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = R> + Send + 'static,
        R: IntoResponse + 'static,
    {
        self.route(Method::DELETE, pattern, handler)
    }

    /// Registers a `DELETE` route.
    #[cfg(target_arch = "wasm32")]
    pub fn delete<F, Fut, R>(self, pattern: &str, handler: F) -> crate::error::Result<Self>
    where
        F: Fn(Request) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = R> + 'static,
        R: IntoResponse + 'static,
    {
        self.route(Method::DELETE, pattern, handler)
    }

    /// Dispatches a [`Request`] through the body-size check, middleware pipeline, and matched handler.
    pub fn handle<'a>(&'a self, mut req: Request) -> BoxFuture<'a, Response> {
        Box::pin(async move {
            if req.body().len() > self.max_body_bytes {
                return ForgeError::PayloadTooLarge {
                    max_bytes: self.max_body_bytes,
                }
                .into_response();
            }

            let handler = if let Some(matcher) = self.routes.get(req.method())
                && let Some(matched) = matcher.best_match(req.path())
            {
                let mut params = PathParams::new();
                for (k, v) in matched.captures().iter() {
                    params.insert(k, v);
                }
                let handler = matched.handler();
                req.set_path_params(params);
                handler
            } else {
                &self.fallback
            };

            Next::new(&self.middlewares, handler).run(req).await
        })
    }
}
