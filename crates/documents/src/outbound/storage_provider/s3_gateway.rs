//! Hardened S3-compatible HTTP gateway backed by Rox's server-side [`GoogleDriveAdapter`],
//! [`EnvelopeCipher`] (AES-256-GCM), and a deterministic `(bucket, key) -> fileId` pointer index.
//!
//! Designed specifically to eliminate all three blocking security/integrity flaws of
//! `nexryai/google-drive-s3`:
//! 1. **Strict SigV4 TTL enforcement**: verifies `X-Amz-Date` and `X-Amz-Expires` on presigned
//!    URLs (rejecting expired requests with HTTP `403` S3 XML `RequestExpired`), enforces clock
//!    skew on header-signed requests, and forbids `PUBLIC_READ_BUCKETS` (no unauthenticated reads).
//! 2. **Mandatory SHA-256 payload integrity on `PUT`**: verifies `x-amz-checksum-sha256` (base64
//!    SHA-256 in header and/or query) with `400 BadDigest` and `x-amz-content-sha256` (hex SHA-256
//!    when not `UNSIGNED-PAYLOAD`) with `400 XAmzContentSHA256Mismatch`, in addition to
//!    [`GoogleDriveAdapter`]'s post-upload dual ciphertext/plaintext SHA-256 readback verification.
//! 3. **Deterministic `fileId` pointer resolution**: every `PUT` creates a fresh immutable opaque
//!    Drive file (`obj_<upload_id>.roxe`) and atomically swaps the active `(bucket, key)` pointer
//!    in [`S3PointerIndex`] + [`StorageObjectRegistry`], completely eliminating Drive filename
//!    collisions on overwrite, `HEAD`, `GET`, `DELETE`, and `ListObjectsV2`.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, RwLock};

use axum::Router;
use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path, Request, State};
use axum::http::header::{self, HeaderMap, HeaderName, HeaderValue};
use axum::http::{Method, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, put};
use base64::Engine as _;
use chrono::{DateTime, Duration, NaiveDateTime, Utc};
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{PgPool, Row};
use user_quota::storage_quota::{StorageOwner, StorageOwnerKind};
use uuid::Uuid;
use zeroize::Zeroizing;

use super::StorageError;
use super::crypto::{ENVELOPE_OVERHEAD_BYTES, sha256_hex};
use super::drive::{DriveErrorKind, GoogleDriveAdapter};
use super::registry::{StorageObjectRecord, StorageObjectRegistry, StorageProviderKind};

type HmacSha256 = Hmac<Sha256>;

/// AWS SigV4 algorithm identifier.
pub const AWS4_ALGORITHM: &str = "AWS4-HMAC-SHA256";

/// AWS SigV4 marker indicating the payload hash is not bound into the canonical request.
pub const UNSIGNED_PAYLOAD: &str = "UNSIGNED-PAYLOAD";

/// Default maximum clock skew allowed for header-signed SigV4 requests (15 minutes).
pub const DEFAULT_MAX_CLOCK_SKEW_SECS: i64 = 900;

/// Default maximum allowed `X-Amz-Expires` TTL for presigned URLs (7 days, AWS SigV4 limit).
pub const DEFAULT_MAX_PRESIGN_EXPIRES_SECS: i64 = 604_800;

/// Default maximum object body size accepted by the S3 gateway (128 MiB).
pub const DEFAULT_MAX_OBJECT_BYTES: usize = 128 * 1024 * 1024;

/// Fixed UUIDv5 namespace for deterministically deriving per-bucket [`StorageOwner`] IDs when
/// no explicit default owner is configured.
const ROX_S3_BUCKET_NAMESPACE: Uuid = Uuid::from_bytes([
    0x72, 0x6f, 0x78, 0x2d, 0x64, 0x72, 0x69, 0x76, 0x65, 0x2d, 0x73, 0x33, 0x2d, 0x67, 0x77, 0x31,
]);

/// Fixed UUIDv5 namespace for deterministically deriving per-object logical UUIDs (`object_id`)
/// from `(bucket, key)` so `rox_drive_s3_pointers.object_id` (`UUID`) and
/// `storage_object_providers.object_id` (`TEXT`) share one stable identifier across overwrites.
const ROX_S3_OBJECT_NAMESPACE: Uuid = Uuid::from_bytes([
    0x72, 0x6f, 0x78, 0x2d, 0x64, 0x72, 0x69, 0x76, 0x65, 0x2d, 0x73, 0x33, 0x2d, 0x6f, 0x62, 0x6a,
]);

fn s3_object_id(bucket: &str, key: &str) -> Uuid {
    Uuid::new_v5(
        &ROX_S3_OBJECT_NAMESPACE,
        format!("s3://{bucket}/{key}").as_bytes(),
    )
}

/// Authentication configuration for the hardened S3-over-Google-Drive gateway.
///
/// Notice that `PUBLIC_READ_BUCKETS` does not exist and is forbidden: every S3 request must
/// authenticate with valid AWS SigV4 credentials.
#[derive(Clone)]
pub struct S3GatewayAuthConfig {
    /// AWS access key ID expected in SigV4 `Credential`.
    pub access_key_id: String,
    /// AWS secret access key used to verify SigV4 HMAC-SHA256 signatures (zeroized on drop).
    pub secret_access_key: Zeroizing<String>,
    /// Expected AWS SigV4 region (e.g. `"us-east-1"`).
    pub region: String,
    /// Expected AWS SigV4 service name (default `"s3"`).
    pub service: String,
    /// Maximum allowed clock skew in seconds for `X-Amz-Date`.
    pub max_clock_skew_secs: i64,
    /// Maximum allowed `X-Amz-Expires` value in seconds for presigned URLs.
    pub max_presign_expires_secs: i64,
    /// Optional admin bearer token accepted exclusively on `GET /_rox/capacity`.
    pub capacity_bearer_token: Option<Zeroizing<String>>,
}

impl std::fmt::Debug for S3GatewayAuthConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("S3GatewayAuthConfig")
            .field("access_key_id", &self.access_key_id)
            .field("secret_access_key", &"<redacted>")
            .field("region", &self.region)
            .field("service", &self.service)
            .field("max_clock_skew_secs", &self.max_clock_skew_secs)
            .field("max_presign_expires_secs", &self.max_presign_expires_secs)
            .field(
                "has_capacity_bearer_token",
                &self.capacity_bearer_token.is_some(),
            )
            .finish()
    }
}

impl S3GatewayAuthConfig {
    /// Constructs an authentication configuration with strict AWS SigV4 defaults.
    pub fn new(
        access_key_id: impl Into<String>,
        secret_access_key: impl Into<String>,
        region: impl Into<String>,
    ) -> Self {
        Self {
            access_key_id: access_key_id.into(),
            secret_access_key: Zeroizing::new(secret_access_key.into()),
            region: region.into(),
            service: "s3".to_owned(),
            max_clock_skew_secs: DEFAULT_MAX_CLOCK_SKEW_SECS,
            max_presign_expires_secs: DEFAULT_MAX_PRESIGN_EXPIRES_SECS,
            capacity_bearer_token: None,
        }
    }

    /// Configures an optional admin bearer token accepted on `GET /_rox/capacity`.
    pub fn with_capacity_bearer_token(mut self, token: impl Into<String>) -> Self {
        self.capacity_bearer_token = Some(Zeroizing::new(token.into()));
        self
    }
}

/// Top-level configuration for [`S3GatewayState`].
#[derive(Clone, Debug)]
pub struct S3GatewayConfig {
    /// AWS SigV4 and capacity endpoint authentication settings.
    pub auth: S3GatewayAuthConfig,
    /// Maximum upload size accepted by the Axum body extractor.
    pub max_object_bytes: usize,
    /// Optional fixed [`StorageOwner`] used for all buckets; when `None`, each bucket maps
    /// deterministically to an isolated [`StorageOwner::account`] UUIDv5.
    pub default_owner: Option<StorageOwner>,
    /// Optional allow-list of bucket names accepted by the gateway (`None` allows any valid bucket name).
    pub allowed_buckets: Option<Vec<String>>,
}

impl S3GatewayConfig {
    /// Builds a gateway config with safe defaults and the given authentication config.
    pub fn new(auth: S3GatewayAuthConfig) -> Self {
        Self {
            auth,
            max_object_bytes: DEFAULT_MAX_OBJECT_BYTES,
            default_owner: None,
            allowed_buckets: None,
        }
    }

    /// Pins all gateway objects to a specific [`StorageOwner`].
    pub fn with_default_owner(mut self, owner: StorageOwner) -> Self {
        self.default_owner = Some(owner);
        self
    }

    /// Restricts requests to an explicit list of allowed bucket names.
    pub fn with_allowed_buckets(mut self, buckets: Vec<String>) -> Self {
        self.allowed_buckets = Some(buckets);
        self
    }

    /// Resolves the [`StorageOwner`] responsible for `bucket`.
    pub fn owner_for_bucket(&self, bucket: &str) -> StorageOwner {
        self.default_owner.unwrap_or_else(|| {
            StorageOwner::account(Uuid::new_v5(&ROX_S3_BUCKET_NAMESPACE, bucket.as_bytes()))
        })
    }
}

/// Deterministic pointer binding an S3 `(bucket, key)` to an exact immutable Google Drive `fileId`
/// and its envelope-encryption / SHA-256 verification metadata.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct S3ObjectPointer {
    /// S3 bucket name.
    pub bucket: String,
    /// S3 object key (UTF-8, without leading `/`).
    pub key: String,
    /// Logical object ID stored in `storage_object_providers` and `rox_drive_s3_pointers`
    /// (deterministic UUIDv5 derived from `s3://{bucket}/{key}`).
    pub object_id: String,
    /// Unique immutable version ID (UUIDv7) for this active write.
    pub version_id: String,
    /// Exact Google Drive `fileId` holding the encrypted envelope blob.
    pub drive_file_id: String,
    /// Verified Google Drive parent folder ID under `Rox/<env>/(users|teams)/<uuid>`.
    pub parent_folder_id: String,
    /// Server-side owner KEK identifier (never stored on Drive).
    pub key_id: String,
    /// Owner bound to the encrypted Drive object.
    pub owner: StorageOwner,
    /// Logical MIME content type.
    pub content_type: String,
    /// Plaintext byte length.
    pub size_bytes: i64,
    /// Encrypted envelope byte length on Google Drive.
    pub ciphertext_size_bytes: i64,
    /// Lowercase hex SHA-256 of the plaintext object bytes.
    pub plaintext_sha256: String,
    /// Lowercase hex SHA-256 of the encrypted Drive envelope blob.
    pub ciphertext_sha256: String,
    /// Quoted S3 ETag string (e.g. `"<32-hex-chars>"`).
    pub etag: String,
    /// UTC timestamp when this pointer became active.
    pub last_modified: DateTime<Utc>,
}

