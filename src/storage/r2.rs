//! Cloudflare R2 [`ObjectStore`] adapter (`feature = "workers"`).

use std::ops::Range;

use bytes::Bytes;
use worker::{Bucket, HttpMetadata};

use crate::error::{ForgeError, Result};
use crate::storage::{ObjectData, ObjectList, ObjectMeta, ObjectStore, validate_key};

/// Wrapper around [`worker::Bucket`] implementing [`ObjectStore`].
pub struct R2Store {
    bucket: Bucket,
}

impl R2Store {
    /// Wraps a Cloudflare R2 bucket binding.
    #[must_use]
    pub fn new(bucket: Bucket) -> Self {
        Self { bucket }
    }
}

#[async_trait::async_trait(?Send)]
impl ObjectStore for R2Store {
    async fn get(&self, key: &str) -> Result<Option<ObjectData>> {
        let key = validate_key(key)?;
        let Some(obj) = self
            .bucket
            .get(key)
            .execute()
            .await
            .map_err(|e| ForgeError::Internal(format!("r2 get failed: {e}")))?
        else {
            return Ok(None);
        };
        let meta = ObjectMeta {
            key: obj.key(),
            size: obj.size(),
            content_type: obj.http_metadata().content_type,
        };
        let bytes = match obj.body() {
            Some(body) => body
                .bytes()
                .await
                .map_err(|e| ForgeError::Internal(format!("r2 body read failed: {e}")))?,
            None => Vec::new(),
        };
        Ok(Some(ObjectData {
            bytes: Bytes::from(bytes),
            meta,
        }))
    }

    async fn get_range(&self, key: &str, range: Range<u64>) -> Result<Option<ObjectData>> {
        let Some(obj) = self.get(key).await? else {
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
            meta: obj.meta,
        }))
    }

    async fn head(&self, key: &str) -> Result<Option<ObjectMeta>> {
        let key = validate_key(key)?;
        let Some(obj) = self
            .bucket
            .head(key)
            .await
            .map_err(|e| ForgeError::Internal(format!("r2 head failed: {e}")))?
        else {
            return Ok(None);
        };
        Ok(Some(ObjectMeta {
            key: obj.key(),
            size: obj.size(),
            content_type: obj.http_metadata().content_type,
        }))
    }

    async fn put(&self, key: &str, body: Bytes, content_type: Option<&str>) -> Result<()> {
        let key = validate_key(key)?;
        let mut req = self.bucket.put(key, body.to_vec());
        if let Some(ct) = content_type {
            req = req.http_metadata(HttpMetadata {
                content_type: Some(ct.to_owned()),
                ..HttpMetadata::default()
            });
        }
        req.execute()
            .await
            .map_err(|e| ForgeError::Internal(format!("r2 put failed: {e}")))?;
        Ok(())
    }

    async fn delete(&self, key: &str) -> Result<()> {
        let key = validate_key(key)?;
        self.bucket
            .delete(key)
            .await
            .map_err(|e| ForgeError::Internal(format!("r2 delete failed: {e}")))
    }

    async fn list(&self, prefix: &str, limit: usize) -> Result<ObjectList> {
        let lim = u32::try_from(limit).unwrap_or(u32::MAX);
        let res = self
            .bucket
            .list()
            .prefix(prefix)
            .limit(lim)
            .execute()
            .await
            .map_err(|e| ForgeError::Internal(format!("r2 list failed: {e}")))?;
        let objects = res
            .objects()
            .into_iter()
            .map(|o| ObjectMeta {
                key: o.key(),
                size: o.size(),
                content_type: o.http_metadata().content_type,
            })
            .collect();
        Ok(ObjectList {
            objects,
            next_cursor: res.cursor(),
        })
    }
}
