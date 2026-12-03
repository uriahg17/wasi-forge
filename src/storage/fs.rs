//! Native local-filesystem [`ObjectStore`] with path-traversal protection.

use std::fs;
use std::ops::Range;
use std::path::{Path, PathBuf};

use bytes::Bytes;

use crate::error::{ForgeError, Result};
use crate::storage::{ObjectData, ObjectList, ObjectMeta, ObjectStore, validate_key};

/// Local filesystem object store rooted at a fixed directory.
#[derive(Debug, Clone)]
pub struct FsObjectStore {
    root: PathBuf,
}

impl FsObjectStore {
    /// Creates or opens a local filesystem store rooted at `root`.
    pub fn new(root: impl AsRef<Path>) -> Result<Self> {
        fs::create_dir_all(root.as_ref())
            .map_err(|e| ForgeError::Internal(format!("create object store dir failed: {e}")))?;
        let canonical = fs::canonicalize(root.as_ref()).map_err(|e| {
            ForgeError::Internal(format!("canonicalize object store dir failed: {e}"))
        })?;
        Ok(Self { root: canonical })
    }

    fn resolve(&self, key: &str) -> Result<PathBuf> {
        let key = validate_key(key)?;
        let target = self.root.join(key);
        if !target.starts_with(&self.root) {
            return Err(ForgeError::BadRequest(format!(
                "invalid object key `{key}`"
            )));
        }
        Ok(target)
    }
}

#[async_trait::async_trait]
impl ObjectStore for FsObjectStore {
    async fn get(&self, key: &str) -> Result<Option<ObjectData>> {
        let path = self.resolve(key)?;
        match fs::read(&path) {
            Ok(data) => {
                let ct = mime_guess::from_path(&path)
                    .first()
                    .map(|m| m.essence_str().to_owned());
                let size = data.len() as u64;
                Ok(Some(ObjectData {
                    bytes: Bytes::from(data),
                    meta: ObjectMeta {
                        key: key.to_owned(),
                        size,
                        content_type: ct,
                    },
                }))
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(ForgeError::Internal(format!("fs read failed: {e}"))),
        }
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
        let path = self.resolve(key)?;
        match fs::metadata(&path) {
            Ok(m) if m.is_file() => {
                let ct = mime_guess::from_path(&path)
                    .first()
                    .map(|g| g.essence_str().to_owned());
                Ok(Some(ObjectMeta {
                    key: key.to_owned(),
                    size: m.len(),
                    content_type: ct,
                }))
            }
            Ok(_) => Ok(None),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(ForgeError::Internal(format!("fs head failed: {e}"))),
        }
    }

    async fn put(&self, key: &str, body: Bytes, _content_type: Option<&str>) -> Result<()> {
        let path = self.resolve(key)?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| ForgeError::Internal(format!("fs mkdir failed: {e}")))?;
        }
        fs::write(&path, body.as_ref())
            .map_err(|e| ForgeError::Internal(format!("fs write failed: {e}")))
    }

    async fn delete(&self, key: &str) -> Result<()> {
        let path = self.resolve(key)?;
        match fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(ForgeError::Internal(format!("fs delete failed: {e}"))),
        }
    }

    async fn list(&self, prefix: &str, limit: usize) -> Result<ObjectList> {
        let mut objects = Vec::new();
        collect_files(&self.root, &self.root, prefix, limit, &mut objects)?;
        Ok(ObjectList {
            objects,
            next_cursor: None,
        })
    }
}

fn collect_files(
    root: &Path,
    dir: &Path,
    prefix: &str,
    limit: usize,
    out: &mut Vec<ObjectMeta>,
) -> Result<()> {
    if out.len() >= limit {
        return Ok(());
    }
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(ForgeError::Internal(format!("fs read_dir failed: {e}"))),
    };
    for entry in entries {
        if out.len() >= limit {
            break;
        }
        let entry = entry.map_err(|e| ForgeError::Internal(format!("fs dir entry failed: {e}")))?;
        let path = entry.path();
        if path.is_dir() {
            collect_files(root, &path, prefix, limit, out)?;
        } else if path.is_file()
            && let Ok(rel) = path.strip_prefix(root)
        {
            let key = rel.to_string_lossy().replace('\\', "/");
            if key.starts_with(prefix) {
                let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
                let ct = mime_guess::from_path(&path)
                    .first()
                    .map(|g| g.essence_str().to_owned());
                out.push(ObjectMeta {
                    key,
                    size,
                    content_type: ct,
                });
            }
        }
    }
    Ok(())
}
