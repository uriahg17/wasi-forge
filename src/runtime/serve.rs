//! Native HTTP/1.1 development server adapter (`feature = "serve"`).

use std::net::SocketAddr;
use std::sync::Arc;

use bytes::Bytes;
use http_body_util::{BodyExt, Full, Limited};
use hyper::body::Incoming;
use hyper::service::service_fn;
use hyper_util::rt::{TokioExecutor, TokioIo};
use hyper_util::server::conn::auto::Builder;
use tokio::net::TcpListener;

use crate::error::{ForgeError, Result};
use crate::request::Request;
use crate::response::IntoResponse;
use crate::router::Router;

/// Runs a native HTTP server serving `router` on `addr`.
pub async fn serve(addr: SocketAddr, router: Arc<Router>) -> Result<()> {
    let listener = TcpListener::bind(addr)
        .await
        .map_err(|e| ForgeError::Internal(format!("bind {addr} failed: {e}")))?;

    loop {
        let (stream, _peer) = listener
            .accept()
            .await
            .map_err(|e| ForgeError::Internal(format!("accept failed: {e}")))?;
        let router = Arc::clone(&router);
        tokio::spawn(async move {
            let io = TokioIo::new(stream);
            let svc = service_fn(move |req: http::Request<Incoming>| {
                let router = Arc::clone(&router);
                async move {
                    let max_bytes = router.max_body_bytes_for_path(req.uri().path());
                    let (parts, body) = req.into_parts();
                    let limited = Limited::new(body, max_bytes);
                    let resp = match limited.collect().await {
                        Ok(collected) => {
                            let bytes = collected.to_bytes();
                            let forge_req = Request::new(http::Request::from_parts(parts, bytes));
                            router.handle(forge_req).await
                        }
                        Err(_) => ForgeError::PayloadTooLarge { max_bytes }.into_response(),
                    };
                    let (rparts, rbody) = resp.into_parts();
                    Ok::<_, std::convert::Infallible>(http::Response::from_parts(
                        rparts,
                        Full::new(rbody),
                    ))
                }
            });
            let _ = Builder::new(TokioExecutor::new())
                .serve_connection(io, svc)
                .await;
        });
    }
}

/// Converts a buffered `Bytes` response for testing or custom native loops.
#[must_use]
pub fn into_full_response(resp: crate::response::Response) -> http::Response<Full<Bytes>> {
    let (parts, body) = resp.into_parts();
    http::Response::from_parts(parts, Full::new(body))
}