impl S3ObjectPointer {
    /// Converts this pointer into the corresponding [`StorageObjectRecord`] for [`GoogleDriveAdapter`].
    pub fn to_storage_record(&self) -> StorageObjectRecord {
        StorageObjectRecord {
            object_id: self.object_id.clone(),
            version_id: self.version_id.clone(),
            provider: StorageProviderKind::GoogleDrive,
            external_file_id: Some(self.drive_file_id.clone()),
            parent_folder_id: Some(self.parent_folder_id.clone()),
            plaintext_sha256: self.plaintext_sha256.clone(),
            ciphertext_sha256: Some(self.ciphertext_sha256.clone()),
            key_id: Some(self.key_id.clone()),
            size_bytes: self.size_bytes,
            owner: self.owner,
            created_at: self.last_modified,
        }
    }
}

/// Deterministic active-pointer index backing S3 `PUT`, `HEAD`, `GET`, `DELETE`, and `ListObjectsV2`.
#[async_trait::async_trait]
pub trait S3PointerIndex: Send + Sync {
    /// Looks up the active pointer for `(bucket, key)`.
    async fn get(&self, bucket: &str, key: &str) -> Result<Option<S3ObjectPointer>, StorageError>;

    /// Atomically installs `pointer` as the active version for `(bucket, key)`, returning any
    /// superseded previous pointer so its old Drive `fileId` can be cleaned up.
    async fn put(&self, pointer: S3ObjectPointer) -> Result<Option<S3ObjectPointer>, StorageError>;

    /// Removes and returns the active pointer for `(bucket, key)`, if present.
    async fn delete(
        &self,
        bucket: &str,
        key: &str,
    ) -> Result<Option<S3ObjectPointer>, StorageError>;

    /// Lists all active pointers in `bucket` whose key starts with `prefix`, sorted lexicographically by key.
    async fn list_prefix(
        &self,
        bucket: &str,
        prefix: &str,
    ) -> Result<Vec<S3ObjectPointer>, StorageError>;
}

/// Deterministic in-memory [`S3PointerIndex`] backed by a sorted [`BTreeMap`].
#[derive(Debug, Default)]
pub struct InMemoryS3PointerIndex {
    entries: RwLock<BTreeMap<(String, String), S3ObjectPointer>>,
}

impl InMemoryS3PointerIndex {
    /// Creates an empty in-memory S3 pointer index.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the total number of active S3 object pointers across all buckets.
    pub fn len(&self) -> usize {
        self.entries
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .len()
    }

    /// Returns `true` when no pointers are currently stored.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[async_trait::async_trait]
impl S3PointerIndex for InMemoryS3PointerIndex {
    async fn get(&self, bucket: &str, key: &str) -> Result<Option<S3ObjectPointer>, StorageError> {
        let guard = self
            .entries
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        Ok(guard.get(&(bucket.to_owned(), key.to_owned())).cloned())
    }

    async fn put(&self, pointer: S3ObjectPointer) -> Result<Option<S3ObjectPointer>, StorageError> {
        let mut guard = self
            .entries
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        Ok(guard.insert((pointer.bucket.clone(), pointer.key.clone()), pointer))
    }

    async fn delete(
        &self,
        bucket: &str,
        key: &str,
    ) -> Result<Option<S3ObjectPointer>, StorageError> {
        let mut guard = self
            .entries
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        Ok(guard.remove(&(bucket.to_owned(), key.to_owned())))
    }

    async fn list_prefix(
        &self,
        bucket: &str,
        prefix: &str,
    ) -> Result<Vec<S3ObjectPointer>, StorageError> {
        let guard = self
            .entries
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let results = guard
            .iter()
            .filter(|((b, k), _)| b == bucket && k.starts_with(prefix))
            .map(|(_, ptr)| ptr.clone())
            .collect();
        Ok(results)
    }
}

/// PostgreSQL-backed [`S3PointerIndex`] persisting active `(bucket, object_key)` pointers in
/// `rox_drive_s3_pointers` and joining Drive handle/encryption metadata from
/// `storage_object_providers`.
#[derive(Clone, Debug)]
pub struct PgS3PointerIndex {
    pool: PgPool,
}

impl PgS3PointerIndex {
    /// Creates a PostgreSQL-backed S3 pointer index over `rox_drive_s3_pointers`.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait::async_trait]
impl S3PointerIndex for PgS3PointerIndex {
    #[expect(
        clippy::disallowed_methods,
        reason = "rox_drive_s3_pointers table is not yet in the offline .sqlx cache"
    )]
    async fn get(&self, bucket: &str, key: &str) -> Result<Option<S3ObjectPointer>, StorageError> {
        let row = sqlx::query(
            r#"
            SELECT p.bucket,
                   p.object_key,
                   p.object_id,
                   p.version_id,
                   p.owner_kind,
                   p.owner_id,
                   p.size_bytes,
                   p.content_type,
                   p.etag,
                   p.plaintext_sha256,
                   p.ciphertext_sha256,
                   p.updated_at,
                   r.external_file_id,
                   r.parent_folder_id,
                   r.key_id
            FROM rox_drive_s3_pointers p
            INNER JOIN storage_object_providers r
                ON r.object_id = p.object_id::text
               AND r.version_id = p.version_id::text
            WHERE p.bucket = $1 AND p.object_key = $2
            "#,
        )
        .bind(bucket)
        .bind(key)
        .fetch_optional(&self.pool)
        .await
        .map_err(|err| StorageError::Registry(err.to_string()))?;

        row.as_ref().map(decode_pg_pointer_row).transpose()
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "rox_drive_s3_pointers table is not yet in the offline .sqlx cache"
    )]
    async fn put(&self, pointer: S3ObjectPointer) -> Result<Option<S3ObjectPointer>, StorageError> {
        let object_uuid = Uuid::parse_str(&pointer.object_id).map_err(|err| {
            StorageError::Registry(format!(
                "invalid S3 pointer object_id UUID `{}`: {err}",
                pointer.object_id
            ))
        })?;
        let version_uuid = Uuid::parse_str(&pointer.version_id).map_err(|err| {
            StorageError::Registry(format!(
                "invalid S3 pointer version_id UUID `{}`: {err}",
                pointer.version_id
            ))
        })?;

        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|err| StorageError::Registry(err.to_string()))?;

        loop {
            let existing_row = sqlx::query(
                r#"
                SELECT p.bucket,
                       p.object_key,
                       p.object_id,
                       p.version_id,
                       p.owner_kind,
                       p.owner_id,
                       p.size_bytes,
                       p.content_type,
                       p.etag,
                       p.plaintext_sha256,
                       p.ciphertext_sha256,
                       p.updated_at,
                       r.external_file_id,
                       r.parent_folder_id,
                       r.key_id
                FROM rox_drive_s3_pointers p
                LEFT JOIN storage_object_providers r
                    ON r.object_id = p.object_id::text
                   AND r.version_id = p.version_id::text
                WHERE p.bucket = $1 AND p.object_key = $2
                FOR UPDATE OF p
                "#,
            )
            .bind(&pointer.bucket)
            .bind(&pointer.key)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|err| StorageError::Registry(err.to_string()))?;

            if let Some(prev_row) = existing_row {
                let previous = decode_pg_optional_pointer_row(&prev_row)?;
                sqlx::query(
                    r#"
                    UPDATE rox_drive_s3_pointers
                    SET object_id = $3,
                        version_id = $4,
                        owner_kind = $5,
                        owner_id = $6,
                        size_bytes = $7,
                        content_type = $8,
                        etag = $9,
                        plaintext_sha256 = $10,
                        ciphertext_sha256 = $11,
                        updated_at = $12
                    WHERE bucket = $1 AND object_key = $2
                    "#,
                )
                .bind(&pointer.bucket)
                .bind(&pointer.key)
                .bind(object_uuid)
                .bind(version_uuid)
                .bind(pointer.owner.kind.as_str())
                .bind(pointer.owner.id)
                .bind(pointer.size_bytes)
                .bind(&pointer.content_type)
                .bind(&pointer.etag)
                .bind(&pointer.plaintext_sha256)
                .bind(&pointer.ciphertext_sha256)
                .bind(pointer.last_modified)
                .execute(&mut *tx)
                .await
                .map_err(|err| StorageError::Registry(err.to_string()))?;

                tx.commit()
                    .await
                    .map_err(|err| StorageError::Registry(err.to_string()))?;
                return Ok(previous);
            }

            let inserted = sqlx::query(
                r#"
                INSERT INTO rox_drive_s3_pointers (
                    bucket,
                    object_key,
                    object_id,
                    version_id,
                    owner_kind,
                    owner_id,
                    size_bytes,
                    content_type,
                    etag,
                    plaintext_sha256,
                    ciphertext_sha256,
                    updated_at
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
                ON CONFLICT (bucket, object_key) DO NOTHING
                "#,
            )
            .bind(&pointer.bucket)
            .bind(&pointer.key)
            .bind(object_uuid)
            .bind(version_uuid)
            .bind(pointer.owner.kind.as_str())
            .bind(pointer.owner.id)
            .bind(pointer.size_bytes)
            .bind(&pointer.content_type)
            .bind(&pointer.etag)
            .bind(&pointer.plaintext_sha256)
            .bind(&pointer.ciphertext_sha256)
            .bind(pointer.last_modified)
            .execute(&mut *tx)
            .await
            .map_err(|err| StorageError::Registry(err.to_string()))?;

            if inserted.rows_affected() == 1 {
                tx.commit()
                    .await
                    .map_err(|err| StorageError::Registry(err.to_string()))?;
                return Ok(None);
            }
        }
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "rox_drive_s3_pointers table is not yet in the offline .sqlx cache"
    )]
    async fn delete(
        &self,
        bucket: &str,
        key: &str,
    ) -> Result<Option<S3ObjectPointer>, StorageError> {
        let row = sqlx::query(
            r#"
            WITH deleted AS (
                DELETE FROM rox_drive_s3_pointers
                WHERE bucket = $1 AND object_key = $2
                RETURNING bucket,
                          object_key,
                          object_id,
                          version_id,
                          owner_kind,
                          owner_id,
                          size_bytes,
                          content_type,
                          etag,
                          plaintext_sha256,
                          ciphertext_sha256,
                          updated_at
            )
            SELECT d.bucket,
                   d.object_key,
                   d.object_id,
                   d.version_id,
                   d.owner_kind,
                   d.owner_id,
                   d.size_bytes,
                   d.content_type,
                   d.etag,
                   d.plaintext_sha256,
                   d.ciphertext_sha256,
                   d.updated_at,
                   r.external_file_id,
                   r.parent_folder_id,
                   r.key_id
            FROM deleted d
            LEFT JOIN storage_object_providers r
                ON r.object_id = d.object_id::text
               AND r.version_id = d.version_id::text
            "#,
        )
        .bind(bucket)
        .bind(key)
        .fetch_optional(&self.pool)
        .await
        .map_err(|err| StorageError::Registry(err.to_string()))?;

        match row {
            Some(ref r) => decode_pg_optional_pointer_row(r),
            None => Ok(None),
        }
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "rox_drive_s3_pointers table is not yet in the offline .sqlx cache"
    )]
    async fn list_prefix(
        &self,
        bucket: &str,
        prefix: &str,
    ) -> Result<Vec<S3ObjectPointer>, StorageError> {
        let rows = sqlx::query(
            r#"
            SELECT p.bucket,
                   p.object_key,
                   p.object_id,
                   p.version_id,
                   p.owner_kind,
                   p.owner_id,
                   p.size_bytes,
                   p.content_type,
                   p.etag,
                   p.plaintext_sha256,
                   p.ciphertext_sha256,
                   p.updated_at,
                   r.external_file_id,
                   r.parent_folder_id,
                   r.key_id
            FROM rox_drive_s3_pointers p
            INNER JOIN storage_object_providers r
                ON r.object_id = p.object_id::text
               AND r.version_id = p.version_id::text
            WHERE p.bucket = $1
              AND starts_with(p.object_key, $2)
            ORDER BY p.object_key COLLATE "C" ASC
            "#,
        )
        .bind(bucket)
        .bind(prefix)
        .fetch_all(&self.pool)
        .await
        .map_err(|err| StorageError::Registry(err.to_string()))?;

        rows.iter().map(decode_pg_pointer_row).collect()
    }
}

