//! Switchable object storage provider (`S3` / server-side `GoogleDrive`) with envelope
//! AES-256-GCM encryption, Drive owner verification, resumable uploads, SHA-256 integrity
//! checks, `storage_object_providers` registry, and `user_quota::storage_quota` integration (RX-10).

pub mod crypto;
pub mod drive;
pub mod registry;
pub mod s3;
#[cfg(feature = "service")]
pub mod s3_gateway;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use chrono::{Duration, Utc};
use sqlx::PgPool;
use thiserror::Error;
use user_quota::storage_quota::pg::{
    CommitUploadInput, PgPhysicalPoolPolicy, ReserveUploadInput, commit_upload_in_tx,
    delete_object_in_tx, release_upload_in_tx, reserve_upload_in_tx, upsert_physical_pool_in_tx,
};
use user_quota::storage_quota::{
    PhysicalPoolState, StorageAccountState, StorageOwner, StorageQuotaEngine, StorageQuotaError,
    StorageReservation,
};
use uuid::Uuid;

pub use crypto::{
    AES_KEY_LEN, CryptoError, DigestKind, ENVELOPE_MAGIC, ENVELOPE_OVERHEAD_BYTES,
    ENVELOPE_VERSION, EncryptedEnvelope, EnvelopeCipher, GCM_NONCE_LEN, GCM_TAG_LEN, MasterKey,
    OwnerKeyRing, WRAPPED_DEK_LEN, sha256_hex, verify_sha256_hex,
};
pub use drive::{
    DEFAULT_DRIVE_API_BASE_URL, DEFAULT_DRIVE_UPLOAD_BASE_URL, DEFAULT_GOOGLE_OAUTH_TOKEN_URL,
    DEFAULT_MAX_UPLOAD_RETRIES, DEFAULT_RESUMABLE_CHUNK_SIZE_BYTES, DriveAboutInfo,
    DriveAboutStorageQuota, DriveAboutUser, DriveApiError, DriveErrorKind, DriveFileMetadata,
    DriveFolderInfo, DriveOAuthRefreshConfig, DriveOwnerPolicy, DriveTransport, DriveUploadReceipt,
    GOOGLE_DRIVE_FOLDER_MIME, GoogleDriveAdapter, HttpDriveTransport, InMemoryDriveTransport,
    InitiateResumableUploadRequest, InjectedDriveFault, ROX_DRIVE_EXPECTED_OWNER_ENV,
    ROX_DRIVE_EXPECTED_OWNER_PERMISSION_ID_ENV, ReqwestDriveClient, ResumableChunkOutcome,
    ResumableUploadSession, owner_folder_segments, validate_external_file_id_syntax,
    verify_drive_owner,
};
pub use registry::{
    InMemoryStorageObjectRegistry, PgStorageObjectRegistry, StorageObjectRecord,
    StorageObjectRegistry, StorageProviderKind,
};
pub use s3::{
    AwsS3ObjectBackend, InMemoryS3Backend, S3ObjectBackend, S3ObjectHead, S3StoredObject,
    STAGING_OBJECT_PREFIX, is_staging_key, staging_object_key,
};
#[cfg(feature = "service")]
pub use s3_gateway::{
    AWS4_ALGORITHM, DEFAULT_MAX_CLOCK_SKEW_SECS, DEFAULT_MAX_OBJECT_BYTES,
    DEFAULT_MAX_PRESIGN_EXPIRES_SECS, DriveCapacityReport, GatewayHealthResponse,
    InMemoryS3PointerIndex, PgS3PointerIndex, S3GatewayAuthConfig, S3GatewayConfig, S3GatewayState,
    S3ObjectPointer, S3PointerIndex, UNSIGNED_PAYLOAD, aws_uri_encode, presign_sigv4_url,
    s3_gateway_router, sha256_base64, sign_sigv4_headers,
};

/// Default reservation TTL applied to storage uploads when callers do not specify one.
pub const DEFAULT_UPLOAD_RESERVATION_TTL_SECS: i64 = 900;

