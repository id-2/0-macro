//! S3 object storage backend and isolated temporary staging helpers (RX-10).

use std::collections::HashMap;
use std::sync::RwLock;

use aws_sdk_s3::primitives::ByteStream;
use s3_key::document_key_url_path;
use uuid::Uuid;

use super::StorageError;

/// Isolated S3 key prefix for temporary upload staging outside standard `ObjectCreated` event paths.
pub const STAGING_OBJECT_PREFIX: &str = "_rox_tmp_staging/";

/// Builds the isolated temporary staging key for an in-flight upload.
pub fn staging_object_key(upload_id: Uuid) -> String {
    format!("{STAGING_OBJECT_PREFIX}{upload_id}")
}

/// Returns `true` when `key` lies under the isolated staging prefix.
pub fn is_staging_key(key: &str) -> bool {
    key.starts_with(STAGING_OBJECT_PREFIX)
}

/// Stored object retrieved from an S3 backend.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct S3StoredObject {
    /// Object key in the S3 bucket.
    pub key: String,
    /// MIME content type stored alongside the object.
    pub content_type: String,
    /// Raw object bytes.
    pub bytes: Vec<u8>,
    /// Whether the object is currently marked as trashed (soft-deleted before purge).
    pub trashed: bool,
}

/// Metadata returned by an S3 `HEAD` request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct S3ObjectHead {
    /// Object key in the S3 bucket.
    pub key: String,
    /// MIME content type of the object.
    pub content_type: String,
    /// Object byte size.
    pub size_bytes: i64,
    /// Whether the object is currently marked as trashed.
    pub trashed: bool,
}

/// Abstraction over S3-compatible object storage used for active S3 objects,
/// legacy unregistered S3 links, and isolated staging payloads.
#[async_trait::async_trait]
pub trait S3ObjectBackend: Send + Sync {
    /// Writes `bytes` to `key` with the given `content_type`.
    async fn put_object(
        &self,
        key: &str,
        content_type: &str,
        bytes: Vec<u8>,
    ) -> Result<(), StorageError>;

    /// Reads the full object at `key`, or `Ok(None)` when missing.
    async fn get_object(&self, key: &str) -> Result<Option<S3StoredObject>, StorageError>;

    /// Fetches metadata for `key` via `HEAD`, or `Ok(None)` when missing.
    async fn head_object(&self, key: &str) -> Result<Option<S3ObjectHead>, StorageError>;

    /// Reads an inclusive byte range `[start..=end_inclusive]` from `key`, or `Ok(None)` when missing.
    async fn get_range(
        &self,
        key: &str,
        start: u64,
        end_inclusive: u64,
    ) -> Result<Option<Vec<u8>>, StorageError>;

    /// Copies an object server-side within the same bucket.
    async fn copy_object(
        &self,
        source_key: &str,
        destination_key: &str,
    ) -> Result<(), StorageError>;

    /// Marks an S3 object as trashed or restored without freeing bytes. Returns `false` if missing.
    async fn set_trashed(&self, key: &str, trashed: bool) -> Result<bool, StorageError>;

    /// Permanently removes `key` from the bucket (idempotent if already absent).
    async fn delete_object(&self, key: &str) -> Result<(), StorageError>;
}

/// Production [`S3ObjectBackend`] backed by `aws_sdk_s3::Client`.
#[derive(Clone, Debug)]
pub struct AwsS3ObjectBackend {
    client: aws_sdk_s3::Client,
    bucket: String,
}

impl AwsS3ObjectBackend {
    /// Constructs an S3 backend bound to `bucket`.
    pub fn new(client: aws_sdk_s3::Client, bucket: impl Into<String>) -> Self {
        Self {
            client,
            bucket: bucket.into(),
        }
    }

    /// Returns the configured bucket name.
    pub fn bucket(&self) -> &str {
        &self.bucket
    }
}

#[async_trait::async_trait]
impl S3ObjectBackend for AwsS3ObjectBackend {
    async fn put_object(
        &self,
        key: &str,
        content_type: &str,
        bytes: Vec<u8>,
    ) -> Result<(), StorageError> {
        self.client
            .put_object()
            .bucket(&self.bucket)
            .key(key)
            .content_type(content_type)
            .body(ByteStream::from(bytes))
            .send()
            .await
            .map_err(|err| StorageError::S3(format!("put_object failed for `{key}`: {err}")))?;
        Ok(())
    }