fn decode_pg_pointer_row(row: &sqlx::postgres::PgRow) -> Result<S3ObjectPointer, StorageError> {
    decode_pg_optional_pointer_row(row)?.ok_or_else(|| {
        StorageError::Registry(
            "rox_drive_s3_pointers row is missing Drive metadata in storage_object_providers"
                .to_owned(),
        )
    })
}

fn decode_pg_optional_pointer_row(
    row: &sqlx::postgres::PgRow,
) -> Result<Option<S3ObjectPointer>, StorageError> {
    let external_file_id: Option<String> = row
        .try_get("external_file_id")
        .map_err(|err| StorageError::Registry(err.to_string()))?;
    let parent_folder_id: Option<String> = row
        .try_get("parent_folder_id")
        .map_err(|err| StorageError::Registry(err.to_string()))?;
    let key_id: Option<String> = row
        .try_get("key_id")
        .map_err(|err| StorageError::Registry(err.to_string()))?;

    let (Some(drive_file_id), Some(parent_folder_id), Some(key_id)) =
        (external_file_id, parent_folder_id, key_id)
    else {
        return Ok(None);
    };

    let owner_kind_str: String = row
        .try_get("owner_kind")
        .map_err(|err| StorageError::Registry(err.to_string()))?;
    let owner_kind = StorageOwnerKind::parse(&owner_kind_str).ok_or_else(|| {
        StorageError::Registry(format!("unknown storage owner_kind `{owner_kind_str}`"))
    })?;
    let owner_id: Uuid = row
        .try_get("owner_id")
        .map_err(|err| StorageError::Registry(err.to_string()))?;
    let object_id: Uuid = row
        .try_get("object_id")
        .map_err(|err| StorageError::Registry(err.to_string()))?;
    let version_id: Uuid = row
        .try_get("version_id")
        .map_err(|err| StorageError::Registry(err.to_string()))?;
    let size_bytes: i64 = row
        .try_get("size_bytes")
        .map_err(|err| StorageError::Registry(err.to_string()))?;

    Ok(Some(S3ObjectPointer {
        bucket: row
            .try_get("bucket")
            .map_err(|err| StorageError::Registry(err.to_string()))?,
        key: row
            .try_get("object_key")
            .map_err(|err| StorageError::Registry(err.to_string()))?,
        object_id: object_id.to_string(),
        version_id: version_id.to_string(),
        drive_file_id,
        parent_folder_id,
        key_id,
        owner: StorageOwner {
            kind: owner_kind,
            id: owner_id,
        },
        content_type: row
            .try_get("content_type")
            .map_err(|err| StorageError::Registry(err.to_string()))?,
        size_bytes,
        ciphertext_size_bytes: size_bytes.saturating_add(ENVELOPE_OVERHEAD_BYTES as i64),
        plaintext_sha256: row
            .try_get("plaintext_sha256")
            .map_err(|err| StorageError::Registry(err.to_string()))?,
        ciphertext_sha256: row
            .try_get("ciphertext_sha256")
            .map_err(|err| StorageError::Registry(err.to_string()))?,
        etag: row
            .try_get("etag")
            .map_err(|err| StorageError::Registry(err.to_string()))?,
        last_modified: row
            .try_get("updated_at")
            .map_err(|err| StorageError::Registry(err.to_string()))?,
    }))
}

/// JSON payload returned by `GET /healthz`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GatewayHealthResponse {
    /// Health status string (`"ok"`).
    pub status: String,
    /// Gateway provider identifier (`"rox-drive-s3-gateway"`).
    pub provider: String,
}

/// JSON payload returned by `GET /_rox/capacity` describing live physical Google Drive quota.
///
/// Owner email is intentionally omitted to avoid exposing PII.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DriveCapacityReport {
    /// Total Drive quota limit in bytes (`None` if unlimited).
    pub total_bytes: Option<i64>,
    /// Total occupied bytes across Drive, Trash, and linked Google services.
    pub used_bytes: i64,
    /// Remaining free bytes (`total_bytes - used_bytes`, clamped at 0), when limit is finite.
    pub free_bytes: Option<i64>,
    /// Bytes occupied by live Google Drive files.
    pub drive_usage_bytes: i64,
    /// Bytes occupied by files currently sitting in Google Drive Trash.
    pub trash_bytes: i64,
    /// Pinned Google Drive `about.user.permissionId` verified against `ROX_DRIVE_EXPECTED_OWNER`.
    pub verified_owner_permission_id: String,
    /// Always `true` on `200 OK` responses after `about.get` owner verification succeeds.
    pub storage_capacity_verified: bool,
}

/// Shared runtime state for the Axum S3-over-Google-Drive gateway router.
pub struct S3GatewayState {
    /// Hardened server-side Google Drive adapter (owner check, envelope AES-256-GCM, resumable upload).
    pub drive: Arc<GoogleDriveAdapter>,
    /// Object registry persisting `storage_object_providers` and `physical_pool_state`.
    pub registry: Arc<dyn StorageObjectRegistry>,
    /// Deterministic `(bucket, key) -> fileId` active pointer index.
    pub pointers: Arc<dyn S3PointerIndex>,
    /// Gateway authentication, owner mapping, and size-limit configuration.
    pub config: S3GatewayConfig,
    clock: Arc<dyn Fn() -> DateTime<Utc> + Send + Sync>,
}

impl std::fmt::Debug for S3GatewayState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("S3GatewayState")
            .field("drive", &self.drive)
            .field("config", &self.config)
            .finish_non_exhaustive()
    }
}

impl S3GatewayState {
    /// Builds a gateway state using wall-clock UTC time (`Utc::now`).
    pub fn new(
        drive: Arc<GoogleDriveAdapter>,
        registry: Arc<dyn StorageObjectRegistry>,
        pointers: Arc<dyn S3PointerIndex>,
        config: S3GatewayConfig,
    ) -> Self {
        Self {
            drive,
            registry,
            pointers,
            config,
            clock: Arc::new(Utc::now),
        }
    }

    /// Replaces the wall-clock provider (useful for deterministic expiration tests without sleeps).
    pub fn with_clock<F>(mut self, clock: F) -> Self
    where
        F: Fn() -> DateTime<Utc> + Send + Sync + 'static,
    {
        self.clock = Arc::new(clock);
        self
    }

    /// Returns the current UTC timestamp according to this gateway's clock.
    pub fn now(&self) -> DateTime<Utc> {
        (self.clock)()
    }
}

/// Constructs the Axum [`Router`] exposing the hardened S3-compatible gateway over Google Drive,
/// plus `/_rox/capacity` and `/healthz`.
pub fn s3_gateway_router(state: Arc<S3GatewayState>) -> Router {
    let max_body = state.config.max_object_bytes;
    Router::new()
        .route("/healthz", get(handle_healthz))
        .route("/_rox/capacity", get(handle_capacity))
        .route("/{bucket}", get(handle_list_objects))
        .route("/{bucket}/", get(handle_list_objects))
        .route(
            "/{bucket}/{*key}",
            put(handle_put_object)
                .get(handle_get_object)
                .head(handle_head_object)
                .delete(handle_delete_object),
        )
        .layer(DefaultBodyLimit::max(max_body))
        .with_state(state)
}