/// Errors returned by [`StorageProvider`] operations.
#[derive(Debug, Error)]
pub enum StorageError {
    /// Authenticated Google Drive account did not match `ROX_DRIVE_EXPECTED_OWNER` and pinned `permissionId`.
    #[error(
        "google drive owner verification failed: expected permissionId `{expected_permission_id}`, got `{actual_permission_id}`"
    )]
    OwnerMismatch {
        /// Pinned expected `permissionId`.
        expected_permission_id: String,
        /// Observed `permissionId` from `about.get`.
        actual_permission_id: String,
    },
    /// New writes to Google Drive are paused (`drive_writes_enabled = false`).
    #[error("google drive writes are disabled")]
    DriveWritesDisabled,
    /// Caller does not own or have access to the requested object or Drive file.
    #[error("storage access forbidden for owner {owner:?} on object `{object_id}`")]
    Forbidden {
        /// Owner attempting the operation.
        owner: StorageOwner,
        /// Logical object ID denied.
        object_id: String,
    },
    /// Client-supplied or persisted external file ID escaped the owner's deterministic Drive folder.
    #[error("external file id `{external_file_id}` escapes allowed owner folder boundary")]
    PathEscapeForbidden {
        /// Rejected external Drive file ID.
        external_file_id: String,
    },
    /// Object or version does not exist in either `storage_object_providers` or legacy S3.
    #[error("storage object not found: `{object_id}` version `{version_id}`")]
    NotFound {
        /// Missing object ID.
        object_id: String,
        /// Missing version ID.
        version_id: String,
    },
    /// Object is currently in Trash and cannot be read until restored.
    #[error("storage object is trashed: `{object_id}` version `{version_id}`")]
    Trashed {
        /// Trashed object ID.
        object_id: String,
        /// Trashed version ID.
        version_id: String,
    },
    /// Requested byte range is inverted or out of bounds.
    #[error("invalid byte range {start}..={end_inclusive}")]
    InvalidRange {
        /// Start byte index.
        start: u64,
        /// Inclusive end byte index.
        end_inclusive: u64,
    },
    /// SHA-256 verification of ciphertext or plaintext failed; no registry pointer was committed.
    #[error("{kind:?} sha256 mismatch: expected {expected}, actual {actual}")]
    IntegrityMismatch {
        /// Which digest failed (`Plaintext` or `Ciphertext`).
        kind: DigestKind,
        /// Expected hex SHA-256 digest.
        expected: String,
        /// Actual hex SHA-256 digest.
        actual: String,
    },
    /// Cryptographic error during envelope seal/open.
    #[error("crypto error: {0}")]
    Crypto(CryptoError),
    /// Quota reservation, commit, release, or deletion error from `user_quota::storage_quota`.
    #[error("storage quota error: {0}")]
    Quota(#[from] StorageQuotaError),
    /// Upstream Google Drive API error.
    #[error("google drive error: {0}")]
    Drive(#[from] DriveApiError),
    /// S3 backend operation error.
    #[error("s3 backend error: {0}")]
    S3(String),
    /// Registry persistence error (`storage_object_providers` / `physical_pool_state`).
    #[error("storage registry error: {0}")]
    Registry(String),
    /// Invalid or incomplete storage provider configuration.
    #[error("storage provider configuration error: {0}")]
    Configuration(String),
}

impl From<CryptoError> for StorageError {
    fn from(err: CryptoError) -> Self {
        match err {
            CryptoError::IntegrityMismatch {
                kind,
                expected,
                actual,
            } => Self::IntegrityMismatch {
                kind,
                expected,
                actual,
            },
            other => Self::Crypto(other),
        }
    }
}

/// Quota accounting port bridging [`RoutedStorageProvider`] to `user_quota::storage_quota`.
#[async_trait::async_trait]
pub trait StorageQuotaPort: Send + Sync {
    /// Atomically reserves logical bytes and physical encryption overhead for `upload_id`.
    async fn reserve_upload(
        &self,
        owner: StorageOwner,
        upload_id: Uuid,
        bytes: i64,
        encryption_overhead_bytes: i64,
        ttl: Duration,
    ) -> Result<StorageReservation, StorageQuotaError>;

    /// Finalizes a reserved upload after verified persistence.
    async fn commit_upload(
        &self,
        upload_id: Uuid,
        actual_bytes: i64,
        reserved_overhead_bytes: i64,
        actual_overhead_bytes: i64,
    ) -> Result<StorageReservation, StorageQuotaError>;

    /// Releases an active reservation on upload abort or verification failure.
    async fn release_upload(
        &self,
        upload_id: Uuid,
        reserved_overhead_bytes: i64,
    ) -> Result<StorageReservation, StorageQuotaError>;

    /// Frees logical bytes and physical encryption overhead after permanent purge.
    async fn delete_object_with_overhead(
        &self,
        owner: StorageOwner,
        object_bytes: i64,
        encryption_overhead_bytes: i64,
    ) -> Result<StorageAccountState, StorageQuotaError>;

    /// Updates observed physical pool telemetry (`about.storageQuota`) in the quota engine.
    async fn observe_physical_pool(
        &self,
        state: &PhysicalPoolState,
    ) -> Result<(), StorageQuotaError>;
}

/// In-memory [`StorageQuotaPort`] delegating to `user_quota::storage_quota::StorageQuotaEngine`.
#[derive(Clone, Debug)]
pub struct InMemoryQuotaAdapter {
    engine: Arc<StorageQuotaEngine>,
}

impl InMemoryQuotaAdapter {
    /// Wraps an `Arc<StorageQuotaEngine>`.
    pub fn new(engine: Arc<StorageQuotaEngine>) -> Self {
        Self { engine }
    }

    /// Returns the wrapped [`StorageQuotaEngine`].
    pub fn engine(&self) -> &Arc<StorageQuotaEngine> {
        &self.engine
    }
}

#[async_trait::async_trait]
impl StorageQuotaPort for InMemoryQuotaAdapter {
    async fn reserve_upload(
        &self,
        owner: StorageOwner,
        upload_id: Uuid,
        bytes: i64,
        encryption_overhead_bytes: i64,
        ttl: Duration,
    ) -> Result<StorageReservation, StorageQuotaError> {
        self.engine
            .reserve_upload(owner, upload_id, bytes, encryption_overhead_bytes, ttl)
    }

    async fn commit_upload(
        &self,
        upload_id: Uuid,
        actual_bytes: i64,
        _reserved_overhead_bytes: i64,
        _actual_overhead_bytes: i64,
    ) -> Result<StorageReservation, StorageQuotaError> {
        self.engine.commit_upload(upload_id, actual_bytes)
    }

    async fn release_upload(
        &self,
        upload_id: Uuid,
        _reserved_overhead_bytes: i64,
    ) -> Result<StorageReservation, StorageQuotaError> {
        self.engine.release_upload(upload_id)
    }

    async fn delete_object_with_overhead(
        &self,
        owner: StorageOwner,
        object_bytes: i64,
        encryption_overhead_bytes: i64,
    ) -> Result<StorageAccountState, StorageQuotaError> {
        self.engine
            .delete_object_with_overhead(owner, object_bytes, encryption_overhead_bytes)
    }

    async fn observe_physical_pool(
        &self,
        state: &PhysicalPoolState,
    ) -> Result<(), StorageQuotaError> {
        self.engine.observe_physical_pool(
            state.limit_bytes,
            state.usage_bytes,
            state.safety_margin_bytes,
            state.observed_at,
        );
        Ok(())
    }
}

/// PostgreSQL [`StorageQuotaPort`] delegating to `user_quota::storage_quota::pg` transactions.
#[derive(Clone, Debug)]
pub struct PgQuotaAdapter {
    pool: PgPool,
    policy: PgPhysicalPoolPolicy,
}

impl PgQuotaAdapter {
    /// Creates a PostgreSQL quota adapter with default physical pool policy.
    pub fn new(pool: PgPool) -> Self {
        Self {
            pool,
            policy: PgPhysicalPoolPolicy::default(),
        }
    }

    /// Creates a PostgreSQL quota adapter with an explicit [`PgPhysicalPoolPolicy`].
    pub fn with_policy(pool: PgPool, policy: PgPhysicalPoolPolicy) -> Self {
        Self { pool, policy }
    }
}

#[async_trait::async_trait]
impl StorageQuotaPort for PgQuotaAdapter {
    async fn reserve_upload(
        &self,
        owner: StorageOwner,
        upload_id: Uuid,
        bytes: i64,
        encryption_overhead_bytes: i64,
        ttl: Duration,
    ) -> Result<StorageReservation, StorageQuotaError> {
        let input = ReserveUploadInput {
            owner,
            upload_id,
            bytes,
            encryption_overhead_bytes,
            ttl,
            now: Utc::now(),
        };
        let mut tx = self.pool.begin().await?;
        let reservation = reserve_upload_in_tx(&mut tx, &self.policy, &input).await?;
        tx.commit().await?;
        Ok(reservation)
    }

    async fn commit_upload(
        &self,
        upload_id: Uuid,
        actual_bytes: i64,
        reserved_overhead_bytes: i64,
        actual_overhead_bytes: i64,
    ) -> Result<StorageReservation, StorageQuotaError> {
        let input = CommitUploadInput {
            upload_id,
            actual_bytes,
            reserved_overhead_bytes,
            actual_overhead_bytes,
            now: Utc::now(),
        };
        let mut tx = self.pool.begin().await?;
        let reservation = commit_upload_in_tx(&mut tx, &self.policy.pool_id, &input).await?;
        tx.commit().await?;
        Ok(reservation)
    }

    async fn release_upload(
        &self,
        upload_id: Uuid,
        reserved_overhead_bytes: i64,
    ) -> Result<StorageReservation, StorageQuotaError> {
        let mut tx = self.pool.begin().await?;
        let reservation = release_upload_in_tx(
            &mut tx,
            &self.policy.pool_id,
            upload_id,
            reserved_overhead_bytes,
        )
        .await?;
        tx.commit().await?;
        Ok(reservation)
    }

    async fn delete_object_with_overhead(
        &self,
        owner: StorageOwner,
        object_bytes: i64,
        encryption_overhead_bytes: i64,
    ) -> Result<StorageAccountState, StorageQuotaError> {
        let mut tx = self.pool.begin().await?;
        let state = delete_object_in_tx(
            &mut tx,
            &self.policy.pool_id,
            owner,
            object_bytes,
            encryption_overhead_bytes,
        )
        .await?;
        tx.commit().await?;
        Ok(state)
    }

    async fn observe_physical_pool(
        &self,
        state: &PhysicalPoolState,
    ) -> Result<(), StorageQuotaError> {
        let mut tx = self.pool.begin().await?;
        let _ = upsert_physical_pool_in_tx(&mut tx, state).await?;
        tx.commit().await?;
        Ok(())
    }
}

/// Controls how [`RoutedStorageProvider`] handles new writes when `drive_writes_enabled == false`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WriteFreezeBehavior {
    /// Route new writes to S3 while continuing to read existing Google Drive objects from the registry.
    FallbackToS3,
    /// Reject new writes targeting Google Drive with [`StorageError::DriveWritesDisabled`].
    RejectDriveWrites,
}

