//! `wasi-forge` — Runtime-neutral pure-Rust full-stack WebAssembly web framework.
//!
//! Designed for Cloudflare Workers (`wasm32-unknown-unknown`), Spin/Wasmtime (`wasm32-wasip2`),
//! and native local development/testing (`serve` + `native-sqlite`).

pub mod auth;
pub mod authz;
pub mod config;
pub mod db;
pub mod error;
pub mod http_client;
pub mod mail;
pub mod middleware;
pub mod pagination;
pub mod queue;
pub mod rate_limit;
pub mod realtime;
pub mod request;
pub mod response;
pub mod router;
pub mod runtime;
pub mod seed;
pub mod storage;
pub mod testing;
pub mod validation;

pub use error::{ForgeError, Result, ValidationErrors};
pub use pagination::{Page, PageRequest};
pub use request::Request;
pub use response::{Binary, Html, IntoResponse, Json, Redirect, Response};
pub use router::Router;

#[cfg(all(test, feature = "native-sqlite"))]
mod tests {
    use bytes::Bytes;
    use http::StatusCode;

    use crate::auth::{DbSessionStore, SessionStore, password};
    use crate::db::sqlite::SqliteDatabase;
    use crate::db::{Migration, run_migrations};
    use crate::middleware::{OriginCsrfMiddleware, RequestIdMiddleware, SecurityHeadersMiddleware};
    use crate::storage::{MemoryObjectStore, ObjectStore, validate_key};
    use crate::testing::TestApp;
    use crate::{Json, Router};

    #[tokio::test]
    async fn router_middleware_and_body_limit() {
        let router = Router::new()
            .max_body_bytes(16)
            .layer(RequestIdMiddleware)
            .layer(SecurityHeadersMiddleware::default())
            .layer(OriginCsrfMiddleware::new(vec![
                "http://localhost:8787".to_owned(),
            ]))
            .get("/hello/:name", |req| async move {
                let name = req.path_params().get("name").unwrap_or("world").to_owned();
                Json(serde_json::json!({ "hello": name }))
            })
            .ok()
            .unwrap_or_default();

        let app = TestApp::new(router);
        let resp = app.get("/hello/wasi-forge", &[]).await;
        assert_eq!(resp.status(), StatusCode::OK);
        assert!(resp.headers().contains_key("x-request-id"));
        assert_eq!(
            resp.headers()
                .get("x-frame-options")
                .and_then(|v| v.to_str().ok()),
            Some("DENY")
        );

        let too_big = app
            .request(
                http::Method::POST,
                "/hello/wasi-forge",
                &[],
                Bytes::from_static(b"01234567890123456789"),
            )
            .await;
        assert_eq!(too_big.status(), StatusCode::PAYLOAD_TOO_LARGE);
    }

    #[tokio::test]
    async fn router_uses_longest_path_body_limit_override() {
        let default_limit = crate::request::DEFAULT_MAX_BODY_BYTES;
        let broad_limit = default_limit + 2 * 1024 * 1024;
        let specific_limit = default_limit + 1024 * 1024;
        let router = Router::new()
            .max_body_bytes_for("/api", broad_limit)
            .max_body_bytes_for("/api/ai/uploads", specific_limit)
            .post("/api/ai/uploads", |req| async move {
                Json(serde_json::json!({"size":req.body().len()}))
            })
            .and_then(|router| {
                router.post("/api/other", |req| async move {
                    Json(serde_json::json!({"size":req.body().len()}))
                })
            })
            .and_then(|router| {
                router.post("/other", |req| async move {
                    Json(serde_json::json!({"size":req.body().len()}))
                })
            })
            .unwrap_or_default();
        assert_eq!(router.get_max_body_bytes(), default_limit);
        assert_eq!(
            router.max_body_bytes_for_path("/api/ai/uploads"),
            specific_limit
        );
        assert_eq!(router.max_body_bytes_for_path("/api/other"), broad_limit);

        let app = TestApp::new(router);
        let above_default = Bytes::from(vec![b'x'; default_limit + 1]);
        let accepted = app
            .request(
                http::Method::POST,
                "/api/ai/uploads",
                &[],
                above_default.clone(),
            )
            .await;
        assert_eq!(accepted.status(), StatusCode::OK);

        let above_specific = Bytes::from(vec![b'x'; specific_limit + 1]);
        let rejected_by_specific = app
            .request(
                http::Method::POST,
                "/api/ai/uploads",
                &[],
                above_specific.clone(),
            )
            .await;
        assert_eq!(rejected_by_specific.status(), StatusCode::PAYLOAD_TOO_LARGE);

        let accepted_by_broad = app
            .request(http::Method::POST, "/api/other", &[], above_specific)
            .await;
        assert_eq!(accepted_by_broad.status(), StatusCode::OK);

        let rejected_by_default = app
            .request(http::Method::POST, "/other", &[], above_default)
            .await;
        assert_eq!(rejected_by_default.status(), StatusCode::PAYLOAD_TOO_LARGE);
    }

    #[tokio::test]
    async fn sessions_and_password_sentinel() {
        let db = SqliteDatabase::in_memory()
            .ok()
            .unwrap_or_else(|| unreachable!());
        let migrations = [Migration {
            version: "0001",
            name: "sessions",
            sqlite_sql: "CREATE TABLE sessions (
                id TEXT PRIMARY KEY NOT NULL,
                user_id TEXT NOT NULL,
                token_hash TEXT UNIQUE NOT NULL,
                created_at INTEGER NOT NULL,
                expires_at INTEGER NOT NULL
            );",
            postgres_sql: None,
            mysql_sql: None,
        }];
        let applied = run_migrations(&db, &migrations).await.unwrap_or(0);
        assert_eq!(applied, 1);

        let store = DbSessionStore::new(&db);
        let issued = store.create("u1", 1_000, 3_600).await.ok();
        assert!(issued.is_some());
        if let Some(issued) = issued {
            let valid = store.verify(&issued.raw_token, 2_000).await.ok().flatten();
            assert_eq!(valid.as_ref().map(|s| s.user_id.as_str()), Some("u1"));

            let expired = store.verify(&issued.raw_token, 5_000).await.ok().flatten();
            assert!(expired.is_none());

            let revoked = store.revoke_all_for_user("u1").await.unwrap_or(0);
            assert_eq!(revoked, 1);
        }

        assert_eq!(
            password::verify_password("anything", password::PASSKEY_ONLY_SENTINEL).ok(),
            Some(false)
        );
        let hashed = password::hash_password("secret123", 4)
            .ok()
            .unwrap_or_default();
        assert_eq!(
            password::verify_password("secret123", &hashed).ok(),
            Some(true)
        );
        assert_eq!(
            password::verify_password("wrong", &hashed).ok(),
            Some(false)
        );
    }

    #[tokio::test]
    async fn object_store_rejects_traversal() {
        assert!(validate_key("../etc/passwd").is_err());
        assert!(validate_key("/abs/path").is_err());
        assert!(validate_key("a//b").is_err());
        assert!(validate_key("attachments/msg1/file.pdf").is_ok());

        let store = MemoryObjectStore::new();
        let _ = store
            .put(
                "attachments/m1/a.txt",
                Bytes::from_static(b"hello"),
                Some("text/plain"),
            )
            .await;
        let got = store.get("attachments/m1/a.txt").await.ok().flatten();
        assert_eq!(got.map(|o| o.bytes), Some(Bytes::from_static(b"hello")));
    }
}