#[derive(Debug)]
struct S3XmlError {
    status: StatusCode,
    code: &'static str,
    message: String,
    resource: String,
    extra_headers: Vec<(HeaderName, HeaderValue)>,
}

impl S3XmlError {
    fn new(
        status: StatusCode,
        code: &'static str,
        message: impl Into<String>,
        resource: impl Into<String>,
    ) -> Self {
        Self {
            status,
            code,
            message: message.into(),
            resource: resource.into(),
            extra_headers: Vec::new(),
        }
    }

    fn with_header(mut self, name: HeaderName, value: HeaderValue) -> Self {
        self.extra_headers.push((name, value));
        self
    }

    fn from_storage_error(err: StorageError, resource: &str) -> Self {
        match err {
            StorageError::OwnerMismatch { .. } => Self::new(
                StatusCode::FORBIDDEN,
                "AccessDenied",
                "google drive owner verification failed",
                resource,
            ),
            StorageError::Forbidden { .. } | StorageError::PathEscapeForbidden { .. } => Self::new(
                StatusCode::FORBIDDEN,
                "AccessDenied",
                "storage access forbidden",
                resource,
            ),
            StorageError::NotFound { .. } | StorageError::Trashed { .. } => Self::new(
                StatusCode::NOT_FOUND,
                "NoSuchKey",
                "The specified key does not exist.",
                resource,
            ),
            StorageError::Drive(ref drive_err) => match drive_err.kind {
                DriveErrorKind::NotFound => Self::new(
                    StatusCode::NOT_FOUND,
                    "NoSuchKey",
                    "The specified key does not exist.",
                    resource,
                ),
                DriveErrorKind::AuthRevoked | DriveErrorKind::PermissionDenied => Self::new(
                    StatusCode::FORBIDDEN,
                    "AccessDenied",
                    "upstream storage authorization failed",
                    resource,
                ),
                DriveErrorKind::QuotaExceeded => Self::new(
                    StatusCode::INSUFFICIENT_STORAGE,
                    "QuotaExceeded",
                    "upstream drive storage quota exceeded",
                    resource,
                ),
                DriveErrorKind::RateLimited { .. } => Self::new(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "SlowDown",
                    "upstream storage rate limited",
                    resource,
                ),
                _ => Self::new(
                    StatusCode::BAD_GATEWAY,
                    "InternalError",
                    "upstream storage error",
                    resource,
                ),
            },
            StorageError::IntegrityMismatch { .. } | StorageError::Crypto(_) => Self::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "InternalError",
                "object integrity verification failed",
                resource,
            ),
            StorageError::InvalidRange { .. } => Self::new(
                StatusCode::RANGE_NOT_SATISFIABLE,
                "InvalidRange",
                "The requested range is not satisfiable.",
                resource,
            ),
            _ => Self::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "InternalError",
                "internal storage gateway error",
                resource,
            ),
        }
    }
}

impl IntoResponse for S3XmlError {
    fn into_response(self) -> Response {
        let request_id = Uuid::now_v7();
        let body = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
            <Error>\
            <Code>{}</Code>\
            <Message>{}</Message>\
            <Resource>{}</Resource>\
            <RequestId>{}</RequestId>\
            </Error>",
            xml_escape(self.code),
            xml_escape(&self.message),
            xml_escape(&self.resource),
            request_id,
        );
        let mut resp = (self.status, body).into_response();
        resp.headers_mut().insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/xml"),
        );
        for (k, v) in self.extra_headers {
            resp.headers_mut().insert(k, v);
        }
        resp
    }
}

async fn handle_healthz() -> impl IntoResponse {
    (
        StatusCode::OK,
        axum::Json(GatewayHealthResponse {
            status: "ok".to_owned(),
            provider: "rox-drive-s3-gateway".to_owned(),
        }),
    )
}

async fn handle_capacity(State(state): State<Arc<S3GatewayState>>, req: Request) -> Response {
    let authed_via_bearer = is_valid_capacity_bearer(req.headers(), &state.config.auth);
    if !authed_via_bearer {
        let sigv4 = verify_sigv4_request(
            req.method(),
            req.uri(),
            req.headers(),
            &state.config.auth,
            state.now(),
        );
        if let Err(err) = sigv4 {
            return err.into_response();
        }
    }

    match state.drive.verify_owner_and_about().await {
        Ok((about, _pool)) => {
            let total_bytes = about.storage_quota.limit;
            let used_bytes = about.storage_quota.usage.unwrap_or(0);
            let drive_usage_bytes = about.storage_quota.usage_in_drive.unwrap_or(0);
            let trash_bytes = about.storage_quota.usage_in_drive_trash.unwrap_or(0);
            let free_bytes = total_bytes.map(|limit| limit.saturating_sub(used_bytes).max(0));

            let report = DriveCapacityReport {
                total_bytes,
                used_bytes,
                free_bytes,
                drive_usage_bytes,
                trash_bytes,
                verified_owner_permission_id: about.user.permission_id,
                storage_capacity_verified: true,
            };
            (StatusCode::OK, axum::Json(report)).into_response()
        }
        Err(StorageError::OwnerMismatch { .. }) => (
            StatusCode::FORBIDDEN,
            axum::Json(serde_json::json!({
                "error": "owner_mismatch",
                "message": "google drive owner verification failed",
                "storage_capacity_verified": false,
            })),
        )
            .into_response(),
        Err(_) => (
            StatusCode::BAD_GATEWAY,
            axum::Json(serde_json::json!({
                "error": "drive_capacity_unavailable",
                "message": "unable to query verified google drive storage quota",
                "storage_capacity_verified": false,
            })),
        )
            .into_response(),
    }
}

async fn handle_list_objects(
    State(state): State<Arc<S3GatewayState>>,
    Path(bucket): Path<String>,
    req: Request,
) -> Result<Response, S3XmlError> {
    let resource = req.uri().path().to_owned();
    verify_sigv4_request(
        req.method(),
        req.uri(),
        req.headers(),
        &state.config.auth,
        state.now(),
    )?;
    validate_bucket(&bucket, &state.config, &resource)?;

    let params = parse_query_map(req.uri().query());
    let prefix = params.get("prefix").map(String::as_str).unwrap_or("");
    let delimiter = params
        .get("delimiter")
        .map(String::as_str)
        .filter(|d| !d.is_empty());
    let start_after = params
        .get("continuation-token")
        .or_else(|| params.get("start-after"))
        .map(String::as_str)
        .filter(|s| !s.is_empty());
    let max_keys: usize = params
        .get("max-keys")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(1000)
        .clamp(1, 1000);

    let all_matching = state
        .pointers
        .list_prefix(&bucket, prefix)
        .await
        .map_err(|err| S3XmlError::from_storage_error(err, &resource))?;

    let mut contents: Vec<S3ObjectPointer> = Vec::new();
    let mut common_prefixes: BTreeSet<String> = BTreeSet::new();
    let mut is_truncated = false;
    let mut next_continuation_token: Option<String> = None;

    for ptr in all_matching {
        if let Some(after) = start_after
            && ptr.key.as_str() <= after
        {
            continue;
        }

        if let Some(delim) = delimiter {
            let suffix = &ptr.key[prefix.len()..];
            if let Some(idx) = suffix.find(delim) {
                let cp = format!("{}{}", prefix, &suffix[..idx + delim.len()]);
                if !common_prefixes.contains(&cp) {
                    if contents.len() + common_prefixes.len() >= max_keys {
                        is_truncated = true;
                        next_continuation_token = Some(ptr.key.clone());
                        break;
                    }
                    common_prefixes.insert(cp);
                }
                continue;
            }
        }

        if contents.len() + common_prefixes.len() >= max_keys {
            is_truncated = true;
            next_continuation_token = contents.last().map(|p| p.key.clone());
            break;
        }
        contents.push(ptr);
    }

    let key_count = contents.len() + common_prefixes.len();
    let mut xml = String::with_capacity(512 + contents.len() * 200);
    xml.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>");
    xml.push_str("<ListBucketResult xmlns=\"http://s3.amazonaws.com/doc/2006-03-01/\">");
    xml.push_str(&format!("<Name>{}</Name>", xml_escape(&bucket)));
    xml.push_str(&format!("<Prefix>{}</Prefix>", xml_escape(prefix)));
    if let Some(delim) = delimiter {
        xml.push_str(&format!("<Delimiter>{}</Delimiter>", xml_escape(delim)));
    }
    xml.push_str(&format!("<KeyCount>{key_count}</KeyCount>"));
    xml.push_str(&format!("<MaxKeys>{max_keys}</MaxKeys>"));
    xml.push_str(&format!("<IsTruncated>{is_truncated}</IsTruncated>"));
    if let Some(token) = next_continuation_token {
        xml.push_str(&format!(
            "<NextContinuationToken>{}</NextContinuationToken>",
            xml_escape(&token)
        ));
    }

    for item in &contents {
        xml.push_str("<Contents>");
        xml.push_str(&format!("<Key>{}</Key>", xml_escape(&item.key)));
        xml.push_str(&format!(
            "<LastModified>{}</LastModified>",
            item.last_modified.format("%Y-%m-%dT%H:%M:%S%.3fZ")
        ));
        xml.push_str(&format!("<ETag>{}</ETag>", xml_escape(&item.etag)));
        xml.push_str(&format!("<Size>{}</Size>", item.size_bytes));
        xml.push_str("<StorageClass>STANDARD</StorageClass>");
        xml.push_str("</Contents>");
    }

    for cp in &common_prefixes {
        xml.push_str("<CommonPrefixes>");
        xml.push_str(&format!("<Prefix>{}</Prefix>", xml_escape(cp)));
        xml.push_str("</CommonPrefixes>");
    }

    xml.push_str("</ListBucketResult>");

    let mut resp = (StatusCode::OK, xml).into_response();
    resp.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/xml"),
    );
    Ok(resp)
}

