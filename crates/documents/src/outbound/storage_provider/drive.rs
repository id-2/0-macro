//! Server-side Google Drive storage adapter (`drive.file`), owner verification,
//! resumable chunked uploads, error classification, and HTTP / in-memory transports (RX-10).

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::{Arc, Mutex, RwLock};

use chrono::{DateTime, Duration as ChronoDuration, Utc};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use user_quota::storage_quota::{
    DEFAULT_PHYSICAL_POOL_ID, DEFAULT_PHYSICAL_POOL_MAX_AGE_SECS, PhysicalPoolState, StorageOwner,
    StorageOwnerKind,
};
use uuid::Uuid;
use zeroize::Zeroizing;

use super::StorageError;
use super::crypto::EnvelopeCipher;
use super::registry::{StorageObjectRecord, StorageObjectRegistry, StorageProviderKind};

/// Environment variable holding the expected Google Drive owner email address.
///
/// Never hardcode real personal emails in code, tests, or documentation.
pub const ROX_DRIVE_EXPECTED_OWNER_ENV: &str = "ROX_DRIVE_EXPECTED_OWNER";

/// Environment variable holding the pinned Google Drive `about.user.permissionId`.
pub const ROX_DRIVE_EXPECTED_OWNER_PERMISSION_ID_ENV: &str =
    "ROX_DRIVE_EXPECTED_OWNER_PERMISSION_ID";

/// Google Drive folder MIME type.
pub const GOOGLE_DRIVE_FOLDER_MIME: &str = "application/vnd.google-apps.folder";

/// Default Google Drive API v3 base URL.
pub const DEFAULT_DRIVE_API_BASE_URL: &str = "https://www.googleapis.com/drive/v3";

/// Default Google Drive resumable upload base URL.
pub const DEFAULT_DRIVE_UPLOAD_BASE_URL: &str = "https://www.googleapis.com/upload/drive/v3";

/// Default Google OAuth2 token endpoint used for automatic refresh-token renewal.
pub const DEFAULT_GOOGLE_OAUTH_TOKEN_URL: &str = "https://oauth2.googleapis.com/token";

/// Default resumable chunk size (256 KiB, Google Drive's required upload granularity).
pub const DEFAULT_RESUMABLE_CHUNK_SIZE_BYTES: usize = 256 * 1024;

/// Default retry limit for transient resumable upload failures (`429`, `5xx`, disconnects).
pub const DEFAULT_MAX_UPLOAD_RETRIES: usize = 5;

/// Policy governing server-side Google Drive owner verification, folder scoping, and uploads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DriveOwnerPolicy {
    /// Expected Drive owner email address (always loaded from [`ROX_DRIVE_EXPECTED_OWNER_ENV`]).
    pub expected_owner_email: String,
    /// Pinned `about.user.permissionId` that must match before any write or folder creation.
    pub expected_owner_permission_id: String,
    /// Environment segment placed under `Rox/<env>/(users|teams)/<uuid>`.
    pub env_name: String,
    /// Target `physical_pool_state.pool_id` updated from `about.storageQuota`.
    pub pool_id: String,
    /// Safety buffer preserved when reporting observed physical pool usage.
    pub safety_margin_bytes: i64,
    /// Maximum chunk size sent per resumable upload request.
    pub chunk_size_bytes: usize,
    /// Maximum retry attempts for transient `429` / `5xx` / disconnect errors during resumable upload.
    pub max_upload_retries: usize,
}

impl DriveOwnerPolicy {
    /// Creates a policy with explicit expected owner identity and environment segment.
    pub fn new(
        expected_owner_email: impl Into<String>,
        expected_owner_permission_id: impl Into<String>,
        env_name: impl Into<String>,
    ) -> Self {
        Self {
            expected_owner_email: expected_owner_email.into(),
            expected_owner_permission_id: expected_owner_permission_id.into(),
            env_name: env_name.into(),
            pool_id: DEFAULT_PHYSICAL_POOL_ID.to_owned(),
            safety_margin_bytes: 0,
            chunk_size_bytes: DEFAULT_RESUMABLE_CHUNK_SIZE_BYTES,
            max_upload_retries: DEFAULT_MAX_UPLOAD_RETRIES,
        }
    }

    /// Loads expected owner email and pinned `permissionId` from process environment / `APP_SECRETS_JSON`.
    pub fn from_env(env_name: impl Into<String>) -> Result<Self, StorageError> {
        let expected_owner_email = macro_env_var::read_env_var(ROX_DRIVE_EXPECTED_OWNER_ENV)
            .map_err(|_| {
                StorageError::Configuration(format!("missing {ROX_DRIVE_EXPECTED_OWNER_ENV}"))
            })?;
        let expected_owner_permission_id = macro_env_var::read_env_var(
            ROX_DRIVE_EXPECTED_OWNER_PERMISSION_ID_ENV,
        )
        .map_err(|_| {
            StorageError::Configuration(format!(
                "missing {ROX_DRIVE_EXPECTED_OWNER_PERMISSION_ID_ENV}"
            ))
        })?;
        Ok(Self::new(
            expected_owner_email,
            expected_owner_permission_id,
            env_name,
        ))
    }

    /// Overrides the physical pool ID and safety margin.
    pub fn with_pool(mut self, pool_id: impl Into<String>, safety_margin_bytes: i64) -> Self {
        self.pool_id = pool_id.into();
        self.safety_margin_bytes = safety_margin_bytes.max(0);
        self
    }

    /// Overrides the resumable upload chunk size (useful for deterministic chunked tests).
    pub fn with_chunk_size(mut self, chunk_size_bytes: usize) -> Self {
        self.chunk_size_bytes = chunk_size_bytes.max(1);
        self
    }

    /// Overrides the maximum transient retry count.
    pub fn with_max_retries(mut self, max_upload_retries: usize) -> Self {
        self.max_upload_retries = max_upload_retries;
        self
    }
}

/// Authenticated Google Drive user returned by `about.get`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DriveAboutUser {
    /// Owner email reported by Google Drive.
    #[serde(rename = "emailAddress")]
    pub email_address: String,
    /// Stable Drive permission ID reported by Google Drive.
    #[serde(rename = "permissionId")]
    pub permission_id: String,
}

/// Storage quota telemetry returned by Google Drive `about.get`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DriveAboutStorageQuota {
    /// Total Drive quota limit in bytes (`None` if unlimited or omitted).
    #[serde(default, deserialize_with = "deserialize_opt_i64")]
    pub limit: Option<i64>,
    /// Total Drive usage in bytes across Drive, Trash, and linked Google services.
    #[serde(default, deserialize_with = "deserialize_opt_i64")]
    pub usage: Option<i64>,
    /// Bytes occupied by live Drive files.
    #[serde(
        default,
        rename = "usageInDrive",
        deserialize_with = "deserialize_opt_i64"
    )]
    pub usage_in_drive: Option<i64>,
    /// Bytes occupied by files currently sitting in Drive Trash.
    #[serde(
        default,
        rename = "usageInDriveTrash",
        deserialize_with = "deserialize_opt_i64"
    )]
    pub usage_in_drive_trash: Option<i64>,
}

/// Combined response of Google Drive `about.get?fields=user(...),storageQuota(...)`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DriveAboutInfo {
    /// Authenticated Drive owner identity.
    pub user: DriveAboutUser,
    /// Observed Drive storage capacity and usage.
    #[serde(rename = "storageQuota")]
    pub storage_quota: DriveAboutStorageQuota,
}

/// Metadata describing a Google Drive folder node.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DriveFolderInfo {
    /// Google Drive folder ID.
    pub id: String,
    /// Folder name.
    pub name: String,
    /// Parent folder IDs (`empty` for root-level folders).
    #[serde(default)]
    pub parents: Vec<String>,
    /// Whether the folder is in Drive Trash.
    #[serde(default)]
    pub trashed: bool,
    /// Application-private metadata properties (`rox_operation_id`, owner binding).
    #[serde(default, rename = "appProperties")]
    pub app_properties: BTreeMap<String, String>,
}

/// Metadata describing a Google Drive file object.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DriveFileMetadata {
    /// Google Drive `fileId`.
    pub id: String,
    /// Opaque encrypted object name stored inside the owner's Drive folder.
    pub name: String,
    /// Parent folder IDs.
    #[serde(default)]
    pub parents: Vec<String>,
    /// Stored ciphertext byte length reported by Drive.
    #[serde(default, deserialize_with = "deserialize_opt_i64")]
    pub size: Option<i64>,
    /// Whether the file is currently in Drive Trash.
    #[serde(default)]
    pub trashed: bool,
    /// Application-private metadata properties (`rox_owner_kind`, `rox_owner_id`, `rox_operation_id`).
    #[serde(default, rename = "appProperties")]
    pub app_properties: BTreeMap<String, String>,
}