    async fn get_object(&self, key: &str) -> Result<Option<S3StoredObject>, StorageError> {
        let resp = self
            .client
            .get_object()
            .bucket(&self.bucket)
            .key(key)
            .send()
            .await;

        match resp {
            Err(err) if err.as_service_error().map(|e| e.is_no_such_key()) == Some(true) => {
                Ok(None)
            }
            Err(err) => Err(StorageError::S3(format!(
                "get_object failed for `{key}`: {err}"
            ))),
            Ok(output) => {
                let content_type = output
                    .content_type()
                    .unwrap_or("application/octet-stream")
                    .to_owned();
                let trashed = output
                    .metadata()
                    .and_then(|meta| meta.get("rox_trashed"))
                    .is_some_and(|v| v == "true");
                let bytes = output
                    .body
                    .collect()
                    .await
                    .map_err(|err| {
                        StorageError::S3(format!("reading get_object body `{key}` failed: {err}"))
                    })?
                    .into_bytes()
                    .to_vec();
                Ok(Some(S3StoredObject {
                    key: key.to_owned(),
                    content_type,
                    bytes,
                    trashed,
                }))
            }
        }
    }

    async fn head_object(&self, key: &str) -> Result<Option<S3ObjectHead>, StorageError> {
        let resp = self
            .client
            .head_object()
            .bucket(&self.bucket)
            .key(key)
            .send()
            .await;

        match resp {
            Err(err) if err.as_service_error().map(|e| e.is_not_found()) == Some(true) => Ok(None),
            Err(err) => Err(StorageError::S3(format!(
                "head_object failed for `{key}`: {err}"
            ))),
            Ok(output) => {
                let content_type = output
                    .content_type()
                    .unwrap_or("application/octet-stream")
                    .to_owned();
                let size_bytes = output.content_length().unwrap_or(0);
                let trashed = output
                    .metadata()
                    .and_then(|meta| meta.get("rox_trashed"))
                    .is_some_and(|v| v == "true");
                Ok(Some(S3ObjectHead {
                    key: key.to_owned(),
                    content_type,
                    size_bytes,
                    trashed,
                }))
            }
        }
    }

    async fn get_range(
        &self,
        key: &str,
        start: u64,
        end_inclusive: u64,
    ) -> Result<Option<Vec<u8>>, StorageError> {
        if start > end_inclusive {
            return Err(StorageError::InvalidRange {
                start,
                end_inclusive,
            });
        }

        let range_header = format!("bytes={start}-{end_inclusive}");
        let resp = self
            .client
            .get_object()
            .bucket(&self.bucket)
            .key(key)
            .range(range_header)
            .send()
            .await;

        match resp {
            Err(err) if err.as_service_error().map(|e| e.is_no_such_key()) == Some(true) => {
                Ok(None)
            }
            Err(err) => Err(StorageError::S3(format!(
                "get_range failed for `{key}`: {err}"
            ))),
            Ok(output) => {
                let bytes = output
                    .body
                    .collect()
                    .await
                    .map_err(|err| {
                        StorageError::S3(format!("reading get_range body `{key}` failed: {err}"))
                    })?
                    .into_bytes()
                    .to_vec();
                Ok(Some(bytes))
            }
        }
    }

    async fn copy_object(
        &self,
        source_key: &str,
        destination_key: &str,
    ) -> Result<(), StorageError> {
        self.client
            .copy_object()
            .bucket(&self.bucket)
            .copy_source(format!(
                "{}/{}",
                self.bucket,
                document_key_url_path(source_key)
            ))
            .key(destination_key)
            .send()
            .await
            .map_err(|err| {
                StorageError::S3(format!(
                    "copy_object `{source_key}` -> `{destination_key}` failed: {err}"
                ))
            })?;
        Ok(())
    }

    async fn set_trashed(&self, key: &str, trashed: bool) -> Result<bool, StorageError> {
        let Some(head) = self.head_object(key).await? else {
            return Ok(false);
        };

        self.client
            .copy_object()
            .bucket(&self.bucket)
            .copy_source(format!("{}/{}", self.bucket, document_key_url_path(key)))
            .key(key)
            .content_type(head.content_type)
            .metadata_directive(aws_sdk_s3::types::MetadataDirective::Replace)
            .metadata("rox_trashed", if trashed { "true" } else { "false" })
            .send()
            .await
            .map_err(|err| StorageError::S3(format!("set_trashed failed for `{key}`: {err}")))?;
        Ok(true)
    }