async fn handle_put_object(
    State(state): State<Arc<S3GatewayState>>,
    Path((bucket, key)): Path<(String, String)>,
    req: Request,
) -> Result<Response, S3XmlError> {
    let resource = req.uri().path().to_owned();
    let uri = req.uri().clone();
    let method = req.method().clone();
    let headers = req.headers().clone();

    verify_sigv4_request(&method, &uri, &headers, &state.config.auth, state.now())?;
    validate_bucket(&bucket, &state.config, &resource)?;
    let key = normalize_object_key(&key, &resource)?;

    let body_bytes: Bytes = axum::body::to_bytes(req.into_body(), state.config.max_object_bytes)
        .await
        .map_err(|_| {
            S3XmlError::new(
                StatusCode::PAYLOAD_TOO_LARGE,
                "EntityTooLarge",
                "Your proposed upload exceeds the maximum allowed object size.",
                &resource,
            )
        })?;

    verify_put_payload_integrity(&headers, uri.query(), &body_bytes, &resource)?;

    let content_type = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("application/octet-stream")
        .to_owned();

    let owner = state.config.owner_for_bucket(&bucket);
    let upload_id = Uuid::now_v7();
    let operation_id = Uuid::now_v7();
    let version_id = Uuid::now_v7().to_string();
    let object_id = s3_object_id(&bucket, &key).to_string();
    let staging_key = format!("_rox_s3_gateway/{upload_id}");

    let receipt = state
        .drive
        .upload_encrypted_object(
            owner,
            upload_id,
            operation_id,
            &object_id,
            &version_id,
            &content_type,
            &staging_key,
            &body_bytes,
        )
        .await
        .map_err(|err| S3XmlError::from_storage_error(err, &resource))?;

    let drive_file_id = receipt.record.external_file_id.clone().ok_or_else(|| {
        S3XmlError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "InternalError",
            "drive upload succeeded without returning fileId",
            &resource,
        )
    })?;
    let parent_folder_id = receipt.record.parent_folder_id.clone().ok_or_else(|| {
        S3XmlError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "InternalError",
            "drive upload succeeded without parent_folder_id",
            &resource,
        )
    })?;
    let key_id = receipt.record.key_id.clone().ok_or_else(|| {
        S3XmlError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "InternalError",
            "drive upload succeeded without key_id",
            &resource,
        )
    })?;
    let ciphertext_sha256 = receipt.record.ciphertext_sha256.clone().ok_or_else(|| {
        S3XmlError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "InternalError",
            "drive upload succeeded without ciphertext_sha256",
            &resource,
        )
    })?;

    if let Err(err) = state.registry.upsert(&receipt.record).await {
        let _ = state.drive.delete_permanently(owner, &receipt.record).await;
        return Err(S3XmlError::from_storage_error(err, &resource));
    }

    let plaintext_sha256 = receipt.record.plaintext_sha256.clone();
    let etag = format!("\"{}\"", &plaintext_sha256[..32]);
    let checksum_b64 = sha256_base64(&body_bytes);

    let pointer = S3ObjectPointer {
        bucket: bucket.clone(),
        key: key.clone(),
        object_id,
        version_id: version_id.clone(),
        drive_file_id: drive_file_id.clone(),
        parent_folder_id,
        key_id,
        owner,
        content_type,
        size_bytes: receipt.record.size_bytes,
        ciphertext_size_bytes: receipt.record.ciphertext_size_bytes(),
        plaintext_sha256,
        ciphertext_sha256,
        etag: etag.clone(),
        last_modified: state.now(),
    };

    let previous = match state.pointers.put(pointer).await {
        Ok(prev) => prev,
        Err(err) => {
            let _ = state.drive.delete_permanently(owner, &receipt.record).await;
            let _ = state
                .registry
                .delete(&receipt.record.object_id, &receipt.record.version_id)
                .await;
            return Err(S3XmlError::from_storage_error(err, &resource));
        }
    };

    // Clean up any superseded version on Drive so overwrites never leak physical quota.
    if let Some(prev) = previous
        && (prev.object_id != receipt.record.object_id
            || prev.version_id != receipt.record.version_id)
    {
        let prev_record = prev.to_storage_record();
        let _ = state
            .drive
            .delete_permanently(prev.owner, &prev_record)
            .await;
        let _ = state
            .registry
            .delete(&prev.object_id, &prev.version_id)
            .await;
    }

    let mut resp = StatusCode::OK.into_response();
    if let Ok(v) = HeaderValue::from_str(&etag) {
        resp.headers_mut().insert(header::ETAG, v);
    }
    if let Ok(v) = HeaderValue::from_str(&checksum_b64) {
        resp.headers_mut()
            .insert(HeaderName::from_static("x-amz-checksum-sha256"), v);
    }
    if let Ok(v) = HeaderValue::from_str(&drive_file_id) {
        resp.headers_mut()
            .insert(HeaderName::from_static("x-rox-drive-file-id"), v);
    }
    if let Ok(v) = HeaderValue::from_str(&version_id) {
        resp.headers_mut()
            .insert(HeaderName::from_static("x-rox-version-id"), v);
    }
    Ok(resp)
}

async fn handle_head_object(
    State(state): State<Arc<S3GatewayState>>,
    Path((bucket, key)): Path<(String, String)>,
    req: Request,
) -> Result<Response, S3XmlError> {
    let resource = req.uri().path().to_owned();
    verify_sigv4_request(
        req.method(),
        req.uri(),
        req.headers(),
        &state.config.auth,
        state.now(),
    )?;
    validate_bucket(&bucket, &state.config, &resource)?;
    let key = normalize_object_key(&key, &resource)?;

    let pointer = state
        .pointers
        .get(&bucket, &key)
        .await
        .map_err(|err| S3XmlError::from_storage_error(err, &resource))?
        .ok_or_else(|| {
            S3XmlError::new(
                StatusCode::NOT_FOUND,
                "NoSuchKey",
                "The specified key does not exist.",
                &resource,
            )
        })?;

    let record = pointer.to_storage_record();
    let meta = state
        .drive
        .head_record(pointer.owner, &record)
        .await
        .map_err(|err| S3XmlError::from_storage_error(err, &resource))?;
    if meta.trashed {
        return Err(S3XmlError::new(
            StatusCode::NOT_FOUND,
            "NoSuchKey",
            "The specified key does not exist.",
            &resource,
        ));
    }

    let mut resp = StatusCode::OK.into_response();
    attach_object_headers(resp.headers_mut(), &pointer, pointer.size_bytes as usize);
    Ok(resp)
}

async fn handle_get_object(
    State(state): State<Arc<S3GatewayState>>,
    Path((bucket, key)): Path<(String, String)>,
    req: Request,
) -> Result<Response, S3XmlError> {
    let resource = req.uri().path().to_owned();
    verify_sigv4_request(
        req.method(),
        req.uri(),
        req.headers(),
        &state.config.auth,
        state.now(),
    )?;
    validate_bucket(&bucket, &state.config, &resource)?;
    let key = normalize_object_key(&key, &resource)?;

    let pointer = state
        .pointers
        .get(&bucket, &key)
        .await
        .map_err(|err| S3XmlError::from_storage_error(err, &resource))?
        .ok_or_else(|| {
            S3XmlError::new(
                StatusCode::NOT_FOUND,
                "NoSuchKey",
                "The specified key does not exist.",
                &resource,
            )
        })?;

    let record = pointer.to_storage_record();
    let (plaintext, _) = state
        .drive
        .download_and_decrypt(pointer.owner, &record, false)
        .await
        .map_err(|err| S3XmlError::from_storage_error(err, &resource))?;

    if let Some(range_raw) = req
        .headers()
        .get(header::RANGE)
        .and_then(|v| v.to_str().ok())
    {
        let total_len = plaintext.len();
        let (start, end_inclusive) =
            parse_http_byte_range(range_raw, total_len).ok_or_else(|| {
                let mut err = S3XmlError::new(
                    StatusCode::RANGE_NOT_SATISFIABLE,
                    "InvalidRange",
                    "The requested range is not satisfiable.",
                    &resource,
                );
                if let Ok(cr) = HeaderValue::from_str(&format!("bytes */{total_len}")) {
                    err = err.with_header(header::CONTENT_RANGE, cr);
                }
                err
            })?;

        let slice = plaintext[start..=end_inclusive].to_vec();
        let slice_len = slice.len();
        let mut resp = (StatusCode::PARTIAL_CONTENT, slice).into_response();
        attach_object_headers(resp.headers_mut(), &pointer, slice_len);
        if let Ok(cr) = HeaderValue::from_str(&format!("bytes {start}-{end_inclusive}/{total_len}"))
        {
            resp.headers_mut().insert(header::CONTENT_RANGE, cr);
        }
        return Ok(resp);
    }

    let len = plaintext.len();
    let mut resp = (StatusCode::OK, plaintext).into_response();
    attach_object_headers(resp.headers_mut(), &pointer, len);
    Ok(resp)
}

async fn handle_delete_object(
    State(state): State<Arc<S3GatewayState>>,
    Path((bucket, key)): Path<(String, String)>,
    req: Request,
) -> Result<Response, S3XmlError> {
    let resource = req.uri().path().to_owned();
    verify_sigv4_request(
        req.method(),
        req.uri(),
        req.headers(),
        &state.config.auth,
        state.now(),
    )?;
    validate_bucket(&bucket, &state.config, &resource)?;
    let key = normalize_object_key(&key, &resource)?;

    if let Some(pointer) = state
        .pointers
        .delete(&bucket, &key)
        .await
        .map_err(|err| S3XmlError::from_storage_error(err, &resource))?
    {
        let record = pointer.to_storage_record();
        match state.drive.delete_permanently(pointer.owner, &record).await {
            Ok(()) => {}
            Err(StorageError::Drive(err)) if err.kind == DriveErrorKind::NotFound => {}
            Err(err) => return Err(S3XmlError::from_storage_error(err, &resource)),
        }
        let _ = state
            .registry
            .delete(&pointer.object_id, &pointer.version_id)
            .await;
    }

    Ok(StatusCode::NO_CONTENT.into_response())
}