/// Request to store a new immutable object version.
#[derive(Clone, Debug)]
pub struct PutObjectRequest {
    /// Unique upload identifier tying quota reservation, staging, and Drive resumable upload together.
    pub upload_id: Uuid,
    /// Deterministic idempotency marker written onto Drive folders and files.
    pub operation_id: Uuid,
    /// Logical owner charged for the object (`account` or `team` + UUID).
    pub owner: StorageOwner,
    /// Stable object identifier (e.g. document ID).
    pub object_id: String,
    /// Immutable version identifier.
    pub version_id: String,
    /// Logical MIME content type (e.g. `text/markdown`, `application/pdf`, DOCX MIME).
    pub content_type: String,
    /// Plaintext object bytes to store.
    pub bytes: Vec<u8>,
    /// Reservation TTL for quota accounting.
    pub reservation_ttl: Duration,
    /// Optional explicit provider override (`None` uses the router's active write provider).
    pub target_provider: Option<StorageProviderKind>,
}

impl PutObjectRequest {
    /// Constructs a [`PutObjectRequest`] with fresh UUIDv7 `upload_id` and `operation_id`.
    pub fn new(
        owner: StorageOwner,
        object_id: impl Into<String>,
        version_id: impl Into<String>,
        content_type: impl Into<String>,
        bytes: Vec<u8>,
    ) -> Self {
        Self {
            upload_id: Uuid::now_v7(),
            operation_id: Uuid::now_v7(),
            owner,
            object_id: object_id.into(),
            version_id: version_id.into(),
            content_type: content_type.into(),
            bytes,
            reservation_ttl: Duration::seconds(DEFAULT_UPLOAD_RESERVATION_TTL_SECS),
            target_provider: None,
        }
    }
}

/// Metadata returned after storing an object version.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredObjectMetadata {
    /// Persisted registry record from `storage_object_providers`.
    pub record: StorageObjectRecord,
    /// Logical MIME content type stored for the object.
    pub content_type: String,
    /// Total physical bytes stored (`size_bytes` for S3, `size_bytes + ENVELOPE_OVERHEAD_BYTES` for Drive).
    pub ciphertext_size_bytes: i64,
    /// Finalized Google Drive resumable upload session details, when stored on Drive.
    pub resumable_session: Option<ResumableUploadSession>,
}

/// Request to read a stored object version (with optional legacy S3 fallback key).
#[derive(Clone, Debug)]
pub struct GetObjectRequest {
    /// Owner requesting access (checked strictly against `storage_object_providers.owner`).
    pub owner: StorageOwner,
    /// Logical object identifier.
    pub object_id: String,
    /// Version identifier.
    pub version_id: String,
    /// Optional legacy S3 object key used when no row exists in `storage_object_providers`.
    pub legacy_s3_key: Option<String>,
    /// When `false`, trashed objects return [`StorageError::Trashed`].
    pub include_trashed: bool,
}

impl GetObjectRequest {
    /// Builds a standard read request for a live (non-trashed) object version.
    pub fn new(
        owner: StorageOwner,
        object_id: impl Into<String>,
        version_id: impl Into<String>,
    ) -> Self {
        Self {
            owner,
            object_id: object_id.into(),
            version_id: version_id.into(),
            legacy_s3_key: None,
            include_trashed: false,
        }
    }

    /// Attaches a legacy S3 object key for backwards-compatible reads of unregistered S3 objects.
    pub fn with_legacy_s3_key(mut self, key: impl Into<String>) -> Self {
        self.legacy_s3_key = Some(key.into());
        self
    }
}

/// Plaintext payload and verification metadata returned by [`StorageProvider::get_object`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RetrievedObject {
    /// Logical object identifier.
    pub object_id: String,
    /// Version identifier.
    pub version_id: String,
    /// Backing provider that served the bytes.
    pub provider: StorageProviderKind,
    /// Logical MIME content type.
    pub content_type: String,
    /// Verified lowercase hex SHA-256 of `bytes`.
    pub plaintext_sha256: String,
    /// Verified lowercase hex SHA-256 of the encrypted Drive envelope, if stored on Drive.
    pub ciphertext_sha256: Option<String>,
    /// Verified plaintext bytes.
    pub bytes: Vec<u8>,
    /// `true` when served through the legacy unregistered S3 fallback path.
    pub legacy_fallback: bool,
}

/// Request to inspect object metadata without returning payload bytes.
#[derive(Clone, Debug)]
pub struct HeadObjectRequest {
    /// Owner requesting metadata.
    pub owner: StorageOwner,
    /// Logical object identifier.
    pub object_id: String,
    /// Version identifier.
    pub version_id: String,
    /// Optional legacy S3 object key used when unregistered.
    pub legacy_s3_key: Option<String>,
}

/// Metadata summary returned by [`StorageProvider::head_object`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObjectHead {
    /// Logical object identifier.
    pub object_id: String,
    /// Version identifier.
    pub version_id: String,
    /// Backing storage provider.
    pub provider: StorageProviderKind,
    /// Provider-native file handle (`fileId` on Drive or S3 object key).
    pub external_file_id: Option<String>,
    /// Logical MIME content type.
    pub content_type: String,
    /// Plaintext byte length.
    pub size_bytes: i64,
    /// Physical byte length including envelope overhead.
    pub ciphertext_size_bytes: i64,
    /// Recorded plaintext SHA-256 hex digest, when registered.
    pub plaintext_sha256: Option<String>,
    /// Recorded ciphertext SHA-256 hex digest, when stored encrypted on Drive.
    pub ciphertext_sha256: Option<String>,
    /// Whether the object is currently in Trash.
    pub trashed: bool,
    /// `true` when served through legacy S3 fallback.
    pub legacy_fallback: bool,
}

/// Request for an inclusive byte range `[start..=end_inclusive]` of plaintext bytes.
#[derive(Clone, Debug)]
pub struct GetRangeRequest {
    /// Owner requesting access.
    pub owner: StorageOwner,
    /// Logical object identifier.
    pub object_id: String,
    /// Version identifier.
    pub version_id: String,
    /// Inclusive 0-based start offset in plaintext bytes.
    pub start: u64,
    /// Inclusive 0-based end offset in plaintext bytes.
    pub end_inclusive: u64,
    /// Optional legacy S3 key used when unregistered.
    pub legacy_s3_key: Option<String>,
}

/// Request to create an independent copy of an object charged against `destination_owner`'s quota.
#[derive(Clone, Debug)]
pub struct CopyObjectRequest {
    /// Upload identifier for the recipient's quota reservation.
    pub upload_id: Uuid,
    /// Deterministic operation marker for the destination object.
    pub operation_id: Uuid,
    /// Owner of the source object.
    pub source_owner: StorageOwner,
    /// Source object ID.
    pub source_object_id: String,
    /// Source version ID.
    pub source_version_id: String,
    /// Optional legacy S3 key if copying an unregistered legacy object.
    pub source_legacy_s3_key: Option<String>,
    /// Owner charged for the new independent copy (re-encrypted under their own key).
    pub destination_owner: StorageOwner,
    /// Destination object ID.
    pub destination_object_id: String,
    /// Destination version ID.
    pub destination_version_id: String,
}