/// Request sent to initiate a Google Drive resumable upload session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InitiateResumableUploadRequest {
    /// Opaque object filename within `parent_folder_id`.
    pub file_name: String,
    /// Destination Drive folder ID (`Rox/<env>/(users|teams)/<uuid>`).
    pub parent_folder_id: String,
    /// Content type of the encrypted Drive blob (`application/octet-stream`).
    pub content_type: String,
    /// Total ciphertext byte length.
    pub total_size: u64,
    /// Application-private metadata properties attached to the created Drive file.
    pub app_properties: BTreeMap<String, String>,
}

/// Outcome of sending one chunk in a Google Drive resumable upload session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ResumableChunkOutcome {
    /// Google Drive returned `308 Resume Incomplete` confirming bytes through `confirmed_end_inclusive`.
    Incomplete {
        /// Last contiguous byte index accepted by Drive (0-based inclusive).
        confirmed_end_inclusive: u64,
    },
    /// Google Drive returned `200`/`201` with the finalized file metadata.
    Completed(DriveFileMetadata),
}

/// Persisted / in-flight state of a resumable Google Drive upload tied to one quota `upload_id`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResumableUploadSession {
    /// Quota reservation identifier — resuming never allocates a second `upload_id`.
    pub upload_id: Uuid,
    /// Deterministic idempotency marker attached to Drive folders and files.
    pub operation_id: Uuid,
    /// Logical Rox object ID.
    pub object_id: String,
    /// Immutable Rox object version ID.
    pub version_id: String,
    /// Storage owner (`account` or `team` + UUID).
    pub owner: StorageOwner,
    /// Verified Drive folder ID under `Rox/<env>/(users|teams)/<uuid>`.
    pub parent_folder_id: String,
    /// Google Drive resumable session URI (`Location` header).
    pub upload_uri: String,
    /// Total encrypted envelope length in bytes.
    pub total_ciphertext_bytes: u64,
    /// Next unconfirmed byte offset to transmit.
    pub uploaded_offset: u64,
    /// Chunk granularity used during transmission.
    pub chunk_size_bytes: usize,
    /// Plaintext byte length accounted against logical owner quota.
    pub plaintext_size_bytes: i64,
    /// Expected plaintext SHA-256 hex digest.
    pub plaintext_sha256: String,
    /// Expected ciphertext SHA-256 hex digest.
    pub ciphertext_sha256: String,
    /// Server-side owner KEK identifier.
    pub key_id: String,
    /// Isolated S3 staging key (`_rox_tmp_staging/<upload_id>`).
    pub staging_key: String,
    /// Number of transient recovery retries performed on this session.
    pub retry_count: usize,
}

/// Fine-grained classification of Google Drive API errors.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DriveErrorKind {
    /// HTTP `401 Unauthorized` (OAuth token revoked or expired) — fail-closed, never retry blindly.
    AuthRevoked,
    /// HTTP `403` with `storageQuotaExceeded` / `quotaExceeded`.
    QuotaExceeded,
    /// HTTP `403` due to missing OAuth scope or folder/file permission denial.
    PermissionDenied,
    /// HTTP `429` (or `403` rate limit reason) with optional `Retry-After` seconds.
    RateLimited {
        /// Delay requested by Google Drive's `Retry-After` header, if present.
        retry_after_secs: Option<u64>,
    },
    /// HTTP `5xx` transient upstream failure.
    TransientServerError {
        /// HTTP status code (`500..=599`).
        status: u16,
    },
    /// Mid-transfer socket drop / timeout requiring resumable offset probe.
    Disconnected,
    /// HTTP `404 Not Found`.
    NotFound,
    /// Non-retryable `4xx` request error.
    BadRequest {
        /// HTTP status code.
        status: u16,
    },
}

/// Classified error returned by a [`DriveTransport`].
#[derive(Clone, Debug, Error, PartialEq, Eq)]
#[error("google drive api error ({kind:?}): {message}")]
pub struct DriveApiError {
    /// Structured error classification driving fail-closed vs resumable retry behavior.
    pub kind: DriveErrorKind,
    /// Safe diagnostic message (must never contain OAuth tokens or personal emails).
    pub message: String,
}

impl DriveApiError {
    /// Constructs a classified [`DriveApiError`].
    pub fn new(kind: DriveErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }

    /// Returns `true` only for transient failures safe to resume via `Content-Range` offset probe.
    pub fn is_retryable(&self) -> bool {
        matches!(
            self.kind,
            DriveErrorKind::RateLimited { .. }
                | DriveErrorKind::TransientServerError { .. }
                | DriveErrorKind::Disconnected
        )
    }

    /// Classifies an HTTP status code, optional `Retry-After` header, and Google Drive JSON error body.
    pub fn classify_http(status: u16, retry_after_secs: Option<u64>, body: &str) -> Self {
        let reason = extract_google_error_reason(body);
        let kind = match status {
            401 => DriveErrorKind::AuthRevoked,
            403 => match reason.as_deref() {
                Some("storageQuotaExceeded" | "quotaExceeded") => DriveErrorKind::QuotaExceeded,
                Some("userRateLimitExceeded" | "rateLimitExceeded") => {
                    DriveErrorKind::RateLimited { retry_after_secs }
                }
                _ => DriveErrorKind::PermissionDenied,
            },
            404 => DriveErrorKind::NotFound,
            429 => DriveErrorKind::RateLimited { retry_after_secs },
            500..=599 => DriveErrorKind::TransientServerError { status },
            _ => DriveErrorKind::BadRequest { status },
        };
        let detail = reason.unwrap_or_else(|| format!("http {status}"));
        Self::new(kind, detail)
    }
}

/// Validates and computes the deterministic 4-segment folder path for `owner`.
///
/// Format:
/// - Personal account: `Rox/<env>/users/<account_uuid>`
/// - Team: `Rox/<env>/teams/<team_uuid>`
///
/// Rejects empty environment names, path traversal tokens, and `macro|email` patterns.
pub fn owner_folder_segments(
    env_name: &str,
    owner: StorageOwner,
) -> Result<[String; 4], StorageError> {
    let trimmed = env_name.trim();
    if trimmed.is_empty()
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains("..")
        || trimmed.contains('@')
        || trimmed.contains('|')
        || !trimmed
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
    {
        return Err(StorageError::Configuration(format!(
            "invalid drive environment segment `{env_name}`"
        )));
    }

    let bucket_dir = match owner.kind {
        StorageOwnerKind::Account => "users",
        StorageOwnerKind::Team => "teams",
    };

    Ok([
        "Rox".to_owned(),
        trimmed.to_owned(),
        bucket_dir.to_owned(),
        owner.id.to_string(),
    ])
}

/// Verifies `about.get` user email (case-insensitive) and pinned `permissionId` against policy.
///
/// Fails closed with [`StorageError::OwnerMismatch`] if either field is missing or does not match.
pub fn verify_drive_owner(
    policy: &DriveOwnerPolicy,
    about: &DriveAboutInfo,
) -> Result<(), StorageError> {
    let expected_email = policy.expected_owner_email.trim().to_ascii_lowercase();
    let expected_perm = policy.expected_owner_permission_id.trim();
    if expected_email.is_empty() || expected_perm.is_empty() {
        return Err(StorageError::Configuration(
            "expected drive owner email and permission_id must be non-empty".to_owned(),
        ));
    }

    let actual_email = about.user.email_address.trim().to_ascii_lowercase();
    let actual_perm = about.user.permission_id.trim();
    if actual_email != expected_email || actual_perm != expected_perm {
        return Err(StorageError::OwnerMismatch {
            expected_permission_id: expected_perm.to_owned(),
            actual_permission_id: actual_perm.to_owned(),
        });
    }

    Ok(())
}

/// Validates that a client-supplied or persisted `external_file_id` contains no path traversal.
pub fn validate_external_file_id_syntax(external_file_id: &str) -> Result<(), StorageError> {
    let trimmed = external_file_id.trim();
    if trimmed.is_empty()
        || trimmed != external_file_id
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains("..")
        || trimmed.contains('?')
        || trimmed.contains('#')
        || trimmed.contains(' ')
    {
        return Err(StorageError::PathEscapeForbidden {
            external_file_id: external_file_id.to_owned(),
        });
    }
    Ok(())
}

/// Low-level Google Drive API v3 transport abstraction (HTTP in production, in-memory in tests).
#[async_trait::async_trait]
pub trait DriveTransport: Send + Sync {
    /// Calls `about.get` for owner verification and `storageQuota` telemetry.
    async fn about(&self) -> Result<DriveAboutInfo, DriveApiError>;