fn attach_object_headers(
    headers: &mut HeaderMap,
    pointer: &S3ObjectPointer,
    content_length: usize,
) {
    if let Ok(v) = HeaderValue::from_str(&content_length.to_string()) {
        headers.insert(header::CONTENT_LENGTH, v);
    }
    if let Ok(v) = HeaderValue::from_str(&pointer.etag) {
        headers.insert(header::ETAG, v);
    }
    if let Ok(v) = HeaderValue::from_str(&pointer.content_type) {
        headers.insert(header::CONTENT_TYPE, v);
    }
    headers.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    if let Ok(v) = HeaderValue::from_str(
        &pointer
            .last_modified
            .format("%a, %d %b %Y %H:%M:%S GMT")
            .to_string(),
    ) {
        headers.insert(header::LAST_MODIFIED, v);
    }
    if let Ok(raw) = hex::decode(&pointer.plaintext_sha256) {
        let b64 = base64::engine::general_purpose::STANDARD.encode(raw);
        if let Ok(v) = HeaderValue::from_str(&b64) {
            headers.insert(HeaderName::from_static("x-amz-checksum-sha256"), v);
        }
    }
}

fn validate_bucket(
    bucket: &str,
    config: &S3GatewayConfig,
    resource: &str,
) -> Result<(), S3XmlError> {
    if bucket.is_empty()
        || bucket.len() > 63
        || bucket.contains("..")
        || bucket.contains('/')
        || bucket.contains('\\')
        || !bucket
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    {
        return Err(S3XmlError::new(
            StatusCode::BAD_REQUEST,
            "InvalidBucketName",
            "The specified bucket is not valid.",
            resource,
        ));
    }
    if let Some(allowed) = &config.allowed_buckets
        && !allowed.iter().any(|b| b == bucket)
    {
        return Err(S3XmlError::new(
            StatusCode::NOT_FOUND,
            "NoSuchBucket",
            "The specified bucket does not exist.",
            resource,
        ));
    }
    Ok(())
}

fn normalize_object_key(raw_key: &str, resource: &str) -> Result<String, S3XmlError> {
    let trimmed = raw_key.strip_prefix('/').unwrap_or(raw_key);
    if trimmed.is_empty() || trimmed.split('/').any(|seg| seg == "..") {
        return Err(S3XmlError::new(
            StatusCode::BAD_REQUEST,
            "InvalidArgument",
            "Invalid object key.",
            resource,
        ));
    }
    Ok(trimmed.to_owned())
}

fn is_valid_capacity_bearer(headers: &HeaderMap, auth: &S3GatewayAuthConfig) -> bool {
    let Some(expected) = auth.capacity_bearer_token.as_ref() else {
        return false;
    };
    if expected.is_empty() {
        return false;
    }
    let Some(raw) = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
    else {
        return false;
    };
    let Some(token) = raw.strip_prefix("Bearer ") else {
        return false;
    };
    constant_time_eq(token.trim().as_bytes(), expected.as_bytes())
}

fn verify_put_payload_integrity(
    headers: &HeaderMap,
    query: Option<&str>,
    body: &[u8],
    resource: &str,
) -> Result<(), S3XmlError> {
    let actual_hex = sha256_hex(body);
    let actual_b64 = sha256_base64(body);

    if let Some(hdr_val) = headers.get("x-amz-checksum-sha256") {
        let declared = hdr_val.to_str().map(str::trim).unwrap_or("");
        if !constant_time_eq(declared.as_bytes(), actual_b64.as_bytes()) {
            return Err(S3XmlError::new(
                StatusCode::BAD_REQUEST,
                "BadDigest",
                "The SHA-256 checksum you specified did not match what we received.",
                resource,
            ));
        }
    }

    if let Some(q) = query {
        for (k, v) in parse_query_pairs(q) {
            if k.eq_ignore_ascii_case("x-amz-checksum-sha256") {
                let declared = v.trim();
                if !constant_time_eq(declared.as_bytes(), actual_b64.as_bytes()) {
                    return Err(S3XmlError::new(
                        StatusCode::BAD_REQUEST,
                        "BadDigest",
                        "The SHA-256 checksum you specified did not match what we received.",
                        resource,
                    ));
                }
            }
        }
    }

    if let Some(hdr_val) = headers.get("x-amz-content-sha256") {
        let declared = hdr_val.to_str().map(str::trim).unwrap_or("");
        if declared != UNSIGNED_PAYLOAD {
            let declared_lower = declared.to_ascii_lowercase();
            if !constant_time_eq(declared_lower.as_bytes(), actual_hex.as_bytes()) {
                return Err(S3XmlError::new(
                    StatusCode::BAD_REQUEST,
                    "XAmzContentSHA256Mismatch",
                    "The provided 'x-amz-content-sha256' header does not match what was computed.",
                    resource,
                ));
            }
        }
    }

    Ok(())
}

/// Strictly verifies an incoming HTTP request using AWS SigV4 (either `Authorization` header
/// or presigned query parameters). Rejects unauthenticated, expired, skewed, or tampered requests.
fn verify_sigv4_request(
    method: &Method,
    uri: &Uri,
    headers: &HeaderMap,
    auth: &S3GatewayAuthConfig,
    now: DateTime<Utc>,
) -> Result<(), S3XmlError> {
    let resource = uri.path();
    let query_map = parse_query_map(uri.query());

    let has_presign_params = query_map.contains_key("X-Amz-Algorithm")
        || query_map.contains_key("X-Amz-Signature")
        || query_map.contains_key("X-Amz-Credential");

    if has_presign_params {
        return verify_sigv4_presigned(method, uri, headers, &query_map, auth, now);
    }

    if let Some(auth_header) = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        && auth_header.starts_with(AWS4_ALGORITHM)
    {
        return verify_sigv4_header(method, uri, headers, auth_header, auth, now);
    }

    Err(S3XmlError::new(
        StatusCode::FORBIDDEN,
        "AccessDenied",
        "Authentication required.",
        resource,
    ))
}

fn verify_sigv4_presigned(
    method: &Method,
    uri: &Uri,
    headers: &HeaderMap,
    query_map: &BTreeMap<String, String>,
    auth: &S3GatewayAuthConfig,
    now: DateTime<Utc>,
) -> Result<(), S3XmlError> {
    let resource = uri.path();

    let algorithm = query_map.get("X-Amz-Algorithm").map(String::as_str);
    if algorithm != Some(AWS4_ALGORITHM) {
        return Err(S3XmlError::new(
            StatusCode::FORBIDDEN,
            "AuthorizationQueryParametersError",
            "Unsupported or missing X-Amz-Algorithm.",
            resource,
        ));
    }

    let credential = query_map
        .get("X-Amz-Credential")
        .map(String::as_str)
        .ok_or_else(|| {
            S3XmlError::new(
                StatusCode::FORBIDDEN,
                "AuthorizationQueryParametersError",
                "Missing X-Amz-Credential.",
                resource,
            )
        })?;
    let amz_date = query_map
        .get("X-Amz-Date")
        .map(String::as_str)
        .ok_or_else(|| {
            S3XmlError::new(
                StatusCode::FORBIDDEN,
                "AuthorizationQueryParametersError",
                "Missing X-Amz-Date.",
                resource,
            )
        })?;
    let expires_raw = query_map
        .get("X-Amz-Expires")
        .map(String::as_str)
        .ok_or_else(|| {
            S3XmlError::new(
                StatusCode::FORBIDDEN,
                "AuthorizationQueryParametersError",
                "Missing X-Amz-Expires.",
                resource,
            )
        })?;
    let signed_headers_raw = query_map
        .get("X-Amz-SignedHeaders")
        .map(String::as_str)
        .ok_or_else(|| {
            S3XmlError::new(
                StatusCode::FORBIDDEN,
                "AuthorizationQueryParametersError",
                "Missing X-Amz-SignedHeaders.",
                resource,
            )
        })?;
    let provided_sig = query_map
        .get("X-Amz-Signature")
        .map(String::as_str)
        .ok_or_else(|| {
            S3XmlError::new(
                StatusCode::FORBIDDEN,
                "AuthorizationQueryParametersError",
                "Missing X-Amz-Signature.",
                resource,
            )
        })?;

    let signed_at = parse_amz_date(amz_date).ok_or_else(|| {
        S3XmlError::new(
            StatusCode::FORBIDDEN,
            "AuthorizationQueryParametersError",
            "Invalid X-Amz-Date format.",
            resource,
        )
    })?;

    let expires_secs = expires_raw.parse::<i64>().map_err(|_| {
        S3XmlError::new(
            StatusCode::FORBIDDEN,
            "AuthorizationQueryParametersError",
            "Invalid X-Amz-Expires value.",
            resource,
        )
    })?;
    if expires_secs <= 0 || expires_secs > auth.max_presign_expires_secs {
        return Err(S3XmlError::new(
            StatusCode::FORBIDDEN,
            "AuthorizationQueryParametersError",
            "X-Amz-Expires is out of allowed bounds.",
            resource,
        ));
    }

    // Strict TTL enforcement: fixes nexryai/google-drive-s3 bug #1.
    let expires_at = signed_at + Duration::seconds(expires_secs);
    if now > expires_at {
        return Err(S3XmlError::new(
            StatusCode::FORBIDDEN,
            "RequestExpired",
            "Request has expired.",
            resource,
        ));
    }
    if signed_at > now + Duration::seconds(auth.max_clock_skew_secs) {
        return Err(S3XmlError::new(
            StatusCode::FORBIDDEN,
            "RequestTimeTooSkewed",
            "The difference between the request time and the current time is too large.",
            resource,
        ));
    }

    let scope = parse_and_validate_credential_scope(credential, amz_date, auth, resource)?;
    let signed_headers = parse_signed_headers(signed_headers_raw, resource)?;

    let hashed_payload = if signed_headers.iter().any(|h| h == "x-amz-content-sha256") {
        headers
            .get("x-amz-content-sha256")
            .and_then(|v| v.to_str().ok())
            .unwrap_or(UNSIGNED_PAYLOAD)
    } else {
        UNSIGNED_PAYLOAD
    };

    let expected_sig = compute_sigv4_signature(
        method,
        uri,
        headers,
        &signed_headers,
        hashed_payload,
        amz_date,
        &scope,
        &auth.secret_access_key,
        true,
    )?;

    if !constant_time_eq(
        provided_sig.to_ascii_lowercase().as_bytes(),
        expected_sig.as_bytes(),
    ) {
        return Err(S3XmlError::new(
            StatusCode::FORBIDDEN,
            "SignatureDoesNotMatch",
            "The request signature we calculated does not match the signature you provided.",
            resource,
        ));
    }

    Ok(())
}