/// Request to move an object into Trash (bytes stay occupied in quota until purge).
#[derive(Clone, Debug)]
pub struct TrashObjectRequest {
    /// Owner of the object.
    pub owner: StorageOwner,
    /// Logical object ID.
    pub object_id: String,
    /// Version ID.
    pub version_id: String,
}

/// Request to restore an object from Trash.
#[derive(Clone, Debug)]
pub struct RestoreObjectRequest {
    /// Owner of the object.
    pub owner: StorageOwner,
    /// Logical object ID.
    pub object_id: String,
    /// Version ID.
    pub version_id: String,
}

/// Request to permanently purge an object and release its quota bytes.
#[derive(Clone, Debug)]
pub struct PurgeObjectRequest {
    /// Owner of the object.
    pub owner: StorageOwner,
    /// Logical object ID.
    pub object_id: String,
    /// Version ID.
    pub version_id: String,
}

/// Resulting Trash state after [`StorageProvider::trash_object`] or [`StorageProvider::restore_object`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrashState {
    /// Logical object ID.
    pub object_id: String,
    /// Version ID.
    pub version_id: String,
    /// Provider holding the object.
    pub provider: StorageProviderKind,
    /// `true` when in Trash, `false` when live.
    pub trashed: bool,
}

/// Receipt returned after permanent object purge and quota release.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PurgeReceipt {
    /// Purged object ID.
    pub object_id: String,
    /// Purged version ID.
    pub version_id: String,
    /// Provider from which the object was permanently deleted.
    pub provider: StorageProviderKind,
    /// Logical bytes freed in `user_quota::storage_quota`.
    pub freed_logical_bytes: i64,
    /// Physical encryption overhead bytes freed in the physical pool.
    pub freed_overhead_bytes: i64,
}

/// Request for verified cross-provider migration (`S3 -> Drive` or `Drive -> S3`).
#[derive(Clone, Debug)]
pub struct MigrateObjectRequest {
    /// Upload identifier for staging / optional legacy quota booking.
    pub upload_id: Uuid,
    /// Operation marker attached to destination Drive objects/folders.
    pub operation_id: Uuid,
    /// Owner of the object being migrated.
    pub owner: StorageOwner,
    /// Logical object ID.
    pub object_id: String,
    /// Version ID.
    pub version_id: String,
    /// Legacy S3 key when migrating an unregistered S3 object.
    pub legacy_s3_key: Option<String>,
    /// When `true`, deletes the source copy strictly AFTER destination SHA-256 verification and registry switch.
    pub delete_source_after_verify: bool,
    /// When `true` and migrating an unregistered legacy S3 object, books its bytes into `user_quota`.
    pub charge_quota_if_legacy: bool,
}

/// Receipt returned after verified cross-provider object migration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MigrationReceipt {
    /// Original storage provider before migration.
    pub from_provider: StorageProviderKind,
    /// New active storage provider after verified switch.
    pub to_provider: StorageProviderKind,
    /// Updated `storage_object_providers` record pointing at `to_provider`.
    pub record: StorageObjectRecord,
    /// Whether the source copy was deleted after verification succeeded.
    pub source_deleted: bool,
}

/// Switchable storage provider interface supporting S3, server-side Google Drive, legacy S3 reads,
/// write-freeze cutover, independent copy, trash/restore/purge, and verified cross-provider migration.
#[async_trait::async_trait]
pub trait StorageProvider: Send + Sync {
    /// Returns the currently configured active write provider.
    fn active_write_provider(&self) -> StorageProviderKind;

    /// Returns `true` when new writes to Google Drive are permitted.
    fn drive_writes_enabled(&self) -> bool;

    /// Stores a new immutable object version with quota accounting and SHA-256 verification.
    async fn put_object(
        &self,
        request: PutObjectRequest,
    ) -> Result<StoredObjectMetadata, StorageError>;

    /// Reads and verifies an object version (transparently supporting Drive, S3, and legacy S3).
    async fn get_object(&self, request: GetObjectRequest) -> Result<RetrievedObject, StorageError>;

    /// Reads verified metadata for an object version without returning payload bytes.
    async fn head_object(&self, request: HeadObjectRequest) -> Result<ObjectHead, StorageError>;

    /// Reads an inclusive plaintext byte range `[start..=end_inclusive]`.
    async fn get_range(&self, request: GetRangeRequest) -> Result<Vec<u8>, StorageError>;

    /// Creates an independent copy charged against `destination_owner`'s quota and encrypted under their key.
    async fn copy_object(
        &self,
        request: CopyObjectRequest,
    ) -> Result<StoredObjectMetadata, StorageError>;

    /// Moves an object into Trash without freeing quota bytes.
    async fn trash_object(&self, request: TrashObjectRequest) -> Result<TrashState, StorageError>;

    /// Restores a trashed object back to live readability.
    async fn restore_object(
        &self,
        request: RestoreObjectRequest,
    ) -> Result<TrashState, StorageError>;

    /// Permanently deletes an object and frees its logical + physical overhead quota bytes.
    async fn purge_object(&self, request: PurgeObjectRequest)
    -> Result<PurgeReceipt, StorageError>;

    /// Migrates an S3 (or legacy S3) object to Google Drive, deleting the S3 original only after
    /// full SHA-256 verification and atomic registry pointer switch.
    async fn migrate_object_s3_to_drive_verified(
        &self,
        request: MigrateObjectRequest,
    ) -> Result<MigrationReceipt, StorageError>;

    /// Migrates a Google Drive object back to S3, deleting the Drive copy only after
    /// full SHA-256 verification and atomic registry pointer switch.
    async fn migrate_object_drive_to_s3_verified(
        &self,
        request: MigrateObjectRequest,
    ) -> Result<MigrationReceipt, StorageError>;
}

/// Production switchable [`StorageProvider`] routing reads via `storage_object_providers`
/// and writes via the active provider + `drive_writes_enabled` kill switch.
pub struct RoutedStorageProvider {
    active_provider: StorageProviderKind,
    drive_writes_enabled: AtomicBool,
    freeze_behavior: WriteFreezeBehavior,
    s3: Arc<dyn S3ObjectBackend>,
    drive: Option<Arc<GoogleDriveAdapter>>,
    registry: Arc<dyn StorageObjectRegistry>,
    quota: Arc<dyn StorageQuotaPort>,
}

impl std::fmt::Debug for RoutedStorageProvider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RoutedStorageProvider")
            .field("active_provider", &self.active_provider)
            .field(
                "drive_writes_enabled",
                &self.drive_writes_enabled.load(Ordering::Acquire),
            )
            .field("freeze_behavior", &self.freeze_behavior)
            .field("has_drive", &self.drive.is_some())
            .finish_non_exhaustive()
    }
}

impl RoutedStorageProvider {
    /// Builds a [`RoutedStorageProvider`] with the given backends, registry, and quota port.
    pub fn new(
        active_provider: StorageProviderKind,
        drive_writes_enabled: bool,
        freeze_behavior: WriteFreezeBehavior,
        s3: Arc<dyn S3ObjectBackend>,
        drive: Option<Arc<GoogleDriveAdapter>>,
        registry: Arc<dyn StorageObjectRegistry>,
        quota: Arc<dyn StorageQuotaPort>,
    ) -> Self {
        Self {
            active_provider,
            drive_writes_enabled: AtomicBool::new(drive_writes_enabled),
            freeze_behavior,
            s3,
            drive,
            registry,
            quota,
        }
    }