    /// Finds an active (non-trashed) folder named `name` directly under `parent_id` (or Drive root when `None`).
    async fn find_folder(
        &self,
        parent_id: Option<&str>,
        name: &str,
    ) -> Result<Option<DriveFolderInfo>, DriveApiError>;

    /// Creates a folder named `name` under `parent_id` with `appProperties`.
    async fn create_folder(
        &self,
        parent_id: Option<&str>,
        name: &str,
        app_properties: &BTreeMap<String, String>,
    ) -> Result<DriveFolderInfo, DriveApiError>;

    /// Starts a Google Drive resumable upload session and returns its `upload_uri`.
    async fn initiate_resumable_upload(
        &self,
        request: InitiateResumableUploadRequest,
    ) -> Result<String, DriveApiError>;

    /// Transmits one byte range chunk `[start_offset .. start_offset + chunk.len())` to `upload_uri`.
    async fn upload_resumable_chunk(
        &self,
        upload_uri: &str,
        start_offset: u64,
        total_size: u64,
        chunk: &[u8],
    ) -> Result<ResumableChunkOutcome, DriveApiError>;

    /// Queries the next byte offset expected by Google Drive for an interrupted resumable session.
    async fn query_resumable_offset(
        &self,
        upload_uri: &str,
        total_size: u64,
    ) -> Result<u64, DriveApiError>;

    /// Downloads raw ciphertext bytes of a Drive file (`alt=media`).
    async fn download_file(&self, file_id: &str) -> Result<Vec<u8>, DriveApiError>;

    /// Fetches metadata for a Drive file including `parents`, `size`, `trashed`, and `appProperties`.
    async fn get_file_metadata(&self, file_id: &str) -> Result<DriveFileMetadata, DriveApiError>;

    /// Moves a Drive file into or out of Drive Trash (`trashed = true | false`).
    async fn set_trashed(
        &self,
        file_id: &str,
        trashed: bool,
    ) -> Result<DriveFileMetadata, DriveApiError>;

    /// Permanently deletes a Drive file (`files.delete`), freeing physical Drive bytes.
    async fn delete_file(&self, file_id: &str) -> Result<(), DriveApiError>;
}

/// Server-side OAuth2 refresh-token configuration for automatic access-token renewal.
///
/// Secret fields are stored in [`Zeroizing`] memory and never emitted in `Debug` or logs.
#[derive(Clone)]
pub struct DriveOAuthRefreshConfig {
    /// OAuth2 client ID.
    pub client_id: String,
    /// OAuth2 client secret (zeroized on drop).
    pub client_secret: Zeroizing<String>,
    /// OAuth2 refresh token (zeroized on drop).
    pub refresh_token: Zeroizing<String>,
    /// OAuth2 token endpoint URL (defaults to [`DEFAULT_GOOGLE_OAUTH_TOKEN_URL`]).
    pub token_url: String,
}

impl std::fmt::Debug for DriveOAuthRefreshConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DriveOAuthRefreshConfig")
            .field("client_id", &self.client_id)
            .field("client_secret", &"<redacted>")
            .field("refresh_token", &"<redacted>")
            .field("token_url", &self.token_url)
            .finish()
    }
}

impl DriveOAuthRefreshConfig {
    /// Creates an OAuth2 refresh configuration targeting Google's production token endpoint.
    pub fn new(
        client_id: impl Into<String>,
        client_secret: impl Into<String>,
        refresh_token: impl Into<String>,
    ) -> Self {
        Self {
            client_id: client_id.into(),
            client_secret: Zeroizing::new(client_secret.into()),
            refresh_token: Zeroizing::new(refresh_token.into()),
            token_url: DEFAULT_GOOGLE_OAUTH_TOKEN_URL.to_owned(),
        }
    }

    /// Overrides the OAuth2 token endpoint URL (e.g. for `wiremock` tests).
    pub fn with_token_url(mut self, token_url: impl Into<String>) -> Self {
        self.token_url = token_url.into();
        self
    }
}

struct HttpTokenState {
    access_token: Zeroizing<String>,
    expires_at: Option<DateTime<Utc>>,
}

#[derive(Deserialize)]
struct OAuthRefreshResponse {
    access_token: String,
    #[serde(default)]
    expires_in: Option<i64>,
}

/// Alias for [`HttpDriveTransport`] representing the live `reqwest`-backed Google Drive API v3 client.
pub type ReqwestDriveClient = HttpDriveTransport;

/// Server-side HTTP [`DriveTransport`] talking directly to Google Drive API v3 via `reqwest`.
///
/// Holds the server-side OAuth access token in [`Zeroizing`] memory, supports optional
/// OAuth2 refresh-token auto-refresh, and never exposes tokens or owner emails to callers or logs.
pub struct HttpDriveTransport {
    client: reqwest::Client,
    api_base_url: String,
    upload_base_url: String,
    token_state: tokio::sync::RwLock<HttpTokenState>,
    refresh_config: Option<DriveOAuthRefreshConfig>,
}

impl std::fmt::Debug for HttpDriveTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HttpDriveTransport")
            .field("api_base_url", &self.api_base_url)
            .field("upload_base_url", &self.upload_base_url)
            .field("access_token", &"<redacted>")
            .field("has_oauth_refresh", &self.refresh_config.is_some())
            .finish()
    }
}

impl HttpDriveTransport {
    /// Constructs a transport targeting Google's production Drive v3 endpoints.
    pub fn new(access_token: impl Into<String>) -> Self {
        Self::with_endpoints(
            reqwest::Client::new(),
            DEFAULT_DRIVE_API_BASE_URL,
            DEFAULT_DRIVE_UPLOAD_BASE_URL,
            access_token,
        )
    }

    /// Constructs a transport targeting custom base URLs (e.g. `wiremock` servers in tests).
    pub fn with_endpoints(
        client: reqwest::Client,
        api_base_url: impl Into<String>,
        upload_base_url: impl Into<String>,
        access_token: impl Into<String>,
    ) -> Self {
        Self {
            client,
            api_base_url: api_base_url.into().trim_end_matches('/').to_owned(),
            upload_base_url: upload_base_url.into().trim_end_matches('/').to_owned(),
            token_state: tokio::sync::RwLock::new(HttpTokenState {
                access_token: Zeroizing::new(access_token.into()),
                expires_at: None,
            }),
            refresh_config: None,
        }
    }

    /// Constructs a transport that lazily mints and refreshes access tokens using an OAuth2 refresh token.
    pub fn from_oauth_refresh(refresh_config: DriveOAuthRefreshConfig) -> Self {
        Self::new("").with_oauth_refresh(refresh_config)
    }

    /// Enables automatic OAuth2 access-token refresh when expired or on HTTP `401 Unauthorized`.
    pub fn with_oauth_refresh(mut self, refresh_config: DriveOAuthRefreshConfig) -> Self {
        self.refresh_config = Some(refresh_config);
        self
    }

    async fn current_access_token(&self) -> Result<Zeroizing<String>, DriveApiError> {
        {
            let guard = self.token_state.read().await;
            let token_fresh = !guard.access_token.is_empty()
                && guard
                    .expires_at
                    .is_none_or(|exp| exp > Utc::now() + ChronoDuration::seconds(60));
            if token_fresh {
                return Ok(guard.access_token.clone());
            }
        }

        if self.refresh_config.is_some() {
            return self.refresh_access_token().await;
        }

        let guard = self.token_state.read().await;
        if guard.access_token.is_empty() {
            return Err(DriveApiError::new(
                DriveErrorKind::AuthRevoked,
                "missing google drive oauth access token",
            ));
        }
        Ok(guard.access_token.clone())
    }

    async fn refresh_access_token(&self) -> Result<Zeroizing<String>, DriveApiError> {
        let Some(cfg) = self.refresh_config.as_ref() else {
            return Err(DriveApiError::new(
                DriveErrorKind::AuthRevoked,
                "google drive oauth refresh is not configured",
            ));
        };

        let mut guard = self.token_state.write().await;
        let form = [
            ("grant_type", "refresh_token"),
            ("client_id", cfg.client_id.as_str()),
            ("client_secret", cfg.client_secret.as_str()),
            ("refresh_token", cfg.refresh_token.as_str()),
        ];

        let resp = self
            .client
            .post(&cfg.token_url)
            .form(&form)
            .send()
            .await
            .map_err(|err| DriveApiError::new(DriveErrorKind::Disconnected, err.to_string()))?;

        if !resp.status().is_success() {
            let status = resp.status().as_u16();
            return Err(DriveApiError::new(
                DriveErrorKind::AuthRevoked,
                format!("oauth token refresh failed with http {status}"),
            ));
        }

        let parsed = resp.json::<OAuthRefreshResponse>().await.map_err(|_| {
            DriveApiError::new(
                DriveErrorKind::AuthRevoked,
                "malformed oauth token refresh response",
            )
        })?;
        if parsed.access_token.is_empty() {
            return Err(DriveApiError::new(
                DriveErrorKind::AuthRevoked,
                "oauth token refresh returned empty access token",
            ));
        }

        let ttl_secs = parsed.expires_in.unwrap_or(3600).max(60);
        guard.access_token = Zeroizing::new(parsed.access_token);
        guard.expires_at = Some(Utc::now() + ChronoDuration::seconds(ttl_secs));
        Ok(guard.access_token.clone())
    }