fn verify_sigv4_header(
    method: &Method,
    uri: &Uri,
    headers: &HeaderMap,
    auth_header: &str,
    auth: &S3GatewayAuthConfig,
    now: DateTime<Utc>,
) -> Result<(), S3XmlError> {
    let resource = uri.path();
    let rest = auth_header
        .strip_prefix(AWS4_ALGORITHM)
        .map(str::trim)
        .unwrap_or("");

    let mut credential: Option<&str> = None;
    let mut signed_headers_raw: Option<&str> = None;
    let mut provided_sig: Option<&str> = None;

    for part in rest.split(',') {
        let part = part.trim();
        if let Some(v) = part.strip_prefix("Credential=") {
            credential = Some(v.trim());
        } else if let Some(v) = part.strip_prefix("SignedHeaders=") {
            signed_headers_raw = Some(v.trim());
        } else if let Some(v) = part.strip_prefix("Signature=") {
            provided_sig = Some(v.trim());
        }
    }

    let credential = credential.ok_or_else(|| {
        S3XmlError::new(
            StatusCode::FORBIDDEN,
            "AuthorizationHeaderMalformed",
            "Missing Credential in Authorization header.",
            resource,
        )
    })?;
    let signed_headers_raw = signed_headers_raw.ok_or_else(|| {
        S3XmlError::new(
            StatusCode::FORBIDDEN,
            "AuthorizationHeaderMalformed",
            "Missing SignedHeaders in Authorization header.",
            resource,
        )
    })?;
    let provided_sig = provided_sig.ok_or_else(|| {
        S3XmlError::new(
            StatusCode::FORBIDDEN,
            "AuthorizationHeaderMalformed",
            "Missing Signature in Authorization header.",
            resource,
        )
    })?;

    let amz_date = headers
        .get("x-amz-date")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .ok_or_else(|| {
            S3XmlError::new(
                StatusCode::FORBIDDEN,
                "AccessDenied",
                "Missing x-amz-date header.",
                resource,
            )
        })?;
    let signed_at = parse_amz_date(amz_date).ok_or_else(|| {
        S3XmlError::new(
            StatusCode::FORBIDDEN,
            "AccessDenied",
            "Invalid x-amz-date header.",
            resource,
        )
    })?;

    if (now - signed_at).num_seconds().abs() > auth.max_clock_skew_secs {
        return Err(S3XmlError::new(
            StatusCode::FORBIDDEN,
            "RequestTimeTooSkewed",
            "The difference between the request time and the current time is too large.",
            resource,
        ));
    }

    let hashed_payload = headers
        .get("x-amz-content-sha256")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            S3XmlError::new(
                StatusCode::BAD_REQUEST,
                "InvalidRequest",
                "Missing x-amz-content-sha256 header.",
                resource,
            )
        })?;
    if hashed_payload != UNSIGNED_PAYLOAD
        && (hashed_payload.len() != 64 || !hashed_payload.bytes().all(|b| b.is_ascii_hexdigit()))
    {
        return Err(S3XmlError::new(
            StatusCode::BAD_REQUEST,
            "InvalidRequest",
            "Malformed x-amz-content-sha256 header.",
            resource,
        ));
    }

    let scope = parse_and_validate_credential_scope(credential, amz_date, auth, resource)?;
    let signed_headers = parse_signed_headers(signed_headers_raw, resource)?;

    let expected_sig = compute_sigv4_signature(
        method,
        uri,
        headers,
        &signed_headers,
        hashed_payload,
        amz_date,
        &scope,
        &auth.secret_access_key,
        false,
    )?;

    if !constant_time_eq(
        provided_sig.to_ascii_lowercase().as_bytes(),
        expected_sig.as_bytes(),
    ) {
        return Err(S3XmlError::new(
            StatusCode::FORBIDDEN,
            "SignatureDoesNotMatch",
            "The request signature we calculated does not match the signature you provided.",
            resource,
        ));
    }

    Ok(())
}

struct CredentialScope<'a> {
    date_stamp: &'a str,
    region: &'a str,
    service: &'a str,
}

fn parse_and_validate_credential_scope<'a>(
    credential: &'a str,
    amz_date: &str,
    auth: &S3GatewayAuthConfig,
    resource: &str,
) -> Result<CredentialScope<'a>, S3XmlError> {
    let parts: Vec<&str> = credential.split('/').collect();
    if parts.len() != 5 || parts[4] != "aws4_request" {
        return Err(S3XmlError::new(
            StatusCode::FORBIDDEN,
            "AuthorizationHeaderMalformed",
            "Malformed AWS SigV4 credential scope.",
            resource,
        ));
    }

    let access_key = parts[0];
    let date_stamp = parts[1];
    let region = parts[2];
    let service = parts[3];

    if !constant_time_eq(access_key.as_bytes(), auth.access_key_id.as_bytes()) {
        return Err(S3XmlError::new(
            StatusCode::FORBIDDEN,
            "InvalidAccessKeyId",
            "The AWS Access Key Id you provided does not exist in our records.",
            resource,
        ));
    }

    if amz_date.len() < 8 || &amz_date[..8] != date_stamp {
        return Err(S3XmlError::new(
            StatusCode::FORBIDDEN,
            "AuthorizationHeaderMalformed",
            "Credential date stamp does not match X-Amz-Date.",
            resource,
        ));
    }

    if region != auth.region || service != auth.service {
        return Err(S3XmlError::new(
            StatusCode::FORBIDDEN,
            "AuthorizationHeaderMalformed",
            "Credential region or service does not match this gateway.",
            resource,
        ));
    }

    Ok(CredentialScope {
        date_stamp,
        region,
        service,
    })
}

fn parse_signed_headers(raw: &str, resource: &str) -> Result<Vec<String>, S3XmlError> {
    if raw.is_empty() {
        return Err(S3XmlError::new(
            StatusCode::FORBIDDEN,
            "AuthorizationHeaderMalformed",
            "Empty SignedHeaders.",
            resource,
        ));
    }
    let headers: Vec<String> = raw
        .split(';')
        .map(|h| h.trim().to_ascii_lowercase())
        .collect();
    if !headers.iter().any(|h| h == "host") {
        return Err(S3XmlError::new(
            StatusCode::FORBIDDEN,
            "AuthorizationHeaderMalformed",
            "host header must be included in SignedHeaders.",
            resource,
        ));
    }
    for pair in headers.windows(2) {
        if pair[0] >= pair[1] {
            return Err(S3XmlError::new(
                StatusCode::FORBIDDEN,
                "AuthorizationHeaderMalformed",
                "SignedHeaders must be sorted and unique.",
                resource,
            ));
        }
    }
    Ok(headers)
}

#[allow(clippy::too_many_arguments)]
fn compute_sigv4_signature(
    method: &Method,
    uri: &Uri,
    headers: &HeaderMap,
    signed_headers: &[String],
    hashed_payload: &str,
    amz_date: &str,
    scope: &CredentialScope<'_>,
    secret_access_key: &str,
    exclude_query_signature: bool,
) -> Result<String, S3XmlError> {
    let canonical_uri = canonicalize_uri_path(uri.path());
    let canonical_query = canonicalize_query_string(uri.query(), exclude_query_signature);

    let mut canonical_headers = String::new();
    for name in signed_headers {
        let joined = collect_canonical_header_value(name, headers, uri);
        canonical_headers.push_str(name);
        canonical_headers.push(':');
        canonical_headers.push_str(&joined);
        canonical_headers.push('\n');
    }

    let signed_headers_str = signed_headers.join(";");
    let canonical_request = format!(
        "{}\n{}\n{}\n{}\n{}\n{}",
        method.as_str(),
        canonical_uri,
        canonical_query,
        canonical_headers,
        signed_headers_str,
        hashed_payload,
    );

    let canonical_request_hash = sha256_hex(canonical_request.as_bytes());
    let credential_scope = format!(
        "{}/{}/{}/aws4_request",
        scope.date_stamp, scope.region, scope.service
    );
    let string_to_sign =
        format!("{AWS4_ALGORITHM}\n{amz_date}\n{credential_scope}\n{canonical_request_hash}");

    let signing_key = derive_sigv4_signing_key(
        secret_access_key,
        scope.date_stamp,
        scope.region,
        scope.service,
    );
    let sig_bytes = hmac_sha256(&signing_key, string_to_sign.as_bytes());
    Ok(hex::encode(sig_bytes))
}

fn derive_sigv4_signing_key(
    secret_access_key: &str,
    date_stamp: &str,
    region: &str,
    service: &str,
) -> [u8; 32] {
    let mut k_secret = Zeroizing::new(Vec::with_capacity(4 + secret_access_key.len()));
    k_secret.extend_from_slice(b"AWS4");
    k_secret.extend_from_slice(secret_access_key.as_bytes());

    let k_date = hmac_sha256(&k_secret, date_stamp.as_bytes());
    let k_region = hmac_sha256(&k_date, region.as_bytes());
    let k_service = hmac_sha256(&k_region, service.as_bytes());
    hmac_sha256(&k_service, b"aws4_request")
}

fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; 32] {
    let mut mac =
        HmacSha256::new_from_slice(key).expect("HMAC-SHA256 accepts keys of arbitrary length");
    mac.update(data);
    let bytes = mac.finalize().into_bytes();
    let mut out = [0u8; 32];
    out.copy_from_slice(&bytes);
    out
}

fn collect_canonical_header_value(name: &str, headers: &HeaderMap, uri: &Uri) -> String {
    let mut values: Vec<String> = headers
        .get_all(name)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .map(normalize_header_value)
        .collect();

    if values.is_empty()
        && name == "host"
        && let Some(auth) = uri.authority()
    {
        values.push(auth.as_str().to_owned());
    }

    values.join(",")
}

fn normalize_header_value(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut in_ws = false;
    for ch in value.trim().chars() {
        if ch.is_ascii_whitespace() {
            if !in_ws {
                out.push(' ');
                in_ws = true;
            }
        } else {
            out.push(ch);
            in_ws = false;
        }
    }
    out
}