    /// Dynamically toggles whether new writes may go to Google Drive.
    ///
    /// Existing objects already registered under `GoogleDrive` remain 100% readable regardless
    /// of this flag.
    pub fn set_drive_writes_enabled(&self, enabled: bool) {
        self.drive_writes_enabled.store(enabled, Ordering::Release);
    }

    /// Returns a reference to the configured [`GoogleDriveAdapter`], if attached.
    pub fn drive_adapter(&self) -> Option<&Arc<GoogleDriveAdapter>> {
        self.drive.as_ref()
    }

    /// Returns a reference to the configured [`StorageObjectRegistry`].
    pub fn registry(&self) -> &Arc<dyn StorageObjectRegistry> {
        &self.registry
    }

    fn resolve_write_provider(
        &self,
        override_target: Option<StorageProviderKind>,
    ) -> Result<StorageProviderKind, StorageError> {
        let requested = override_target.unwrap_or(self.active_provider);
        if requested == StorageProviderKind::GoogleDrive && !self.drive_writes_enabled() {
            return match self.freeze_behavior {
                WriteFreezeBehavior::FallbackToS3 => Ok(StorageProviderKind::S3),
                WriteFreezeBehavior::RejectDriveWrites => Err(StorageError::DriveWritesDisabled),
            };
        }
        Ok(requested)
    }

    fn require_drive(&self) -> Result<&Arc<GoogleDriveAdapter>, StorageError> {
        self.drive.as_ref().ok_or_else(|| {
            StorageError::Configuration("google drive adapter is not configured".to_owned())
        })
    }

    async fn put_to_drive(
        &self,
        req: PutObjectRequest,
    ) -> Result<StoredObjectMetadata, StorageError> {
        let drive = self.require_drive()?;

        // Step 1: Verify Drive owner (ROX_DRIVE_EXPECTED_OWNER + permissionId) BEFORE touching
        // staging, quota, folders, or objects.
        let pool_state = drive.verify_owner_and_observe_pool().await?;
        self.quota.observe_physical_pool(&pool_state).await?;

        let plaintext_size = i64::try_from(req.bytes.len())
            .map_err(|_| StorageError::Crypto(CryptoError::SizeOverflow))?;
        let overhead = ENVELOPE_OVERHEAD_BYTES as i64;

        // Step 2: Reserve logical + physical quota once under `upload_id`.
        let reserved_quota = if plaintext_size > 0 {
            self.quota
                .reserve_upload(
                    req.owner,
                    req.upload_id,
                    plaintext_size,
                    overhead,
                    req.reservation_ttl,
                )
                .await?;
            true
        } else {
            false
        };

        // Step 3: Stage payload in isolated S3 prefix `_rox_tmp_staging/<upload_id>`.
        let staging_key = staging_object_key(req.upload_id);
        if let Err(err) = self
            .s3
            .put_object(&staging_key, "application/octet-stream", req.bytes.clone())
            .await
        {
            if reserved_quota {
                let _ = self.quota.release_upload(req.upload_id, overhead).await;
            }
            return Err(err);
        }

        // Step 4: Encrypt, resumable-upload to Drive, and verify ciphertext + plaintext SHA-256.
        let receipt = match drive
            .upload_encrypted_object(
                req.owner,
                req.upload_id,
                req.operation_id,
                &req.object_id,
                &req.version_id,
                &req.content_type,
                &staging_key,
                &req.bytes,
            )
            .await
        {
            Ok(receipt) => receipt,
            Err(err) => {
                if reserved_quota {
                    let _ = self.quota.release_upload(req.upload_id, overhead).await;
                }
                let _ = self.s3.delete_object(&staging_key).await;
                return Err(err);
            }
        };

        // Step 5: Persist registry pointer in `storage_object_providers`.
        if let Err(err) = self.registry.upsert(&receipt.record).await {
            let _ = drive.delete_permanently(req.owner, &receipt.record).await;
            if reserved_quota {
                let _ = self.quota.release_upload(req.upload_id, overhead).await;
            }
            let _ = self.s3.delete_object(&staging_key).await;
            return Err(err);
        }

        // Step 6: Commit quota reservation in `user_quota::storage_quota`.
        if reserved_quota
            && let Err(err) = self
                .quota
                .commit_upload(req.upload_id, plaintext_size, overhead, overhead)
                .await
        {
            let _ = self.registry.delete(&req.object_id, &req.version_id).await;
            let _ = drive.delete_permanently(req.owner, &receipt.record).await;
            let _ = self.quota.release_upload(req.upload_id, overhead).await;
            let _ = self.s3.delete_object(&staging_key).await;
            return Err(err.into());
        }

        // Step 7: Delete temporary staging object strictly AFTER confirmed commit.
        let _ = self.s3.delete_object(&staging_key).await;

        let ciphertext_size_bytes = receipt.record.ciphertext_size_bytes();
        Ok(StoredObjectMetadata {
            record: receipt.record,
            content_type: req.content_type,
            ciphertext_size_bytes,
            resumable_session: Some(receipt.session),
        })
    }

    async fn put_to_s3(&self, req: PutObjectRequest) -> Result<StoredObjectMetadata, StorageError> {
        let plaintext_size = i64::try_from(req.bytes.len())
            .map_err(|_| StorageError::Crypto(CryptoError::SizeOverflow))?;
        let reserved_quota = if plaintext_size > 0 {
            self.quota
                .reserve_upload(
                    req.owner,
                    req.upload_id,
                    plaintext_size,
                    0,
                    req.reservation_ttl,
                )
                .await?;
            true
        } else {
            false
        };

        let plaintext_sha256 = sha256_hex(&req.bytes);
        let key = default_s3_object_key(&req.object_id, &req.version_id);

        if let Err(err) = self.s3.put_object(&key, &req.content_type, req.bytes).await {
            if reserved_quota {
                let _ = self.quota.release_upload(req.upload_id, 0).await;
            }
            return Err(err);
        }

        let record = StorageObjectRecord {
            object_id: req.object_id.clone(),
            version_id: req.version_id.clone(),
            provider: StorageProviderKind::S3,
            external_file_id: Some(key.clone()),
            parent_folder_id: None,
            plaintext_sha256,
            ciphertext_sha256: None,
            key_id: None,
            size_bytes: plaintext_size,
            owner: req.owner,
            created_at: Utc::now(),
        };

        if let Err(err) = self.registry.upsert(&record).await {
            let _ = self.s3.delete_object(&key).await;
            if reserved_quota {
                let _ = self.quota.release_upload(req.upload_id, 0).await;
            }
            return Err(err);
        }

        if reserved_quota
            && let Err(err) = self
                .quota
                .commit_upload(req.upload_id, plaintext_size, 0, 0)
                .await
        {
            let _ = self.registry.delete(&req.object_id, &req.version_id).await;
            let _ = self.s3.delete_object(&key).await;
            let _ = self.quota.release_upload(req.upload_id, 0).await;
            return Err(err.into());
        }

        Ok(StoredObjectMetadata {
            record,
            content_type: req.content_type,
            ciphertext_size_bytes: plaintext_size,
            resumable_session: None,
        })
    }
}

#[async_trait::async_trait]
impl StorageProvider for RoutedStorageProvider {
    fn active_write_provider(&self) -> StorageProviderKind {
        self.active_provider
    }

    fn drive_writes_enabled(&self) -> bool {
        self.drive_writes_enabled.load(Ordering::Acquire)
    }