    async fn send_authed<F>(&self, build: F) -> Result<reqwest::Response, DriveApiError>
    where
        F: Fn(&reqwest::Client, &str) -> reqwest::RequestBuilder,
    {
        let token = self.current_access_token().await?;
        let resp = build(&self.client, token.as_str())
            .send()
            .await
            .map_err(|err| DriveApiError::new(DriveErrorKind::Disconnected, err.to_string()))?;

        if resp.status().as_u16() == 401 && self.refresh_config.is_some() {
            let refreshed = self.refresh_access_token().await?;
            return build(&self.client, refreshed.as_str())
                .send()
                .await
                .map_err(|err| DriveApiError::new(DriveErrorKind::Disconnected, err.to_string()));
        }

        Ok(resp)
    }
}

#[derive(Deserialize)]
struct DriveFilesListResponse {
    #[serde(default)]
    files: Vec<DriveFolderInfo>,
}

#[async_trait::async_trait]
impl DriveTransport for HttpDriveTransport {
    async fn about(&self) -> Result<DriveAboutInfo, DriveApiError> {
        let url = format!(
            "{}/about?fields=user(emailAddress,permissionId),storageQuota(limit,usage,usageInDrive,usageInDriveTrash)",
            self.api_base_url
        );
        let resp = self
            .send_authed(|client, token| client.get(&url).bearer_auth(token))
            .await?;

        if !resp.status().is_success() {
            return Err(response_to_drive_error(resp).await);
        }

        resp.json::<DriveAboutInfo>().await.map_err(|err| {
            DriveApiError::new(DriveErrorKind::BadRequest { status: 200 }, err.to_string())
        })
    }

    async fn find_folder(
        &self,
        parent_id: Option<&str>,
        name: &str,
    ) -> Result<Option<DriveFolderInfo>, DriveApiError> {
        let escaped_name = name.replace('\\', "\\\\").replace('\'', "\\'");
        let parent_clause = match parent_id {
            Some(pid) => format!(" and '{}' in parents", pid.replace('\'', "\\'")),
            None => " and 'root' in parents".to_owned(),
        };
        let query = format!(
            "mimeType='{GOOGLE_DRIVE_FOLDER_MIME}' and name='{escaped_name}' and trashed=false{parent_clause}"
        );
        let url = format!(
            "{}/files?q={}&fields=files(id,name,parents,trashed,appProperties)&pageSize=2",
            self.api_base_url,
            percent_encode_query_value(&query)
        );
        let resp = self
            .send_authed(|client, token| client.get(&url).bearer_auth(token))
            .await?;

        if !resp.status().is_success() {
            return Err(response_to_drive_error(resp).await);
        }

        let list = resp.json::<DriveFilesListResponse>().await.map_err(|err| {
            DriveApiError::new(DriveErrorKind::BadRequest { status: 200 }, err.to_string())
        })?;
        Ok(list.files.into_iter().next())
    }

    async fn create_folder(
        &self,
        parent_id: Option<&str>,
        name: &str,
        app_properties: &BTreeMap<String, String>,
    ) -> Result<DriveFolderInfo, DriveApiError> {
        let url = format!(
            "{}/files?fields=id,name,parents,trashed,appProperties",
            self.api_base_url
        );
        let mut payload = serde_json::json!({
            "name": name,
            "mimeType": GOOGLE_DRIVE_FOLDER_MIME,
            "appProperties": app_properties,
        });
        if let Some(pid) = parent_id {
            payload["parents"] = serde_json::json!([pid]);
        }

        let resp = self
            .send_authed(|client, token| client.post(&url).bearer_auth(token).json(&payload))
            .await?;

        if !resp.status().is_success() {
            return Err(response_to_drive_error(resp).await);
        }

        resp.json::<DriveFolderInfo>().await.map_err(|err| {
            DriveApiError::new(DriveErrorKind::BadRequest { status: 200 }, err.to_string())
        })
    }

    async fn initiate_resumable_upload(
        &self,
        request: InitiateResumableUploadRequest,
    ) -> Result<String, DriveApiError> {
        let url = format!(
            "{}/files?uploadType=resumable&fields=id,name,parents,size,trashed,appProperties",
            self.upload_base_url
        );
        let metadata = serde_json::json!({
            "name": request.file_name,
            "parents": [request.parent_folder_id],
            "appProperties": request.app_properties,
        });
        let content_type = request.content_type;
        let total_size = request.total_size.to_string();

        let resp = self
            .send_authed(|client, token| {
                client
                    .post(&url)
                    .bearer_auth(token)
                    .header("X-Upload-Content-Type", &content_type)
                    .header("X-Upload-Content-Length", &total_size)
                    .json(&metadata)
            })
            .await?;

        if !resp.status().is_success() {
            return Err(response_to_drive_error(resp).await);
        }

        resp.headers()
            .get(reqwest::header::LOCATION)
            .and_then(|value| value.to_str().ok())
            .map(ToOwned::to_owned)
            .ok_or_else(|| {
                DriveApiError::new(
                    DriveErrorKind::BadRequest { status: 200 },
                    "missing Location header for resumable upload session",
                )
            })
    }

    async fn upload_resumable_chunk(
        &self,
        upload_uri: &str,
        start_offset: u64,
        total_size: u64,
        chunk: &[u8],
    ) -> Result<ResumableChunkOutcome, DriveApiError> {
        let content_range = if !chunk.is_empty() {
            let end_inclusive = start_offset + (chunk.len() as u64) - 1;
            Some(format!("bytes {start_offset}-{end_inclusive}/{total_size}"))
        } else {
            None
        };

        let resp = self
            .send_authed(|client, token| {
                let mut req = client
                    .put(upload_uri)
                    .bearer_auth(token)
                    .header("Content-Type", "application/octet-stream");
                if let Some(ref cr) = content_range {
                    req = req.header("Content-Range", cr);
                }
                req.body(chunk.to_vec())
            })
            .await?;

        let status = resp.status().as_u16();
        if status == 308 {
            let confirmed_end = resp
                .headers()
                .get("range")
                .and_then(|v| v.to_str().ok())
                .and_then(parse_drive_range_end)
                .unwrap_or_else(|| start_offset + (chunk.len() as u64).saturating_sub(1));
            return Ok(ResumableChunkOutcome::Incomplete {
                confirmed_end_inclusive: confirmed_end,
            });
        }

        if status == 200 || status == 201 {
            let file = resp.json::<DriveFileMetadata>().await.map_err(|err| {
                DriveApiError::new(DriveErrorKind::BadRequest { status }, err.to_string())
            })?;
            return Ok(ResumableChunkOutcome::Completed(file));
        }

        Err(response_to_drive_error(resp).await)
    }

    async fn query_resumable_offset(
        &self,
        upload_uri: &str,
        total_size: u64,
    ) -> Result<u64, DriveApiError> {
        let range_hdr = format!("bytes */{total_size}");
        let resp = self
            .send_authed(|client, token| {
                client
                    .put(upload_uri)
                    .bearer_auth(token)
                    .header("Content-Range", &range_hdr)
                    .body(Vec::new())
            })
            .await?;

        let status = resp.status().as_u16();
        if status == 308 {
            let next_offset = resp
                .headers()
                .get("range")
                .and_then(|v| v.to_str().ok())
                .and_then(parse_drive_range_end)
                .map_or(0, |end| end.saturating_add(1));
            return Ok(next_offset);
        }
        if status == 200 || status == 201 {
            return Ok(total_size);
        }

        Err(response_to_drive_error(resp).await)
    }

    async fn download_file(&self, file_id: &str) -> Result<Vec<u8>, DriveApiError> {
        let url = format!(
            "{}/files/{}?alt=media",
            self.api_base_url,
            percent_encode_query_value(file_id)
        );
        let resp = self
            .send_authed(|client, token| client.get(&url).bearer_auth(token))
            .await?;

        if !resp.status().is_success() {
            return Err(response_to_drive_error(resp).await);
        }

        let bytes = resp
            .bytes()
            .await
            .map_err(|err| DriveApiError::new(DriveErrorKind::Disconnected, err.to_string()))?;
        Ok(bytes.to_vec())
    }