    async fn delete_object(&self, key: &str) -> Result<(), StorageError> {
        self.client
            .delete_object()
            .bucket(&self.bucket)
            .key(key)
            .send()
            .await
            .map_err(|err| StorageError::S3(format!("delete_object failed for `{key}`: {err}")))?;
        Ok(())
    }
}

/// Deterministic in-memory [`S3ObjectBackend`] for testing S3 storage, legacy links, and staging cleanup.
#[derive(Debug, Default)]
pub struct InMemoryS3Backend {
    objects: RwLock<HashMap<String, S3StoredObject>>,
}

impl InMemoryS3Backend {
    /// Creates an empty in-memory S3 bucket.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns all currently stored keys under [`STAGING_OBJECT_PREFIX`].
    pub fn staging_keys(&self) -> Vec<String> {
        let guard = self
            .objects
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut keys: Vec<String> = guard
            .keys()
            .filter(|k| is_staging_key(k))
            .cloned()
            .collect();
        keys.sort();
        keys
    }

    /// Returns `true` if `key` currently exists in the in-memory bucket.
    pub fn contains_key(&self, key: &str) -> bool {
        self.objects
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .contains_key(key)
    }

    /// Returns the total count of stored objects (including staging keys).
    pub fn object_count(&self) -> usize {
        self.objects
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .len()
    }
}

#[async_trait::async_trait]
impl S3ObjectBackend for InMemoryS3Backend {
    async fn put_object(
        &self,
        key: &str,
        content_type: &str,
        bytes: Vec<u8>,
    ) -> Result<(), StorageError> {
        let mut guard = self
            .objects
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.insert(
            key.to_owned(),
            S3StoredObject {
                key: key.to_owned(),
                content_type: content_type.to_owned(),
                bytes,
                trashed: false,
            },
        );
        Ok(())
    }

    async fn get_object(&self, key: &str) -> Result<Option<S3StoredObject>, StorageError> {
        let guard = self
            .objects
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        Ok(guard.get(key).cloned())
    }

    async fn head_object(&self, key: &str) -> Result<Option<S3ObjectHead>, StorageError> {
        let guard = self
            .objects
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        Ok(guard.get(key).map(|obj| S3ObjectHead {
            key: obj.key.clone(),
            content_type: obj.content_type.clone(),
            size_bytes: obj.bytes.len() as i64,
            trashed: obj.trashed,
        }))
    }

    async fn get_range(
        &self,
        key: &str,
        start: u64,
        end_inclusive: u64,
    ) -> Result<Option<Vec<u8>>, StorageError> {
        if start > end_inclusive {
            return Err(StorageError::InvalidRange {
                start,
                end_inclusive,
            });
        }

        let guard = self
            .objects
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let Some(obj) = guard.get(key) else {
            return Ok(None);
        };
        if obj.bytes.is_empty() {
            return Err(StorageError::InvalidRange {
                start,
                end_inclusive,
            });
        }
        let start_idx = usize::try_from(start).map_err(|_| StorageError::InvalidRange {
            start,
            end_inclusive,
        })?;
        if start_idx >= obj.bytes.len() {
            return Err(StorageError::InvalidRange {
                start,
                end_inclusive,
            });
        }
        let end_idx = usize::try_from(end_inclusive)
            .unwrap_or(usize::MAX)
            .min(obj.bytes.len() - 1);
        Ok(Some(obj.bytes[start_idx..=end_idx].to_vec()))
    }

    async fn copy_object(
        &self,
        source_key: &str,
        destination_key: &str,
    ) -> Result<(), StorageError> {
        let mut guard = self
            .objects
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let source = guard
            .get(source_key)
            .cloned()
            .ok_or_else(|| StorageError::NotFound {
                object_id: source_key.to_owned(),
                version_id: "s3".to_owned(),
            })?;
        guard.insert(
            destination_key.to_owned(),
            S3StoredObject {
                key: destination_key.to_owned(),
                content_type: source.content_type,
                bytes: source.bytes,
                trashed: false,
            },
        );
        Ok(())
    }

    async fn set_trashed(&self, key: &str, trashed: bool) -> Result<bool, StorageError> {
        let mut guard = self
            .objects
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let Some(obj) = guard.get_mut(key) else {
            return Ok(false);
        };
        obj.trashed = trashed;
        Ok(true)
    }

    async fn delete_object(&self, key: &str) -> Result<(), StorageError> {
        let mut guard = self
            .objects
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.remove(key);
        Ok(())
    }
}