    async fn put_object(
        &self,
        request: PutObjectRequest,
    ) -> Result<StoredObjectMetadata, StorageError> {
        match self.resolve_write_provider(request.target_provider)? {
            StorageProviderKind::GoogleDrive => self.put_to_drive(request).await,
            StorageProviderKind::S3 => self.put_to_s3(request).await,
        }
    }

    async fn get_object(&self, request: GetObjectRequest) -> Result<RetrievedObject, StorageError> {
        if let Some(record) = self
            .registry
            .get(&request.object_id, &request.version_id)
            .await?
        {
            if record.owner != request.owner {
                return Err(StorageError::Forbidden {
                    owner: request.owner,
                    object_id: request.object_id,
                });
            }

            return match record.provider {
                StorageProviderKind::GoogleDrive => {
                    let drive = self.require_drive()?;
                    let (bytes, meta) = drive
                        .download_and_decrypt(request.owner, &record, request.include_trashed)
                        .await?;
                    let content_type = meta
                        .app_properties
                        .get("rox_content_type")
                        .cloned()
                        .unwrap_or_else(|| "application/octet-stream".to_owned());
                    Ok(RetrievedObject {
                        object_id: record.object_id,
                        version_id: record.version_id,
                        provider: StorageProviderKind::GoogleDrive,
                        content_type,
                        plaintext_sha256: record.plaintext_sha256,
                        ciphertext_sha256: record.ciphertext_sha256,
                        bytes,
                        legacy_fallback: false,
                    })
                }
                StorageProviderKind::S3 => {
                    let key = record.external_file_id.clone().unwrap_or_else(|| {
                        default_s3_object_key(&record.object_id, &record.version_id)
                    });
                    let stored =
                        self.s3
                            .get_object(&key)
                            .await?
                            .ok_or_else(|| StorageError::NotFound {
                                object_id: request.object_id.clone(),
                                version_id: request.version_id.clone(),
                            })?;
                    if stored.trashed && !request.include_trashed {
                        return Err(StorageError::Trashed {
                            object_id: request.object_id,
                            version_id: request.version_id,
                        });
                    }
                    verify_sha256_hex(
                        &stored.bytes,
                        &record.plaintext_sha256,
                        DigestKind::Plaintext,
                    )?;
                    Ok(RetrievedObject {
                        object_id: record.object_id,
                        version_id: record.version_id,
                        provider: StorageProviderKind::S3,
                        content_type: stored.content_type,
                        plaintext_sha256: record.plaintext_sha256,
                        ciphertext_sha256: None,
                        bytes: stored.bytes,
                        legacy_fallback: false,
                    })
                }
            };
        }

        // Legacy S3 fallback: no row in `storage_object_providers` -> read via legacy S3 key.
        let legacy_key = request
            .legacy_s3_key
            .unwrap_or_else(|| default_s3_object_key(&request.object_id, &request.version_id));
        let stored =
            self.s3
                .get_object(&legacy_key)
                .await?
                .ok_or_else(|| StorageError::NotFound {
                    object_id: request.object_id.clone(),
                    version_id: request.version_id.clone(),
                })?;
        if stored.trashed && !request.include_trashed {
            return Err(StorageError::Trashed {
                object_id: request.object_id,
                version_id: request.version_id,
            });
        }
        let digest = sha256_hex(&stored.bytes);
        Ok(RetrievedObject {
            object_id: request.object_id,
            version_id: request.version_id,
            provider: StorageProviderKind::S3,
            content_type: stored.content_type,
            plaintext_sha256: digest,
            ciphertext_sha256: None,
            bytes: stored.bytes,
            legacy_fallback: true,
        })
    }

    async fn head_object(&self, request: HeadObjectRequest) -> Result<ObjectHead, StorageError> {
        if let Some(record) = self
            .registry
            .get(&request.object_id, &request.version_id)
            .await?
        {
            if record.owner != request.owner {
                return Err(StorageError::Forbidden {
                    owner: request.owner,
                    object_id: request.object_id,
                });
            }

            return match record.provider {
                StorageProviderKind::GoogleDrive => {
                    let drive = self.require_drive()?;
                    let meta = drive.head_record(request.owner, &record).await?;
                    let content_type = meta
                        .app_properties
                        .get("rox_content_type")
                        .cloned()
                        .unwrap_or_else(|| "application/octet-stream".to_owned());
                    let ciphertext_size_bytes =
                        meta.size.unwrap_or_else(|| record.ciphertext_size_bytes());
                    Ok(ObjectHead {
                        object_id: record.object_id,
                        version_id: record.version_id,
                        provider: StorageProviderKind::GoogleDrive,
                        external_file_id: record.external_file_id,
                        content_type,
                        size_bytes: record.size_bytes,
                        ciphertext_size_bytes,
                        plaintext_sha256: Some(record.plaintext_sha256),
                        ciphertext_sha256: record.ciphertext_sha256,
                        trashed: meta.trashed,
                        legacy_fallback: false,
                    })
                }
                StorageProviderKind::S3 => {
                    let key = record.external_file_id.clone().unwrap_or_else(|| {
                        default_s3_object_key(&record.object_id, &record.version_id)
                    });
                    let head =
                        self.s3
                            .head_object(&key)
                            .await?
                            .ok_or_else(|| StorageError::NotFound {
                                object_id: request.object_id.clone(),
                                version_id: request.version_id.clone(),
                            })?;
                    Ok(ObjectHead {
                        object_id: record.object_id,
                        version_id: record.version_id,
                        provider: StorageProviderKind::S3,
                        external_file_id: Some(key),
                        content_type: head.content_type,
                        size_bytes: record.size_bytes,
                        ciphertext_size_bytes: record.size_bytes,
                        plaintext_sha256: Some(record.plaintext_sha256),
                        ciphertext_sha256: None,
                        trashed: head.trashed,
                        legacy_fallback: false,
                    })
                }
            };
        }

        let legacy_key = request
            .legacy_s3_key
            .unwrap_or_else(|| default_s3_object_key(&request.object_id, &request.version_id));
        let head =
            self.s3
                .head_object(&legacy_key)
                .await?
                .ok_or_else(|| StorageError::NotFound {
                    object_id: request.object_id.clone(),
                    version_id: request.version_id.clone(),
                })?;
        Ok(ObjectHead {
            object_id: request.object_id,
            version_id: request.version_id,
            provider: StorageProviderKind::S3,
            external_file_id: Some(legacy_key),
            content_type: head.content_type,
            size_bytes: head.size_bytes,
            ciphertext_size_bytes: head.size_bytes,
            plaintext_sha256: None,
            ciphertext_sha256: None,
            trashed: head.trashed,
            legacy_fallback: true,
        })
    }