    async fn get_file_metadata(&self, file_id: &str) -> Result<DriveFileMetadata, DriveApiError> {
        let url = format!(
            "{}/files/{}?fields=id,name,parents,size,trashed,appProperties",
            self.api_base_url,
            percent_encode_query_value(file_id)
        );
        let resp = self
            .send_authed(|client, token| client.get(&url).bearer_auth(token))
            .await?;

        if !resp.status().is_success() {
            return Err(response_to_drive_error(resp).await);
        }

        resp.json::<DriveFileMetadata>().await.map_err(|err| {
            DriveApiError::new(DriveErrorKind::BadRequest { status: 200 }, err.to_string())
        })
    }

    async fn set_trashed(
        &self,
        file_id: &str,
        trashed: bool,
    ) -> Result<DriveFileMetadata, DriveApiError> {
        let url = format!(
            "{}/files/{}?fields=id,name,parents,size,trashed,appProperties",
            self.api_base_url,
            percent_encode_query_value(file_id)
        );
        let body = serde_json::json!({ "trashed": trashed });
        let resp = self
            .send_authed(|client, token| client.patch(&url).bearer_auth(token).json(&body))
            .await?;

        if !resp.status().is_success() {
            return Err(response_to_drive_error(resp).await);
        }

        resp.json::<DriveFileMetadata>().await.map_err(|err| {
            DriveApiError::new(DriveErrorKind::BadRequest { status: 200 }, err.to_string())
        })
    }

    async fn delete_file(&self, file_id: &str) -> Result<(), DriveApiError> {
        let url = format!(
            "{}/files/{}",
            self.api_base_url,
            percent_encode_query_value(file_id)
        );
        let resp = self
            .send_authed(|client, token| client.delete(&url).bearer_auth(token))
            .await?;

        if resp.status().as_u16() == 404 || resp.status().is_success() {
            return Ok(());
        }

        Err(response_to_drive_error(resp).await)
    }
}

/// Fault injected into [`InMemoryDriveTransport`] for deterministic failure & recovery tests.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InjectedDriveFault {
    /// Fail a chunk upload with a mid-stream disconnect before accepting that chunk.
    DisconnectOnChunk,
    /// Fail a chunk upload with HTTP `429 Too Many Requests`.
    RateLimit429 {
        /// Optional `Retry-After` seconds reported to the adapter.
        retry_after_secs: Option<u64>,
    },
    /// Fail a chunk upload with HTTP `503 Service Unavailable`.
    Transient503,
    /// Fail a chunk upload with HTTP `401 Unauthorized` (revoked OAuth).
    AuthRevoked401,
    /// Corrupt one byte on the next completed upload to verify SHA-256 rejection.
    CorruptStoredCiphertext,
}

#[derive(Clone, Debug)]
struct InMemoryDriveFile {
    meta: DriveFileMetadata,
    bytes: Vec<u8>,
}

#[derive(Clone, Debug)]
struct InMemoryResumableSession {
    request: InitiateResumableUploadRequest,
    buffer: Vec<u8>,
}

#[derive(Debug)]
struct InMemoryDriveState {
    owner_email: String,
    owner_permission_id: String,
    quota_limit_bytes: Option<i64>,
    base_usage_bytes: i64,
    next_id: u64,
    folders: HashMap<String, DriveFolderInfo>,
    files: HashMap<String, InMemoryDriveFile>,
    sessions: HashMap<String, InMemoryResumableSession>,
    folder_create_calls: usize,
    upload_init_calls: usize,
    chunk_upload_calls: usize,
    offset_query_calls: usize,
    corrupt_next_completed: bool,
}

/// Deterministic in-memory Google Drive v3 simulator with fault injection and inspection counters.
#[derive(Debug)]
pub struct InMemoryDriveTransport {
    state: RwLock<InMemoryDriveState>,
    chunk_faults: Mutex<VecDeque<InjectedDriveFault>>,
}

impl InMemoryDriveTransport {
    /// Creates an empty Drive simulator owned by `(owner_email, owner_permission_id)`.
    pub fn new(
        owner_email: impl Into<String>,
        owner_permission_id: impl Into<String>,
        quota_limit_bytes: Option<i64>,
        base_usage_bytes: i64,
    ) -> Self {
        Self {
            state: RwLock::new(InMemoryDriveState {
                owner_email: owner_email.into(),
                owner_permission_id: owner_permission_id.into(),
                quota_limit_bytes,
                base_usage_bytes,
                next_id: 1,
                folders: HashMap::new(),
                files: HashMap::new(),
                sessions: HashMap::new(),
                folder_create_calls: 0,
                upload_init_calls: 0,
                chunk_upload_calls: 0,
                offset_query_calls: 0,
                corrupt_next_completed: false,
            }),
            chunk_faults: Mutex::new(VecDeque::new()),
        }
    }

    /// Enqueues a fault to trigger on upcoming resumable upload chunks.
    pub fn enqueue_chunk_fault(&self, fault: InjectedDriveFault) {
        if fault == InjectedDriveFault::CorruptStoredCiphertext {
            self.state
                .write()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .corrupt_next_completed = true;
            return;
        }
        self.chunk_faults
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .push_back(fault);
    }

    /// Inserts an arbitrary external file directly at Drive root (outside `Rox/<env>/...`) for security tests.
    pub fn seed_unmanaged_root_file(&self, file_id: impl Into<String>, bytes: Vec<u8>) {
        let id = file_id.into();
        let size = bytes.len() as i64;
        let mut guard = self
            .state
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.files.insert(
            id.clone(),
            InMemoryDriveFile {
                meta: DriveFileMetadata {
                    id,
                    name: "unmanaged-secret.bin".to_owned(),
                    parents: vec!["root".to_owned()],
                    size: Some(size),
                    trashed: false,
                    app_properties: BTreeMap::new(),
                },
                bytes,
            },
        );
    }

    /// Returns the number of Drive folders created so far.
    pub fn folder_count(&self) -> usize {
        self.state
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .folders
            .len()
    }

    /// Returns the number of `create_folder` calls observed.
    pub fn folder_create_calls(&self) -> usize {
        self.state
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .folder_create_calls
    }

    /// Returns the number of resumable upload sessions initiated.
    pub fn upload_init_calls(&self) -> usize {
        self.state
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .upload_init_calls
    }

    /// Returns the number of chunk upload calls observed.
    pub fn chunk_upload_calls(&self) -> usize {
        self.state
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .chunk_upload_calls
    }

    /// Returns the number of resumable offset probes (`Content-Range: bytes */<total>`) observed.
    pub fn offset_query_calls(&self) -> usize {
        self.state
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .offset_query_calls
    }

    /// Returns the number of files currently stored in Drive (including trashed files).
    pub fn file_count(&self) -> usize {
        self.state
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .files
            .len()
    }

    /// Reads the raw stored ciphertext bytes of `file_id` directly from Drive storage.
    pub fn raw_file_bytes(&self, file_id: &str) -> Option<Vec<u8>> {
        self.state
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .files
            .get(file_id)
            .map(|f| f.bytes.clone())
    }

    /// Reconstructs the full `/`-delimited folder path for `folder_id` (e.g. `Rox/test/users/<uuid>`).
    pub fn folder_path(&self, folder_id: &str) -> Option<String> {
        let guard = self
            .state
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut parts = Vec::new();
        let mut current = Some(folder_id.to_owned());
        while let Some(id) = current {
            let folder = guard.folders.get(&id)?;
            parts.push(folder.name.clone());
            current = folder.parents.first().cloned();
        }
        parts.reverse();
        Some(parts.join("/"))
    }
}

#[async_trait::async_trait]
impl DriveTransport for InMemoryDriveTransport {
    async fn about(&self) -> Result<DriveAboutInfo, DriveApiError> {
        let guard = self
            .state
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let usage_in_drive: i64 = guard
            .files
            .values()
            .filter(|f| !f.meta.trashed)
            .map(|f| f.bytes.len() as i64)
            .sum();
        let usage_in_drive_trash: i64 = guard
            .files
            .values()
            .filter(|f| f.meta.trashed)
            .map(|f| f.bytes.len() as i64)
            .sum();
        let total_usage = guard
            .base_usage_bytes
            .saturating_add(usage_in_drive)
            .saturating_add(usage_in_drive_trash);
        Ok(DriveAboutInfo {
            user: DriveAboutUser {
                email_address: guard.owner_email.clone(),
                permission_id: guard.owner_permission_id.clone(),
            },
            storage_quota: DriveAboutStorageQuota {
                limit: guard.quota_limit_bytes,
                usage: Some(total_usage),
                usage_in_drive: Some(usage_in_drive),
                usage_in_drive_trash: Some(usage_in_drive_trash),
            },
        })
    }

