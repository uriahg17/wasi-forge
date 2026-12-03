//! Runtime-neutral object storage trait, key validation, and in-memory store.

use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::Mutex;

use bytes::Bytes;

use crate::error::{ForgeError, Result};

#[cfg(feature = "serve")]
pub mod fs;

#[cfg(feature = "workers")]
pub mod r2;

/// Object metadata returned by `head`, `get`, and `list`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectMeta {
    /// Object key.
    pub key: String,
    /// Size in bytes.
    pub size: u64,
    /// Optional MIME content type.
    pub content_type: Option<String>,
}

/// Object payload and metadata returned by `get` / `get_range`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectData {
    /// Raw bytes.
    pub bytes: Bytes,
    /// Object metadata.
    pub meta: ObjectMeta,
}

/// Paginated object listing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectList {
    /// Matching object metadata entries.
    pub objects: Vec<ObjectMeta>,
    /// Next cursor if results were truncated.
    pub next_cursor: Option<String>,
}

/// Validates an object key against path traversal, null bytes, and leading slashes.
pub fn validate_key(key: &str) -> Result<&str> {
    if key.is_empty()
        || key.starts_with('/')
        || key.contains('\0')
        || key.contains('\\')
        || key
            .split('/')
            .any(|seg| seg.is_empty() || seg == "." || seg == "..")
    {
        return Err(ForgeError::BadRequest(format!(
            "invalid object key `{key}`"
        )));
    }
    Ok(key)
}

/// Runtime-neutral async object storage trait (R2, local filesystem, memory, S3/B2).
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
pub trait ObjectStore: Send + Sync {
    /// Fetches an entire object by key.
    async fn get(&self, key: &str) -> Result<Option<ObjectData>>;

    /// Fetches a byte range of an object.
    async fn get_range(&self, key: &str, range: Range<u64>) -> Result<Option<ObjectData>>;

    /// Fetches object metadata without reading the body.
    async fn head(&self, key: &str) -> Result<Option<ObjectMeta>>;

    /// Stores or overwrites an object.
    async fn put(&self, key: &str, body: Bytes, content_type: Option<&str>) -> Result<()>;

    /// Deletes an object if it exists.
    async fn delete(&self, key: &str) -> Result<()>;

    /// Lists objects matching `prefix`.
    async fn list(&self, prefix: &str, limit: usize) -> Result<ObjectList>;
}

/// In-memory [`ObjectStore`] for `TestApp` and unit tests.
#[derive(Debug, Default)]
pub struct MemoryObjectStore {
    entries: Mutex<BTreeMap<String, ObjectData>>,
}

impl MemoryObjectStore {
    /// Creates an empty [`MemoryObjectStore`].
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
impl ObjectStore for MemoryObjectStore {
    async fn get(&self, key: &str) -> Result<Option<ObjectData>> {
        let key = validate_key(key)?;
        let guard = self
            .entries
            .lock()
            .map_err(|_| ForgeError::Internal("memory store lock poisoned".to_owned()))?;
        Ok(guard.get(key).cloned())
    }

    async fn get_range(&self, key: &str, range: Range<u64>) -> Result<Option<ObjectData>> {
        let key = validate_key(key)?;
        let guard = self
            .entries
            .lock()
            .map_err(|_| ForgeError::Internal("memory store lock poisoned".to_owned()))?;
        let Some(obj) = guard.get(key) else {
            return Ok(None);
        };
        let len = obj.bytes.len();
        let start = usize::try_from(range.start).unwrap_or(len).min(len);
        let end = usize::try_from(range.end)
            .unwrap_or(len)
            .min(len)
            .max(start);
        Ok(Some(ObjectData {
            bytes: obj.bytes.slice(start..end),
            meta: obj.meta.clone(),
        }))
    }

    async fn head(&self, key: &str) -> Result<Option<ObjectMeta>> {
        let key = validate_key(key)?;
        let guard = self
            .entries
            .lock()
            .map_err(|_| ForgeError::Internal("memory store lock poisoned".to_owned()))?;
        Ok(guard.get(key).map(|o| o.meta.clone()))
    }

    async fn put(&self, key: &str, body: Bytes, content_type: Option<&str>) -> Result<()> {
        let key = validate_key(key)?;
        let meta = ObjectMeta {
            key: key.to_owned(),
            size: body.len() as u64,
            content_type: content_type.map(ToOwned::to_owned),
        };
        let mut guard = self
            .entries
            .lock()
            .map_err(|_| ForgeError::Internal("memory store lock poisoned".to_owned()))?;
        guard.insert(key.to_owned(), ObjectData { bytes: body, meta });
        Ok(())
    }

    async fn delete(&self, key: &str) -> Result<()> {
        let key = validate_key(key)?;
        let mut guard = self
            .entries
            .lock()
            .map_err(|_| ForgeError::Internal("memory store lock poisoned".to_owned()))?;
        guard.remove(key);
        Ok(())
    }

    async fn list(&self, prefix: &str, limit: usize) -> Result<ObjectList> {
        let guard = self
            .entries
            .lock()
            .map_err(|_| ForgeError::Internal("memory store lock poisoned".to_owned()))?;
        let objects: Vec<ObjectMeta> = guard
            .iter()
            .filter(|(k, _)| k.starts_with(prefix))
            .take(limit)
            .map(|(_, v)| v.meta.clone())
            .collect();
        Ok(ObjectList {
            objects,
            next_cursor: None,
        })
    }
}