    async fn get_range(&self, request: GetRangeRequest) -> Result<Vec<u8>, StorageError> {
        if request.start > request.end_inclusive {
            return Err(StorageError::InvalidRange {
                start: request.start,
                end_inclusive: request.end_inclusive,
            });
        }

        if let Some(record) = self
            .registry
            .get(&request.object_id, &request.version_id)
            .await?
        {
            if record.owner != request.owner {
                return Err(StorageError::Forbidden {
                    owner: request.owner,
                    object_id: request.object_id,
                });
            }

            return match record.provider {
                StorageProviderKind::GoogleDrive => {
                    // Authenticate the entire AES-256-GCM envelope and dual SHA-256 digests
                    // before serving any byte range so tampered bytes can never be returned.
                    let drive = self.require_drive()?;
                    let (plaintext, _) = drive
                        .download_and_decrypt(request.owner, &record, false)
                        .await?;
                    slice_inclusive_range(&plaintext, request.start, request.end_inclusive)
                }
                StorageProviderKind::S3 => {
                    let key = record.external_file_id.clone().unwrap_or_else(|| {
                        default_s3_object_key(&record.object_id, &record.version_id)
                    });
                    let head =
                        self.s3
                            .head_object(&key)
                            .await?
                            .ok_or_else(|| StorageError::NotFound {
                                object_id: request.object_id.clone(),
                                version_id: request.version_id.clone(),
                            })?;
                    if head.trashed {
                        return Err(StorageError::Trashed {
                            object_id: request.object_id,
                            version_id: request.version_id,
                        });
                    }
                    self.s3
                        .get_range(&key, request.start, request.end_inclusive)
                        .await?
                        .ok_or_else(|| StorageError::NotFound {
                            object_id: request.object_id,
                            version_id: request.version_id,
                        })
                }
            };
        }

        let legacy_key = request
            .legacy_s3_key
            .unwrap_or_else(|| default_s3_object_key(&request.object_id, &request.version_id));
        let head =
            self.s3
                .head_object(&legacy_key)
                .await?
                .ok_or_else(|| StorageError::NotFound {
                    object_id: request.object_id.clone(),
                    version_id: request.version_id.clone(),
                })?;
        if head.trashed {
            return Err(StorageError::Trashed {
                object_id: request.object_id,
                version_id: request.version_id,
            });
        }
        self.s3
            .get_range(&legacy_key, request.start, request.end_inclusive)
            .await?
            .ok_or_else(|| StorageError::NotFound {
                object_id: request.object_id,
                version_id: request.version_id,
            })
    }

    async fn copy_object(
        &self,
        request: CopyObjectRequest,
    ) -> Result<StoredObjectMetadata, StorageError> {
        let source = self
            .get_object(GetObjectRequest {
                owner: request.source_owner,
                object_id: request.source_object_id,
                version_id: request.source_version_id,
                legacy_s3_key: request.source_legacy_s3_key,
                include_trashed: false,
            })
            .await?;

        self.put_object(PutObjectRequest {
            upload_id: request.upload_id,
            operation_id: request.operation_id,
            owner: request.destination_owner,
            object_id: request.destination_object_id,
            version_id: request.destination_version_id,
            content_type: source.content_type,
            bytes: source.bytes,
            reservation_ttl: Duration::seconds(DEFAULT_UPLOAD_RESERVATION_TTL_SECS),
            target_provider: None,
        })
        .await
    }

    async fn trash_object(&self, request: TrashObjectRequest) -> Result<TrashState, StorageError> {
        let record = self
            .registry
            .get(&request.object_id, &request.version_id)
            .await?
            .ok_or_else(|| StorageError::NotFound {
                object_id: request.object_id.clone(),
                version_id: request.version_id.clone(),
            })?;
        if record.owner != request.owner {
            return Err(StorageError::Forbidden {
                owner: request.owner,
                object_id: request.object_id,
            });
        }

        match record.provider {
            StorageProviderKind::GoogleDrive => {
                let drive = self.require_drive()?;
                let _ = drive.set_trashed(request.owner, &record, true).await?;
            }
            StorageProviderKind::S3 => {
                let key = record.external_file_id.clone().unwrap_or_else(|| {
                    default_s3_object_key(&record.object_id, &record.version_id)
                });
                if !self.s3.set_trashed(&key, true).await? {
                    return Err(StorageError::NotFound {
                        object_id: request.object_id,
                        version_id: request.version_id,
                    });
                }
            }
        }

        Ok(TrashState {
            object_id: record.object_id,
            version_id: record.version_id,
            provider: record.provider,
            trashed: true,
        })
    }

    async fn restore_object(
        &self,
        request: RestoreObjectRequest,
    ) -> Result<TrashState, StorageError> {
        let record = self
            .registry
            .get(&request.object_id, &request.version_id)
            .await?
            .ok_or_else(|| StorageError::NotFound {
                object_id: request.object_id.clone(),
                version_id: request.version_id.clone(),
            })?;
        if record.owner != request.owner {
            return Err(StorageError::Forbidden {
                owner: request.owner,
                object_id: request.object_id,
            });
        }

        match record.provider {
            StorageProviderKind::GoogleDrive => {
                let drive = self.require_drive()?;
                let _ = drive.set_trashed(request.owner, &record, false).await?;
            }
            StorageProviderKind::S3 => {
                let key = record.external_file_id.clone().unwrap_or_else(|| {
                    default_s3_object_key(&record.object_id, &record.version_id)
                });
                if !self.s3.set_trashed(&key, false).await? {
                    return Err(StorageError::NotFound {
                        object_id: request.object_id,
                        version_id: request.version_id,
                    });
                }
            }
        }

        Ok(TrashState {
            object_id: record.object_id,
            version_id: record.version_id,
            provider: record.provider,
            trashed: false,
        })
    }

    async fn purge_object(
        &self,
        request: PurgeObjectRequest,
    ) -> Result<PurgeReceipt, StorageError> {
        let record = self
            .registry
            .get(&request.object_id, &request.version_id)
            .await?
            .ok_or_else(|| StorageError::NotFound {
                object_id: request.object_id.clone(),
                version_id: request.version_id.clone(),
            })?;
        if record.owner != request.owner {
            return Err(StorageError::Forbidden {
                owner: request.owner,
                object_id: request.object_id,
            });
        }

        match record.provider {
            StorageProviderKind::GoogleDrive => {
                let drive = self.require_drive()?;
                drive.delete_permanently(request.owner, &record).await?;
            }
            StorageProviderKind::S3 => {
                let key = record.external_file_id.clone().unwrap_or_else(|| {
                    default_s3_object_key(&record.object_id, &record.version_id)
                });
                self.s3.delete_object(&key).await?;
            }
        }

        let _ = self
            .registry
            .delete(&record.object_id, &record.version_id)
            .await?;

        let overhead = record.encryption_overhead_bytes();
        if record.size_bytes > 0 {
            let _ = self
                .quota
                .delete_object_with_overhead(record.owner, record.size_bytes, overhead)
                .await?;
        }

        Ok(PurgeReceipt {
            object_id: record.object_id,
            version_id: record.version_id,
            provider: record.provider,
            freed_logical_bytes: record.size_bytes,
            freed_overhead_bytes: overhead,
        })
    }