    async fn find_folder(
        &self,
        parent_id: Option<&str>,
        name: &str,
    ) -> Result<Option<DriveFolderInfo>, DriveApiError> {
        let guard = self
            .state
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let found = guard.folders.values().find(|folder| {
            !folder.trashed
                && folder.name == name
                && match parent_id {
                    Some(pid) => folder.parents.iter().any(|p| p == pid),
                    None => folder.parents.is_empty(),
                }
        });
        Ok(found.cloned())
    }

    async fn create_folder(
        &self,
        parent_id: Option<&str>,
        name: &str,
        app_properties: &BTreeMap<String, String>,
    ) -> Result<DriveFolderInfo, DriveApiError> {
        let mut guard = self
            .state
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.folder_create_calls += 1;
        let id = format!("drv_folder_{}", guard.next_id);
        guard.next_id += 1;
        let info = DriveFolderInfo {
            id: id.clone(),
            name: name.to_owned(),
            parents: parent_id.map(|p| vec![p.to_owned()]).unwrap_or_default(),
            trashed: false,
            app_properties: app_properties.clone(),
        };
        guard.folders.insert(id, info.clone());
        Ok(info)
    }

    async fn initiate_resumable_upload(
        &self,
        request: InitiateResumableUploadRequest,
    ) -> Result<String, DriveApiError> {
        let mut guard = self
            .state
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.upload_init_calls += 1;
        let session_id = guard.next_id;
        guard.next_id += 1;
        let uri = format!("inmem://drive-upload/session/{session_id}");
        guard.sessions.insert(
            uri.clone(),
            InMemoryResumableSession {
                request,
                buffer: Vec::new(),
            },
        );
        Ok(uri)
    }

    async fn upload_resumable_chunk(
        &self,
        upload_uri: &str,
        start_offset: u64,
        total_size: u64,
        chunk: &[u8],
    ) -> Result<ResumableChunkOutcome, DriveApiError> {
        {
            let mut guard = self
                .state
                .write()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            guard.chunk_upload_calls += 1;
        }

        let fault = self
            .chunk_faults
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .pop_front();
        if let Some(fault) = fault {
            match fault {
                InjectedDriveFault::DisconnectOnChunk => {
                    return Err(DriveApiError::new(
                        DriveErrorKind::Disconnected,
                        "injected mid-upload disconnect",
                    ));
                }
                InjectedDriveFault::RateLimit429 { retry_after_secs } => {
                    return Err(DriveApiError::new(
                        DriveErrorKind::RateLimited { retry_after_secs },
                        "injected 429 rate limit",
                    ));
                }
                InjectedDriveFault::Transient503 => {
                    return Err(DriveApiError::new(
                        DriveErrorKind::TransientServerError { status: 503 },
                        "injected 503 transient error",
                    ));
                }
                InjectedDriveFault::AuthRevoked401 => {
                    return Err(DriveApiError::new(
                        DriveErrorKind::AuthRevoked,
                        "injected 401 oauth revoked",
                    ));
                }
                InjectedDriveFault::CorruptStoredCiphertext => {}
            }
        }

        let mut guard = self
            .state
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let session = guard.sessions.get_mut(upload_uri).ok_or_else(|| {
            DriveApiError::new(DriveErrorKind::NotFound, "resumable session not found")
        })?;

        let current_len = session.buffer.len() as u64;
        if start_offset != current_len {
            return Err(DriveApiError::new(
                DriveErrorKind::BadRequest { status: 400 },
                format!("unexpected chunk offset {start_offset}, expected {current_len}"),
            ));
        }

        session.buffer.extend_from_slice(chunk);
        let new_len = session.buffer.len() as u64;
        if new_len < total_size {
            return Ok(ResumableChunkOutcome::Incomplete {
                confirmed_end_inclusive: new_len.saturating_sub(1),
            });
        }

        let completed = guard.sessions.remove(upload_uri).ok_or_else(|| {
            DriveApiError::new(DriveErrorKind::NotFound, "resumable session missing")
        })?;
        let mut stored_bytes = completed.buffer;
        if guard.corrupt_next_completed {
            guard.corrupt_next_completed = false;
            if let Some(last) = stored_bytes.last_mut() {
                *last ^= 0xFF;
            }
        }

        let file_id = format!("drv_file_{}", guard.next_id);
        guard.next_id += 1;
        let meta = DriveFileMetadata {
            id: file_id.clone(),
            name: completed.request.file_name,
            parents: vec![completed.request.parent_folder_id],
            size: Some(stored_bytes.len() as i64),
            trashed: false,
            app_properties: completed.request.app_properties,
        };
        guard.files.insert(
            file_id,
            InMemoryDriveFile {
                meta: meta.clone(),
                bytes: stored_bytes,
            },
        );
        Ok(ResumableChunkOutcome::Completed(meta))
    }

    async fn query_resumable_offset(
        &self,
        upload_uri: &str,
        _total_size: u64,
    ) -> Result<u64, DriveApiError> {
        let mut guard = self
            .state
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.offset_query_calls += 1;
        let session = guard.sessions.get(upload_uri).ok_or_else(|| {
            DriveApiError::new(DriveErrorKind::NotFound, "resumable session not found")
        })?;
        Ok(session.buffer.len() as u64)
    }

    async fn download_file(&self, file_id: &str) -> Result<Vec<u8>, DriveApiError> {
        let guard = self
            .state
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let file = guard
            .files
            .get(file_id)
            .ok_or_else(|| DriveApiError::new(DriveErrorKind::NotFound, "file not found"))?;
        Ok(file.bytes.clone())
    }

    async fn get_file_metadata(&self, file_id: &str) -> Result<DriveFileMetadata, DriveApiError> {
        let guard = self
            .state
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let file = guard
            .files
            .get(file_id)
            .ok_or_else(|| DriveApiError::new(DriveErrorKind::NotFound, "file not found"))?;
        Ok(file.meta.clone())
    }

    async fn set_trashed(
        &self,
        file_id: &str,
        trashed: bool,
    ) -> Result<DriveFileMetadata, DriveApiError> {
        let mut guard = self
            .state
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let file = guard
            .files
            .get_mut(file_id)
            .ok_or_else(|| DriveApiError::new(DriveErrorKind::NotFound, "file not found"))?;
        file.meta.trashed = trashed;
        Ok(file.meta.clone())
    }

    async fn delete_file(&self, file_id: &str) -> Result<(), DriveApiError> {
        let mut guard = self
            .state
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.files.remove(file_id);
        Ok(())
    }
}

/// Receipt produced when [`GoogleDriveAdapter`] uploads, verifies, and registers an encrypted object.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DriveUploadReceipt {
    /// Finalized resumable session metadata (including `upload_id`, `upload_uri`, and `retry_count`).
    pub session: ResumableUploadSession,
    /// Registry record persisted to `storage_object_providers`.
    pub record: StorageObjectRecord,
    /// Observed physical pool snapshot returned by `about.get`.
    pub pool_state: PhysicalPoolState,
}

/// Server-side Google Drive adapter enforcing owner verification, deterministic owner folders,
/// envelope AES-256-GCM encryption, resumable chunked uploads, SHA-256 verification, and strict ACL checks.
pub struct GoogleDriveAdapter {
    transport: Arc<dyn DriveTransport>,
    cipher: EnvelopeCipher,
    registry: Arc<dyn StorageObjectRegistry>,
    policy: DriveOwnerPolicy,
}

impl std::fmt::Debug for GoogleDriveAdapter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GoogleDriveAdapter")
            .field("policy", &self.policy)
            .finish_non_exhaustive()
    }
}

impl GoogleDriveAdapter {
    /// Creates a new server-side [`GoogleDriveAdapter`].
    pub fn new(
        transport: Arc<dyn DriveTransport>,
        cipher: EnvelopeCipher,
        registry: Arc<dyn StorageObjectRegistry>,
        policy: DriveOwnerPolicy,
    ) -> Self {
        Self {
            transport,
            cipher,
            registry,
            policy,
        }
    }

    /// Returns the configured [`DriveOwnerPolicy`].
    pub fn policy(&self) -> &DriveOwnerPolicy {
        &self.policy
    }

    /// Returns a reference to the [`EnvelopeCipher`].
    pub fn cipher(&self) -> &EnvelopeCipher {
        &self.cipher
    }

    /// Returns a reference to the underlying [`DriveTransport`].
    pub fn transport(&self) -> &Arc<dyn DriveTransport> {
        &self.transport
    }

