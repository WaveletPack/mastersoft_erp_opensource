//! Object storage for documents and question papers.
//!
//! With `CAMPUS_S3_ENDPOINT` set, objects live in an S3-compatible store
//! (RustFS/MinIO). Otherwise they stay on the local filesystem under
//! `CAMPUS_UPLOAD_DIR` (default `./data/uploads`) with opaque keys. Keys are
//! validated on read, so a stored key can never escape the root.

use std::path::{Component, Path, PathBuf};

use sha2::{Digest, Sha256};
use uuid::Uuid;

use super::s3::{self, S3Config};
use crate::error::{ApiError, ApiResult};

/// A stored object's metadata.
pub struct StoredObject {
    pub storage_key: String,
    pub size_bytes: i64,
    pub checksum: String,
}

fn root() -> PathBuf {
    std::env::var("CAMPUS_UPLOAD_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("data/uploads"))
}

/// Rejects empty, absolute or traversing keys.
fn safe_key(storage_key: &str) -> ApiResult<&Path> {
    let path = Path::new(storage_key);
    if storage_key.is_empty() {
        return Err(ApiError::validation("storage_key", "is empty"));
    }
    if path.is_absolute()
        || path
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err(ApiError::validation("storage_key", "is not a safe key"));
    }
    Ok(path)
}

fn safe_file_name(file_name: &str) -> String {
    let cleaned: String = file_name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let cleaned = cleaned.trim_matches('.').trim_matches('_');
    if cleaned.is_empty() {
        "document.bin".to_string()
    } else {
        cleaned.chars().take(80).collect()
    }
}

/// Writes bytes under `<tenant>/<owner>/` and returns the stored metadata.
pub async fn put(
    tenant: Uuid,
    owner: &str,
    file_name: &str,
    bytes: &[u8],
) -> ApiResult<StoredObject> {
    let owner = safe_file_name(owner);
    let file_name = safe_file_name(file_name);
    let storage_key = format!("{tenant}/{owner}/{}-{file_name}", Uuid::new_v4());
    // Validate the key even for the remote backend.
    safe_key(&storage_key)?;
    if let Some(config) = S3Config::from_env() {
        s3::put(&config, &storage_key, bytes).await?;
    } else {
        let path = root().join(safe_key(&storage_key)?);
        if let Some(parent) = path.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        tokio::fs::write(&path, bytes).await?;
    }
    let checksum = format!("{:x}", Sha256::digest(bytes));
    Ok(StoredObject {
        storage_key,
        size_bytes: bytes.len() as i64,
        checksum,
    })
}

/// Reads a stored object back.
pub async fn get(storage_key: &str) -> ApiResult<Vec<u8>> {
    safe_key(storage_key)?;
    if let Some(config) = S3Config::from_env() {
        return s3::get(&config, storage_key).await;
    }
    let path = root().join(safe_key(storage_key)?);
    Ok(tokio::fs::read(path).await?)
}

/// Removes a stored object; a missing file is not an error.
pub async fn remove(storage_key: &str) -> ApiResult<()> {
    safe_key(storage_key)?;
    if let Some(config) = S3Config::from_env() {
        return s3::remove(&config, storage_key).await;
    }
    let path = root().join(safe_key(storage_key)?);
    match tokio::fs::remove_file(path).await {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(err.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_cannot_escape_the_root() {
        assert!(safe_key("../etc/passwd").is_err());
        assert!(safe_key("/etc/passwd").is_err());
        assert!(safe_key("").is_err());
        assert!(safe_key("tenant/owner/file.pdf").is_ok());
    }

    #[test]
    fn file_names_are_sanitised() {
        let cleaned = safe_file_name("../../etc/passwd");
        assert!(!cleaned.contains('/'));
        assert_ne!(cleaned, "..");
        assert_eq!(safe_file_name(""), "document.bin");
    }
}