    async fn migrate_object_s3_to_drive_verified(
        &self,
        request: MigrateObjectRequest,
    ) -> Result<MigrationReceipt, StorageError> {
        if !self.drive_writes_enabled() {
            return Err(StorageError::DriveWritesDisabled);
        }
        let drive = self.require_drive()?;

        let existing_record = self
            .registry
            .get(&request.object_id, &request.version_id)
            .await?;
        if let Some(ref existing) = existing_record {
            if existing.owner != request.owner {
                return Err(StorageError::Forbidden {
                    owner: request.owner,
                    object_id: request.object_id,
                });
            }
            if existing.provider == StorageProviderKind::GoogleDrive {
                return Ok(MigrationReceipt {
                    from_provider: StorageProviderKind::GoogleDrive,
                    to_provider: StorageProviderKind::GoogleDrive,
                    record: existing.clone(),
                    source_deleted: false,
                });
            }
        }

        let source_s3_key = existing_record
            .as_ref()
            .and_then(|r| r.external_file_id.clone())
            .or(request.legacy_s3_key.clone())
            .unwrap_or_else(|| default_s3_object_key(&request.object_id, &request.version_id));

        let stored =
            self.s3
                .get_object(&source_s3_key)
                .await?
                .ok_or_else(|| StorageError::NotFound {
                    object_id: request.object_id.clone(),
                    version_id: request.version_id.clone(),
                })?;
        if let Some(ref existing) = existing_record {
            verify_sha256_hex(
                &stored.bytes,
                &existing.plaintext_sha256,
                DigestKind::Plaintext,
            )?;
        }

        // Verify Drive owner and pool before touching Drive or staging.
        let pool_state = drive.verify_owner_and_observe_pool().await?;
        self.quota.observe_physical_pool(&pool_state).await?;

        let plaintext_size = i64::try_from(stored.bytes.len())
            .map_err(|_| StorageError::Crypto(CryptoError::SizeOverflow))?;
        let overhead = ENVELOPE_OVERHEAD_BYTES as i64;
        let book_legacy_quota =
            existing_record.is_none() && request.charge_quota_if_legacy && plaintext_size > 0;

        if book_legacy_quota {
            self.quota
                .reserve_upload(
                    request.owner,
                    request.upload_id,
                    plaintext_size,
                    overhead,
                    Duration::seconds(DEFAULT_UPLOAD_RESERVATION_TTL_SECS),
                )
                .await?;
        }

        let staging_key = staging_object_key(request.upload_id);
        if let Err(err) = self
            .s3
            .put_object(
                &staging_key,
                "application/octet-stream",
                stored.bytes.clone(),
            )
            .await
        {
            if book_legacy_quota {
                let _ = self.quota.release_upload(request.upload_id, overhead).await;
            }
            return Err(err);
        }

        let receipt = match drive
            .upload_encrypted_object(
                request.owner,
                request.upload_id,
                request.operation_id,
                &request.object_id,
                &request.version_id,
                &stored.content_type,
                &staging_key,
                &stored.bytes,
            )
            .await
        {
            Ok(receipt) => receipt,
            Err(err) => {
                // Original S3 object remains untouched on any Drive failure or SHA-256 mismatch.
                if book_legacy_quota {
                    let _ = self.quota.release_upload(request.upload_id, overhead).await;
                }
                let _ = self.s3.delete_object(&staging_key).await;
                return Err(err);
            }
        };

        // Atomically switch registry pointer only after full Drive readback + SHA-256 verification.
        if let Err(err) = self.registry.upsert(&receipt.record).await {
            let _ = drive
                .delete_permanently(request.owner, &receipt.record)
                .await;
            if book_legacy_quota {
                let _ = self.quota.release_upload(request.upload_id, overhead).await;
            }
            let _ = self.s3.delete_object(&staging_key).await;
            return Err(err);
        }

        if book_legacy_quota
            && let Err(err) = self
                .quota
                .commit_upload(request.upload_id, plaintext_size, overhead, overhead)
                .await
        {
            if let Some(prev) = existing_record {
                let _ = self.registry.upsert(&prev).await;
            } else {
                let _ = self
                    .registry
                    .delete(&request.object_id, &request.version_id)
                    .await;
            }
            let _ = drive
                .delete_permanently(request.owner, &receipt.record)
                .await;
            let _ = self.quota.release_upload(request.upload_id, overhead).await;
            let _ = self.s3.delete_object(&staging_key).await;
            return Err(err.into());
        }

        let _ = self.s3.delete_object(&staging_key).await;

        let source_deleted = if request.delete_source_after_verify {
            self.s3.delete_object(&source_s3_key).await?;
            true
        } else {
            false
        };

        Ok(MigrationReceipt {
            from_provider: StorageProviderKind::S3,
            to_provider: StorageProviderKind::GoogleDrive,
            record: receipt.record,
            source_deleted,
        })
    }

    async fn migrate_object_drive_to_s3_verified(
        &self,
        request: MigrateObjectRequest,
    ) -> Result<MigrationReceipt, StorageError> {
        let drive = self.require_drive()?;
        let existing = self
            .registry
            .get(&request.object_id, &request.version_id)
            .await?
            .ok_or_else(|| StorageError::NotFound {
                object_id: request.object_id.clone(),
                version_id: request.version_id.clone(),
            })?;
        if existing.owner != request.owner {
            return Err(StorageError::Forbidden {
                owner: request.owner,
                object_id: request.object_id,
            });
        }
        if existing.provider == StorageProviderKind::S3 {
            return Ok(MigrationReceipt {
                from_provider: StorageProviderKind::S3,
                to_provider: StorageProviderKind::S3,
                record: existing,
                source_deleted: false,
            });
        }

        let (plaintext, meta) = drive
            .download_and_decrypt(request.owner, &existing, false)
            .await?;
        let content_type = meta
            .app_properties
            .get("rox_content_type")
            .cloned()
            .unwrap_or_else(|| "application/octet-stream".to_owned());

        let dest_s3_key = default_s3_object_key(&request.object_id, &request.version_id);
        self.s3
            .put_object(&dest_s3_key, &content_type, plaintext)
            .await?;

        // Read back and verify S3 payload SHA-256 before switching registry pointer.
        let readback = self.s3.get_object(&dest_s3_key).await?.ok_or_else(|| {
            StorageError::S3(format!(
                "s3 readback missing after write for `{dest_s3_key}`"
            ))
        })?;
        verify_sha256_hex(
            &readback.bytes,
            &existing.plaintext_sha256,
            DigestKind::Plaintext,
        )?;

        let new_record = StorageObjectRecord {
            object_id: existing.object_id.clone(),
            version_id: existing.version_id.clone(),
            provider: StorageProviderKind::S3,
            external_file_id: Some(dest_s3_key),
            parent_folder_id: None,
            plaintext_sha256: existing.plaintext_sha256.clone(),
            ciphertext_sha256: None,
            key_id: None,
            size_bytes: existing.size_bytes,
            owner: existing.owner,
            created_at: Utc::now(),
        };
        self.registry.upsert(&new_record).await?;

        let source_deleted = if request.delete_source_after_verify {
            drive.delete_permanently(request.owner, &existing).await?;
            true
        } else {
            false
        };

        Ok(MigrationReceipt {
            from_provider: StorageProviderKind::GoogleDrive,
            to_provider: StorageProviderKind::S3,
            record: new_record,
            source_deleted,
        })
    }
}

/// Deterministic S3 object key used for registered S3 objects.
pub fn default_s3_object_key(object_id: &str, version_id: &str) -> String {
    format!("objects/{object_id}/{version_id}")
}

fn slice_inclusive_range(
    bytes: &[u8],
    start: u64,
    end_inclusive: u64,
) -> Result<Vec<u8>, StorageError> {
    if bytes.is_empty() || start > end_inclusive {
        return Err(StorageError::InvalidRange {
            start,
            end_inclusive,
        });
    }
    let start_idx = usize::try_from(start).map_err(|_| StorageError::InvalidRange {
        start,
        end_inclusive,
    })?;
    if start_idx >= bytes.len() {
        return Err(StorageError::InvalidRange {
            start,
            end_inclusive,
        });
    }
    let end_idx = usize::try_from(end_inclusive)
        .unwrap_or(usize::MAX)
        .min(bytes.len() - 1);
    Ok(bytes[start_idx..=end_idx].to_vec())
}