    /// Verifies Drive owner (`emailAddress` + pinned `permissionId`) via `about.get`, persists
    /// the observed [`PhysicalPoolState`] snapshot, and returns both raw `about.get` telemetry
    /// and the persisted pool snapshot without writing any folders or objects.
    pub async fn verify_owner_and_about(
        &self,
    ) -> Result<(DriveAboutInfo, PhysicalPoolState), StorageError> {
        let about = self.transport.about().await.map_err(StorageError::Drive)?;
        verify_drive_owner(&self.policy, &about)?;

        let observed = PhysicalPoolState {
            pool_id: self.policy.pool_id.clone(),
            expected_owner_permission_id: Some(self.policy.expected_owner_permission_id.clone()),
            limit_bytes: about.storage_quota.limit,
            usage_bytes: about.storage_quota.usage,
            safety_margin_bytes: self.policy.safety_margin_bytes,
            reserved_bytes: 0,
            observed_at: Utc::now(),
            max_age_secs: DEFAULT_PHYSICAL_POOL_MAX_AGE_SECS,
            strict_mode: true,
        };
        self.registry.upsert_physical_pool_state(&observed).await?;
        Ok((about, observed))
    }

    /// Verifies Drive owner (`emailAddress` + pinned `permissionId`) via `about.get` and returns
    /// an updated [`PhysicalPoolState`] snapshot without writing any folders or objects.
    pub async fn verify_owner_and_observe_pool(&self) -> Result<PhysicalPoolState, StorageError> {
        let (_, observed) = self.verify_owner_and_about().await?;
        Ok(observed)
    }

    /// Ensures the deterministic folder path `Rox/<env>/(users|teams)/<uuid>` exists in Google Drive.
    ///
    /// Always verifies owner identity first via [`Self::verify_owner_and_observe_pool`] so no folder
    /// is ever created on a mismatched Drive account.
    pub async fn ensure_owner_folder(
        &self,
        owner: StorageOwner,
        operation_id: Uuid,
    ) -> Result<(String, PhysicalPoolState), StorageError> {
        let pool_state = self.verify_owner_and_observe_pool().await?;
        let segments = owner_folder_segments(&self.policy.env_name, owner)?;

        let mut parent_id: Option<String> = None;
        for (depth, segment) in segments.iter().enumerate() {
            if let Some(existing) = self
                .transport
                .find_folder(parent_id.as_deref(), segment)
                .await
                .map_err(StorageError::Drive)?
            {
                parent_id = Some(existing.id);
                continue;
            }

            let mut props = BTreeMap::new();
            props.insert("rox_operation_id".to_owned(), operation_id.to_string());
            props.insert("rox_env".to_owned(), self.policy.env_name.clone());
            props.insert("rox_folder_depth".to_owned(), depth.to_string());
            if depth == 3 {
                props.insert("rox_owner_kind".to_owned(), owner.kind.as_str().to_owned());
                props.insert("rox_owner_id".to_owned(), owner.id.to_string());
            }

            let created = self
                .transport
                .create_folder(parent_id.as_deref(), segment, &props)
                .await
                .map_err(StorageError::Drive)?;
            parent_id = Some(created.id);
        }

        let leaf_folder_id = parent_id.ok_or_else(|| {
            StorageError::Configuration("owner folder hierarchy unexpectedly empty".to_owned())
        })?;
        Ok((leaf_folder_id, pool_state))
    }

    /// Encrypts, uploads via resumable chunks, verifies both ciphertext and plaintext SHA-256 on
    /// readback, and returns a [`DriveUploadReceipt`] ready for atomic registry + quota commit.
    ///
    /// On integrity mismatch, deletes the corrupt Drive file and returns [`StorageError::IntegrityMismatch`]
    /// without committing any record to `storage_object_providers`.
    #[allow(clippy::too_many_arguments)]
    pub async fn upload_encrypted_object(
        &self,
        owner: StorageOwner,
        upload_id: Uuid,
        operation_id: Uuid,
        object_id: &str,
        version_id: &str,
        logical_content_type: &str,
        staging_key: &str,
        plaintext: &[u8],
    ) -> Result<DriveUploadReceipt, StorageError> {
        let (parent_folder_id, pool_state) = self.ensure_owner_folder(owner, operation_id).await?;
        let envelope = self
            .cipher
            .encrypt(owner, object_id, version_id, plaintext)?;

        let total_ciphertext_bytes = envelope.ciphertext.len() as u64;
        let mut app_properties = BTreeMap::new();
        app_properties.insert("rox_operation_id".to_owned(), operation_id.to_string());
        app_properties.insert("rox_upload_id".to_owned(), upload_id.to_string());
        app_properties.insert("rox_owner_kind".to_owned(), owner.kind.as_str().to_owned());
        app_properties.insert("rox_owner_id".to_owned(), owner.id.to_string());
        app_properties.insert("rox_object_id".to_owned(), object_id.to_owned());
        app_properties.insert("rox_version_id".to_owned(), version_id.to_owned());
        app_properties.insert(
            "rox_content_type".to_owned(),
            logical_content_type.to_owned(),
        );

        let file_name = format!("obj_{upload_id}.roxe");
        let upload_uri = self
            .transport
            .initiate_resumable_upload(InitiateResumableUploadRequest {
                file_name,
                parent_folder_id: parent_folder_id.clone(),
                content_type: "application/octet-stream".to_owned(),
                total_size: total_ciphertext_bytes,
                app_properties,
            })
            .await
            .map_err(StorageError::Drive)?;

        let mut session = ResumableUploadSession {
            upload_id,
            operation_id,
            object_id: object_id.to_owned(),
            version_id: version_id.to_owned(),
            owner,
            parent_folder_id: parent_folder_id.clone(),
            upload_uri,
            total_ciphertext_bytes,
            uploaded_offset: 0,
            chunk_size_bytes: self.policy.chunk_size_bytes.max(1),
            plaintext_size_bytes: envelope.plaintext_size_bytes,
            plaintext_sha256: envelope.plaintext_sha256.clone(),
            ciphertext_sha256: envelope.ciphertext_sha256.clone(),
            key_id: envelope.key_id.clone(),
            staging_key: staging_key.to_owned(),
            retry_count: 0,
        };

        let uploaded_file = self
            .drive_resumable_loop(&mut session, &envelope.ciphertext)
            .await?;

        // Mandatory post-upload verification: read back ciphertext and validate both digests.
        let downloaded_ct = self
            .transport
            .download_file(&uploaded_file.id)
            .await
            .map_err(StorageError::Drive)?;
        let verify_result = self.cipher.decrypt(
            owner,
            &envelope.key_id,
            object_id,
            version_id,
            &downloaded_ct,
            Some(&envelope.ciphertext_sha256),
            Some(&envelope.plaintext_sha256),
        );
        if let Err(crypto_err) = verify_result {
            let _ = self.transport.delete_file(&uploaded_file.id).await;
            return Err(StorageError::from(crypto_err));
        }

        let record = StorageObjectRecord {
            object_id: object_id.to_owned(),
            version_id: version_id.to_owned(),
            provider: StorageProviderKind::GoogleDrive,
            external_file_id: Some(uploaded_file.id),
            parent_folder_id: Some(parent_folder_id),
            plaintext_sha256: envelope.plaintext_sha256,
            ciphertext_sha256: Some(envelope.ciphertext_sha256),
            key_id: Some(envelope.key_id),
            size_bytes: envelope.plaintext_size_bytes,
            owner,
            created_at: Utc::now(),
        };

        Ok(DriveUploadReceipt {
            session,
            record,
            pool_state,
        })
    }

    async fn drive_resumable_loop(
        &self,
        session: &mut ResumableUploadSession,
        ciphertext: &[u8],
    ) -> Result<DriveFileMetadata, StorageError> {
        let total_size = ciphertext.len() as u64;
        loop {
            let start = session.uploaded_offset as usize;
            if start >= ciphertext.len() {
                return Err(StorageError::Drive(DriveApiError::new(
                    DriveErrorKind::BadRequest { status: 400 },
                    "resumable offset reached end without completion metadata",
                )));
            }
            let end = (start + session.chunk_size_bytes).min(ciphertext.len());
            let chunk = &ciphertext[start..end];

            match self
                .transport
                .upload_resumable_chunk(
                    &session.upload_uri,
                    session.uploaded_offset,
                    total_size,
                    chunk,
                )
                .await
            {
                Ok(ResumableChunkOutcome::Incomplete {
                    confirmed_end_inclusive,
                }) => {
                    session.uploaded_offset = confirmed_end_inclusive.saturating_add(1);
                }
                Ok(ResumableChunkOutcome::Completed(file_meta)) => {
                    session.uploaded_offset = total_size;
                    return Ok(file_meta);
                }
                Err(err) if err.is_retryable() => {
                    if session.retry_count >= self.policy.max_upload_retries {
                        return Err(StorageError::Drive(err));
                    }
                    session.retry_count += 1;
                    let resumed_offset = self
                        .transport
                        .query_resumable_offset(&session.upload_uri, total_size)
                        .await
                        .map_err(StorageError::Drive)?;
                    session.uploaded_offset = resumed_offset.min(total_size);
                }
                Err(err) => {
                    // Fail closed on 401 AuthRevoked, 403 PermissionDenied/QuotaExceeded, or 4xx.
                    return Err(StorageError::Drive(err));
                }
            }
        }
    }