fn canonicalize_uri_path(raw_path: &str) -> String {
    if raw_path.is_empty() || raw_path == "/" {
        return "/".to_owned();
    }
    raw_path
        .split('/')
        .map(|seg| {
            let decoded = percent_decode(seg);
            aws_uri_encode(&decoded, true)
        })
        .collect::<Vec<_>>()
        .join("/")
}

fn canonicalize_query_string(raw_query: Option<&str>, exclude_signature: bool) -> String {
    let Some(q) = raw_query else {
        return String::new();
    };
    if q.is_empty() {
        return String::new();
    }

    let mut pairs: Vec<(String, String)> = parse_query_pairs(q)
        .into_iter()
        .filter(|(k, _)| !(exclude_signature && k == "X-Amz-Signature"))
        .map(|(k, v)| (aws_uri_encode(&k, true), aws_uri_encode(&v, true)))
        .collect();
    pairs.sort();

    pairs
        .into_iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("&")
}

fn parse_query_pairs(raw_query: &str) -> Vec<(String, String)> {
    raw_query
        .split('&')
        .filter(|part| !part.is_empty())
        .map(|part| match part.split_once('=') {
            Some((k, v)) => (percent_decode(k), percent_decode(v)),
            None => (percent_decode(part), String::new()),
        })
        .collect()
}

fn parse_query_map(raw_query: Option<&str>) -> BTreeMap<String, String> {
    let Some(q) = raw_query else {
        return BTreeMap::new();
    };
    parse_query_pairs(q).into_iter().collect()
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let Ok(decoded) = hex::decode(&bytes[i + 1..i + 3])
            && let Some(&b) = decoded.first()
        {
            out.push(b);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Percent-encodes `input` according to AWS SigV4 RFC 3986 rules (`A-Za-z0-9-_.~` unreserved).
pub fn aws_uri_encode(input: &str, encode_slash: bool) -> String {
    let mut out = String::with_capacity(input.len() + 16);
    for byte in input.bytes() {
        let unreserved = byte.is_ascii_alphanumeric()
            || matches!(byte, b'-' | b'_' | b'.' | b'~')
            || (!encode_slash && byte == b'/');
        if unreserved {
            out.push(byte as char);
        } else {
            out.push('%');
            out.push_str(&hex::encode_upper([byte]));
        }
    }
    out
}

fn parse_amz_date(value: &str) -> Option<DateTime<Utc>> {
    NaiveDateTime::parse_from_str(value, "%Y%m%dT%H%M%SZ")
        .ok()
        .map(|dt| dt.and_utc())
}

/// Computes standard base64-encoded SHA-256 digest matching S3 `x-amz-checksum-sha256`.
pub fn sha256_base64(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    base64::engine::general_purpose::STANDARD.encode(digest)
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn parse_http_byte_range(header_val: &str, total_len: usize) -> Option<(usize, usize)> {
    if total_len == 0 {
        return None;
    }
    let spec = header_val.trim().strip_prefix("bytes=")?;
    // Reject multi-range specs for simplicity and strict S3 single-range compliance.
    if spec.contains(',') {
        return None;
    }
    let (start_str, end_str) = spec.split_once('-')?;
    let start_str = start_str.trim();
    let end_str = end_str.trim();

    if start_str.is_empty() {
        let suffix_len = end_str.parse::<usize>().ok()?;
        if suffix_len == 0 {
            return None;
        }
        let start = total_len.saturating_sub(suffix_len);
        return Some((start, total_len - 1));
    }

    let start = start_str.parse::<usize>().ok()?;
    if start >= total_len {
        return None;
    }

    if end_str.is_empty() {
        return Some((start, total_len - 1));
    }

    let end = end_str.parse::<usize>().ok()?;
    if end < start {
        return None;
    }
    Some((start, end.min(total_len - 1)))
}

fn xml_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Signs an HTTP request using AWS SigV4 header authentication and returns all headers that
/// should be attached to the request (`host`, `x-amz-date`, `x-amz-content-sha256`,
/// `authorization`, plus any `extra_headers` passed in).
pub fn sign_sigv4_headers(
    method: &Method,
    path_and_query: &str,
    host: &str,
    extra_headers: &[(&str, &str)],
    payload: &[u8],
    auth: &S3GatewayAuthConfig,
    now: DateTime<Utc>,
) -> Vec<(String, String)> {
    let amz_date = now.format("%Y%m%dT%H%M%SZ").to_string();
    let date_stamp = now.format("%Y%m%d").to_string();

    let mut header_map = BTreeMap::<String, String>::new();
    header_map.insert("host".to_owned(), host.to_owned());
    header_map.insert("x-amz-date".to_owned(), amz_date.clone());
    for &(k, v) in extra_headers {
        header_map.insert(k.to_ascii_lowercase(), v.to_owned());
    }
    let hashed_payload = header_map
        .entry("x-amz-content-sha256".to_owned())
        .or_insert_with(|| sha256_hex(payload))
        .clone();

    let (raw_path, raw_query) = match path_and_query.split_once('?') {
        Some((p, q)) => (p, Some(q)),
        None => (path_and_query, None),
    };
    let canonical_uri = canonicalize_uri_path(raw_path);
    let canonical_query = canonicalize_query_string(raw_query, false);

    let signed_headers: Vec<String> = header_map.keys().cloned().collect();
    let mut canonical_headers = String::new();
    for (k, v) in &header_map {
        canonical_headers.push_str(k);
        canonical_headers.push(':');
        canonical_headers.push_str(&normalize_header_value(v));
        canonical_headers.push('\n');
    }

    let signed_headers_str = signed_headers.join(";");
    let canonical_request = format!(
        "{}\n{}\n{}\n{}\n{}\n{}",
        method.as_str(),
        canonical_uri,
        canonical_query,
        canonical_headers,
        signed_headers_str,
        hashed_payload,
    );

    let credential_scope = format!("{date_stamp}/{}/{}/aws4_request", auth.region, auth.service);
    let string_to_sign = format!(
        "{AWS4_ALGORITHM}\n{amz_date}\n{credential_scope}\n{}",
        sha256_hex(canonical_request.as_bytes()),
    );
    let signing_key = derive_sigv4_signing_key(
        &auth.secret_access_key,
        &date_stamp,
        &auth.region,
        &auth.service,
    );
    let signature = hex::encode(hmac_sha256(&signing_key, string_to_sign.as_bytes()));

    let authorization = format!(
        "{AWS4_ALGORITHM} Credential={}/{credential_scope}, SignedHeaders={signed_headers_str}, Signature={signature}",
        auth.access_key_id,
    );

    let mut out: Vec<(String, String)> = header_map.into_iter().collect();
    out.push(("authorization".to_owned(), authorization));
    out
}

/// Generates an AWS SigV4 presigned path+query string (`/{bucket}/{key}?X-Amz-Algorithm=...`)
/// bound to `signed_at` and `expires_secs`.
#[allow(clippy::too_many_arguments)]
pub fn presign_sigv4_url(
    method: &Method,
    path: &str,
    extra_query: &[(&str, &str)],
    host: &str,
    extra_signed_headers: &[(&str, &str)],
    expires_secs: i64,
    auth: &S3GatewayAuthConfig,
    signed_at: DateTime<Utc>,
) -> String {
    let amz_date = signed_at.format("%Y%m%dT%H%M%SZ").to_string();
    let date_stamp = signed_at.format("%Y%m%d").to_string();
    let credential_scope = format!("{date_stamp}/{}/{}/aws4_request", auth.region, auth.service);
    let credential = format!("{}/{credential_scope}", auth.access_key_id);

    let mut signed_map = BTreeMap::<String, String>::new();
    signed_map.insert("host".to_owned(), host.to_owned());
    for &(k, v) in extra_signed_headers {
        signed_map.insert(k.to_ascii_lowercase(), v.to_owned());
    }
    let signed_headers_str = signed_map.keys().cloned().collect::<Vec<_>>().join(";");

    let mut query_pairs: Vec<(String, String)> = extra_query
        .iter()
        .map(|&(k, v)| (k.to_owned(), v.to_owned()))
        .collect();
    query_pairs.push(("X-Amz-Algorithm".to_owned(), AWS4_ALGORITHM.to_owned()));
    query_pairs.push(("X-Amz-Credential".to_owned(), credential));
    query_pairs.push(("X-Amz-Date".to_owned(), amz_date.clone()));
    query_pairs.push(("X-Amz-Expires".to_owned(), expires_secs.to_string()));
    query_pairs.push(("X-Amz-SignedHeaders".to_owned(), signed_headers_str.clone()));

    let mut encoded_pairs: Vec<(String, String)> = query_pairs
        .into_iter()
        .map(|(k, v)| (aws_uri_encode(&k, true), aws_uri_encode(&v, true)))
        .collect();
    encoded_pairs.sort();
    let canonical_query = encoded_pairs
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("&");

    let canonical_uri = canonicalize_uri_path(path);
    let mut canonical_headers = String::new();
    for (k, v) in &signed_map {
        canonical_headers.push_str(k);
        canonical_headers.push(':');
        canonical_headers.push_str(&normalize_header_value(v));
        canonical_headers.push('\n');
    }

    let hashed_payload = signed_map
        .get("x-amz-content-sha256")
        .map(String::as_str)
        .unwrap_or(UNSIGNED_PAYLOAD);

    let canonical_request = format!(
        "{}\n{}\n{}\n{}\n{}\n{}",
        method.as_str(),
        canonical_uri,
        canonical_query,
        canonical_headers,
        signed_headers_str,
        hashed_payload,
    );
    let string_to_sign = format!(
        "{AWS4_ALGORITHM}\n{amz_date}\n{credential_scope}\n{}",
        sha256_hex(canonical_request.as_bytes()),
    );
    let signing_key = derive_sigv4_signing_key(
        &auth.secret_access_key,
        &date_stamp,
        &auth.region,
        &auth.service,
    );
    let signature = hex::encode(hmac_sha256(&signing_key, string_to_sign.as_bytes()));

    format!("{canonical_uri}?{canonical_query}&X-Amz-Signature={signature}")
}
