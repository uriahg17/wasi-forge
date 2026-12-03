# ADR 0008: Object Storage

- **Status:** Accepted (Phase 1)

## Context
Mailflare stores raw inbound/outbound `.eml` bodies, attachments, imports, backups, spam-cache entries, and Drive files in `env.BUCKET` (Cloudflare R2 in Workers; local filesystem in Node dev; optional AWS S3 or Backblaze B2 via SigV4). Native `aws-sdk-s3` cannot compile to Wasm and pulls heavy `tokio`/`rustls` dependencies.

## Decision
Define a small, runtime-neutral `wasi_forge::storage::ObjectStore` trait:
- `get(key) -> Result<Option<ObjectData>>`
- `get_range(key, range) -> Result<Option<ObjectData>>`
- `head(key) -> Result<Option<ObjectMeta>>`
- `put(key, bytes, meta) -> Result<()>`
- `delete(key) -> Result<()>`
- `list(prefix, cursor, limit) -> Result<ObjectList>`

Adapters:
- **Milestone A:** Cloudflare R2 (`worker::Bucket`, `env.bucket("BUCKET")`), Native local filesystem (`std::fs` with path-traversal canonicalization guard), and `MemoryObjectStore` for `TestApp`.
- **Milestone H:** S3 / Backblaze B2 adapter using hand-rolled AWS SigV4 (`hmac` + `sha2`, verified on both Wasm targets) over `wasi_forge::http::HttpClient`.

## Consequences
- Attachment download, raw `.eml` storage, and unit tests all share one clean interface.
- Path-traversal and key-prefix sanitization live once in `wasi_forge::storage` and are covered by property tests.