    /// Strictly verifies that `external_file_id` belongs to `caller_owner` and resides inside
    /// `caller_owner`'s registered folder under `Rox/<env>/(users|teams)/<uuid>`.
    ///
    /// Rejects path-escape attempts, unregistered Drive IDs, and cross-owner file IDs.
    pub async fn verify_external_file_access(
        &self,
        caller_owner: StorageOwner,
        external_file_id: &str,
    ) -> Result<(StorageObjectRecord, DriveFileMetadata), StorageError> {
        validate_external_file_id_syntax(external_file_id)?;

        let record = self
            .registry
            .find_by_external_file_id(StorageProviderKind::GoogleDrive, external_file_id)
            .await?
            .ok_or_else(|| StorageError::PathEscapeForbidden {
                external_file_id: external_file_id.to_owned(),
            })?;

        if record.owner != caller_owner {
            return Err(StorageError::Forbidden {
                owner: caller_owner,
                object_id: record.object_id,
            });
        }

        let meta = self
            .transport
            .get_file_metadata(external_file_id)
            .await
            .map_err(StorageError::Drive)?;
        self.assert_metadata_belongs_to_record(caller_owner, &record, &meta)?;
        Ok((record, meta))
    }

    /// Downloads, authenticates, decrypts, and SHA-256 verifies a Google Drive object by registry record.
    pub async fn download_and_decrypt(
        &self,
        caller_owner: StorageOwner,
        record: &StorageObjectRecord,
        include_trashed: bool,
    ) -> Result<(Vec<u8>, DriveFileMetadata), StorageError> {
        if record.owner != caller_owner {
            return Err(StorageError::Forbidden {
                owner: caller_owner,
                object_id: record.object_id.clone(),
            });
        }

        let file_id = record.external_file_id.as_deref().ok_or_else(|| {
            StorageError::Registry(format!(
                "missing external_file_id for Drive object `{}`",
                record.object_id
            ))
        })?;
        validate_external_file_id_syntax(file_id)?;

        let meta = self
            .transport
            .get_file_metadata(file_id)
            .await
            .map_err(StorageError::Drive)?;
        self.assert_metadata_belongs_to_record(caller_owner, record, &meta)?;

        if meta.trashed && !include_trashed {
            return Err(StorageError::Trashed {
                object_id: record.object_id.clone(),
                version_id: record.version_id.clone(),
            });
        }

        let key_id = record.key_id.as_deref().ok_or_else(|| {
            StorageError::Registry(format!(
                "missing key_id for Drive object `{}`",
                record.object_id
            ))
        })?;

        let ciphertext = self
            .transport
            .download_file(file_id)
            .await
            .map_err(StorageError::Drive)?;

        let plaintext = self.cipher.decrypt(
            record.owner,
            key_id,
            &record.object_id,
            &record.version_id,
            &ciphertext,
            record.ciphertext_sha256.as_deref(),
            Some(&record.plaintext_sha256),
        )?;

        Ok((plaintext, meta))
    }

    /// Downloads and decrypts an object strictly by `external_file_id` after verifying ACL and folder scoping.
    pub async fn download_by_external_file_id(
        &self,
        caller_owner: StorageOwner,
        external_file_id: &str,
    ) -> Result<Vec<u8>, StorageError> {
        let (record, _) = self
            .verify_external_file_access(caller_owner, external_file_id)
            .await?;
        let (plaintext, _) = self
            .download_and_decrypt(caller_owner, &record, false)
            .await?;
        Ok(plaintext)
    }

    /// Fetches verified metadata for a Drive object without downloading its body.
    pub async fn head_record(
        &self,
        caller_owner: StorageOwner,
        record: &StorageObjectRecord,
    ) -> Result<DriveFileMetadata, StorageError> {
        if record.owner != caller_owner {
            return Err(StorageError::Forbidden {
                owner: caller_owner,
                object_id: record.object_id.clone(),
            });
        }
        let file_id = record.external_file_id.as_deref().ok_or_else(|| {
            StorageError::Registry(format!(
                "missing external_file_id for Drive object `{}`",
                record.object_id
            ))
        })?;
        validate_external_file_id_syntax(file_id)?;

        let meta = self
            .transport
            .get_file_metadata(file_id)
            .await
            .map_err(StorageError::Drive)?;
        self.assert_metadata_belongs_to_record(caller_owner, record, &meta)?;
        Ok(meta)
    }

    /// Moves a Drive object into or out of Drive Trash without freeing quota bytes.
    pub async fn set_trashed(
        &self,
        caller_owner: StorageOwner,
        record: &StorageObjectRecord,
        trashed: bool,
    ) -> Result<DriveFileMetadata, StorageError> {
        let _ = self.head_record(caller_owner, record).await?;
        let file_id = record.external_file_id.as_deref().ok_or_else(|| {
            StorageError::Registry(format!(
                "missing external_file_id for Drive object `{}`",
                record.object_id
            ))
        })?;
        self.transport
            .set_trashed(file_id, trashed)
            .await
            .map_err(StorageError::Drive)
    }

    /// Permanently deletes a Drive object after verifying ownership and folder boundaries.
    pub async fn delete_permanently(
        &self,
        caller_owner: StorageOwner,
        record: &StorageObjectRecord,
    ) -> Result<(), StorageError> {
        let _ = self.head_record(caller_owner, record).await?;
        let file_id = record.external_file_id.as_deref().ok_or_else(|| {
            StorageError::Registry(format!(
                "missing external_file_id for Drive object `{}`",
                record.object_id
            ))
        })?;
        self.transport
            .delete_file(file_id)
            .await
            .map_err(StorageError::Drive)
    }

    fn assert_metadata_belongs_to_record(
        &self,
        caller_owner: StorageOwner,
        record: &StorageObjectRecord,
        meta: &DriveFileMetadata,
    ) -> Result<(), StorageError> {
        let expected_parent = record.parent_folder_id.as_deref().ok_or_else(|| {
            StorageError::PathEscapeForbidden {
                external_file_id: meta.id.clone(),
            }
        })?;
        if !meta.parents.iter().any(|p| p == expected_parent) {
            return Err(StorageError::PathEscapeForbidden {
                external_file_id: meta.id.clone(),
            });
        }
        if let Some(prop_kind) = meta.app_properties.get("rox_owner_kind")
            && prop_kind != caller_owner.kind.as_str()
        {
            return Err(StorageError::Forbidden {
                owner: caller_owner,
                object_id: record.object_id.clone(),
            });
        }
        if let Some(prop_id) = meta.app_properties.get("rox_owner_id")
            && prop_id != &caller_owner.id.to_string()
        {
            return Err(StorageError::Forbidden {
                owner: caller_owner,
                object_id: record.object_id.clone(),
            });
        }
        Ok(())
    }
}

fn deserialize_opt_i64<'de, D>(deserializer: D) -> Result<Option<i64>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum IntOrString {
        Int(i64),
        Str(String),
    }

    let opt = Option::<IntOrString>::deserialize(deserializer)?;
    match opt {
        None => Ok(None),
        Some(IntOrString::Int(v)) => Ok(Some(v)),
        Some(IntOrString::Str(s)) if s.trim().is_empty() => Ok(None),
        Some(IntOrString::Str(s)) => s
            .trim()
            .parse::<i64>()
            .map(Some)
            .map_err(serde::de::Error::custom),
    }
}

fn extract_google_error_reason(body: &str) -> Option<String> {
    let parsed: serde_json::Value = serde_json::from_str(body).ok()?;
    parsed
        .get("error")?
        .get("errors")?
        .as_array()?
        .first()?
        .get("reason")?
        .as_str()
        .map(ToOwned::to_owned)
}

fn parse_drive_range_end(header_value: &str) -> Option<u64> {
    let trimmed = header_value.trim();
    let range = trimmed.strip_prefix("bytes=").unwrap_or(trimmed);
    let (_, end_str) = range.split_once('-')?;
    end_str.trim().parse::<u64>().ok()
}

async fn response_to_drive_error(resp: reqwest::Response) -> DriveApiError {
    let status = resp.status().as_u16();
    let retry_after_secs = resp
        .headers()
        .get(reqwest::header::RETRY_AFTER)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.trim().parse::<u64>().ok());
    let body = resp.text().await.unwrap_or_default();
    DriveApiError::classify_http(status, retry_after_secs, &body)
}

fn percent_encode_query_value(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 16);
    for byte in input.bytes() {
        let is_unreserved =
            byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~');
        if is_unreserved {
            out.push(byte as char);
        } else {
            out.push('%');
            let upper = hex::encode_upper([byte]);
            out.push_str(&upper);
        }
    }
    out
}
