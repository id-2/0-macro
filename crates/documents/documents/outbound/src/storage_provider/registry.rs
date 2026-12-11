//! Object provider registry (`storage_object_providers`) and physical pool state persistence.

use std::collections::HashMap;
use std::sync::RwLock;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Row};
use user_quota::storage_quota::{
    DEFAULT_PHYSICAL_POOL_MAX_AGE_SECS, PhysicalPoolState, StorageOwner, StorageOwnerKind,
};
use uuid::Uuid;

use super::StorageError;
use super::crypto::ENVELOPE_OVERHEAD_BYTES;

/// Backing object storage provider persisted in `storage_object_providers.provider`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StorageProviderKind {
    /// S3-compatible object storage (AWS S3 or SeaweedFS).
    S3,
    /// Server-side Google Drive storage (`drive.file` scope).
    GoogleDrive,
}

impl StorageProviderKind {
    /// Returns the database text representation (`"s3"` or `"google_drive"`).
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::S3 => "s3",
            Self::GoogleDrive => "google_drive",
        }
    }

    /// Parses the database text representation into a [`StorageProviderKind`].
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "s3" => Some(Self::S3),
            "google_drive" => Some(Self::GoogleDrive),
            _ => None,
        }
    }
}

/// Persistent object location, owner binding, and dual-digest integrity metadata.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StorageObjectRecord {
    /// Stable logical object identifier (e.g. document ID or S3 object key).
    pub object_id: String,
    /// Version identifier for immutable object versions.
    pub version_id: String,
    /// Backing storage provider where this version currently lives.
    pub provider: StorageProviderKind,
    /// Provider-native handle (Google Drive `fileId` or S3 object key).
    pub external_file_id: Option<String>,
    /// Google Drive parent folder ID under `Rox/<env>/(users|teams)/<uuid>`, if stored on Drive.
    pub parent_folder_id: Option<String>,
    /// Lowercase hex SHA-256 of the plaintext object bytes.
    pub plaintext_sha256: String,
    /// Lowercase hex SHA-256 of the encrypted envelope blob (always set for Google Drive objects).
    pub ciphertext_sha256: Option<String>,
    /// Server-side owner KEK identifier used to wrap the object DEK (never stored on Drive).
    pub key_id: Option<String>,
    /// Plaintext byte length accounted against logical owner quota.
    pub size_bytes: i64,
    /// Storage owner (`account` or `team` + immutable UUID).
    pub owner: StorageOwner,
    /// Timestamp when this registry record was created or last migrated.
    pub created_at: DateTime<Utc>,
}

impl StorageObjectRecord {
    /// Returns the physical encryption framing overhead bytes for this record.
    pub fn encryption_overhead_bytes(&self) -> i64 {
        if self.provider == StorageProviderKind::GoogleDrive && self.key_id.is_some() {
            ENVELOPE_OVERHEAD_BYTES as i64
        } else {
            0
        }
    }

    /// Returns the physical byte footprint (`size_bytes + encryption_overhead_bytes`).
    pub fn ciphertext_size_bytes(&self) -> i64 {
        self.size_bytes
            .saturating_add(self.encryption_overhead_bytes())
    }
}

/// Persistence abstraction over `storage_object_providers` and `physical_pool_state`.
#[async_trait::async_trait]
pub trait StorageObjectRegistry: Send + Sync {
    /// Fetches a registry record by `(object_id, version_id)`.
    async fn get(
        &self,
        object_id: &str,
        version_id: &str,
    ) -> Result<Option<StorageObjectRecord>, StorageError>;

    /// Idempotently inserts or updates a record in `storage_object_providers`.
    async fn upsert(&self, record: &StorageObjectRecord) -> Result<(), StorageError>;

    /// Removes a record from `storage_object_providers` and returns the deleted row if present.
    async fn delete(
        &self,
        object_id: &str,
        version_id: &str,
    ) -> Result<Option<StorageObjectRecord>, StorageError>;

    /// Looks up a record by `(provider, external_file_id)` for strict ACL and ownership checks.
    async fn find_by_external_file_id(
        &self,
        provider: StorageProviderKind,
        external_file_id: &str,
    ) -> Result<Option<StorageObjectRecord>, StorageError>;

    /// Lists all registered object versions belonging to `owner`.
    async fn list_for_owner(
        &self,
        owner: StorageOwner,
    ) -> Result<Vec<StorageObjectRecord>, StorageError>;

    /// Persists an observed physical storage pool snapshot into `physical_pool_state`.
    async fn upsert_physical_pool_state(
        &self,
        state: &PhysicalPoolState,
    ) -> Result<(), StorageError>;

    /// Reads the last recorded physical pool state for `pool_id`.
    async fn get_physical_pool_state(
        &self,
        pool_id: &str,
    ) -> Result<Option<PhysicalPoolState>, StorageError>;
}

/// PostgreSQL-backed [`StorageObjectRegistry`] over `storage_object_providers` and `physical_pool_state`.
#[derive(Clone, Debug)]
pub struct PgStorageObjectRegistry {
    pool: PgPool,
    max_age_secs: i64,
    strict_mode: bool,
}

impl PgStorageObjectRegistry {
    /// Creates a registry using the default physical pool freshness policy.
    pub fn new(pool: PgPool) -> Self {
        Self {
            pool,
            max_age_secs: DEFAULT_PHYSICAL_POOL_MAX_AGE_SECS,
            strict_mode: true,
        }
    }

    /// Creates a registry with explicit physical pool freshness and strict-mode settings.
    pub fn with_pool_policy(pool: PgPool, max_age_secs: i64, strict_mode: bool) -> Self {
        Self {
            pool,
            max_age_secs,
            strict_mode,
        }
    }
}

#[async_trait::async_trait]
impl StorageObjectRegistry for PgStorageObjectRegistry {
    #[expect(
        clippy::disallowed_methods,
        reason = "RX-10 storage_object_providers table is not yet in the offline .sqlx cache"
    )]
    async fn get(
        &self,
        object_id: &str,
        version_id: &str,
    ) -> Result<Option<StorageObjectRecord>, StorageError> {
        let row = sqlx::query(
            r#"
            SELECT object_id, version_id, provider, external_file_id, parent_folder_id,
                   plaintext_sha256, ciphertext_sha256, key_id, size_bytes,
                   owner_kind, owner_id, created_at
            FROM storage_object_providers
            WHERE object_id = $1 AND version_id = $2
            "#,
        )
        .bind(object_id)
        .bind(version_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|err| StorageError::Registry(err.to_string()))?;

        row.as_ref().map(decode_object_row).transpose()
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "RX-10 storage_object_providers table is not yet in the offline .sqlx cache"
    )]
    async fn upsert(&self, record: &StorageObjectRecord) -> Result<(), StorageError> {
        sqlx::query(
            r#"
            INSERT INTO storage_object_providers (
                object_id,
                version_id,
                provider,
                external_file_id,
                parent_folder_id,
                plaintext_sha256,
                ciphertext_sha256,
                key_id,
                size_bytes,
                owner_kind,
                owner_id,
                created_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
            ON CONFLICT (object_id, version_id) DO UPDATE
            SET provider = EXCLUDED.provider,
                external_file_id = EXCLUDED.external_file_id,
                parent_folder_id = EXCLUDED.parent_folder_id,
                plaintext_sha256 = EXCLUDED.plaintext_sha256,
                ciphertext_sha256 = EXCLUDED.ciphertext_sha256,
                key_id = EXCLUDED.key_id,
                size_bytes = EXCLUDED.size_bytes,
                owner_kind = EXCLUDED.owner_kind,
                owner_id = EXCLUDED.owner_id
            "#,
        )
        .bind(&record.object_id)
        .bind(&record.version_id)
        .bind(record.provider.as_str())
        .bind(&record.external_file_id)
        .bind(&record.parent_folder_id)
        .bind(&record.plaintext_sha256)
        .bind(&record.ciphertext_sha256)
        .bind(&record.key_id)
        .bind(record.size_bytes)
        .bind(record.owner.kind.as_str())
        .bind(record.owner.id)
        .bind(record.created_at)
        .execute(&self.pool)
        .await
        .map_err(|err| StorageError::Registry(err.to_string()))?;
        Ok(())
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "RX-10 storage_object_providers table is not yet in the offline .sqlx cache"
    )]
    async fn delete(
        &self,
        object_id: &str,
        version_id: &str,
    ) -> Result<Option<StorageObjectRecord>, StorageError> {
        let row = sqlx::query(
            r#"
            DELETE FROM storage_object_providers
            WHERE object_id = $1 AND version_id = $2
            RETURNING object_id, version_id, provider, external_file_id, parent_folder_id,
                      plaintext_sha256, ciphertext_sha256, key_id, size_bytes,
                      owner_kind, owner_id, created_at
            "#,
        )
        .bind(object_id)
        .bind(version_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|err| StorageError::Registry(err.to_string()))?;

        row.as_ref().map(decode_object_row).transpose()
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "RX-10 storage_object_providers table is not yet in the offline .sqlx cache"
    )]
    async fn find_by_external_file_id(
        &self,
        provider: StorageProviderKind,
        external_file_id: &str,
    ) -> Result<Option<StorageObjectRecord>, StorageError> {
        let row = sqlx::query(
            r#"
            SELECT object_id, version_id, provider, external_file_id, parent_folder_id,
                   plaintext_sha256, ciphertext_sha256, key_id, size_bytes,
                   owner_kind, owner_id, created_at
            FROM storage_object_providers
            WHERE provider = $1 AND external_file_id = $2
            LIMIT 1
            "#,
        )
        .bind(provider.as_str())
        .bind(external_file_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|err| StorageError::Registry(err.to_string()))?;

        row.as_ref().map(decode_object_row).transpose()
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "RX-10 storage_object_providers table is not yet in the offline .sqlx cache"
    )]
    async fn list_for_owner(
        &self,
        owner: StorageOwner,
    ) -> Result<Vec<StorageObjectRecord>, StorageError> {
        let rows = sqlx::query(
            r#"
            SELECT object_id, version_id, provider, external_file_id, parent_folder_id,
                   plaintext_sha256, ciphertext_sha256, key_id, size_bytes,
                   owner_kind, owner_id, created_at
            FROM storage_object_providers
            WHERE owner_kind = $1 AND owner_id = $2
            ORDER BY created_at ASC, object_id ASC, version_id ASC
            "#,
        )
        .bind(owner.kind.as_str())
        .bind(owner.id)
        .fetch_all(&self.pool)
        .await
        .map_err(|err| StorageError::Registry(err.to_string()))?;

        rows.iter().map(decode_object_row).collect()
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "RX-10 physical_pool_state table is not yet in the offline .sqlx cache"
    )]
    async fn upsert_physical_pool_state(
        &self,
        state: &PhysicalPoolState,
    ) -> Result<(), StorageError> {
        sqlx::query(
            r#"
            INSERT INTO physical_pool_state (
                pool_id,
                expected_owner_permission_id,
                limit_bytes,
                usage_bytes,
                safety_margin_bytes,
                reserved_bytes,
                observed_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            ON CONFLICT (pool_id) DO UPDATE
            SET expected_owner_permission_id = EXCLUDED.expected_owner_permission_id,
                limit_bytes = EXCLUDED.limit_bytes,
                usage_bytes = EXCLUDED.usage_bytes,
                safety_margin_bytes = EXCLUDED.safety_margin_bytes,
                observed_at = EXCLUDED.observed_at
            "#,
        )
        .bind(&state.pool_id)
        .bind(&state.expected_owner_permission_id)
        .bind(state.limit_bytes)
        .bind(state.usage_bytes)
        .bind(state.safety_margin_bytes.max(0))
        .bind(state.reserved_bytes.max(0))
        .bind(state.observed_at)
        .execute(&self.pool)
        .await
        .map_err(|err| StorageError::Registry(err.to_string()))?;
        Ok(())
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "RX-10 physical_pool_state table is not yet in the offline .sqlx cache"
    )]
    async fn get_physical_pool_state(
        &self,
        pool_id: &str,
    ) -> Result<Option<PhysicalPoolState>, StorageError> {
        let row = sqlx::query(
            r#"
            SELECT pool_id, expected_owner_permission_id, limit_bytes, usage_bytes,
                   safety_margin_bytes, reserved_bytes, observed_at
            FROM physical_pool_state
            WHERE pool_id = $1
            "#,
        )
        .bind(pool_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|err| StorageError::Registry(err.to_string()))?;

        row.as_ref()
            .map(|r| decode_pool_row(r, self.max_age_secs, self.strict_mode))
            .transpose()
    }
}

fn decode_object_row(row: &sqlx::postgres::PgRow) -> Result<StorageObjectRecord, StorageError> {
    let provider_str: String = row
        .try_get("provider")
        .map_err(|err| StorageError::Registry(err.to_string()))?;
    let provider = StorageProviderKind::parse(&provider_str).ok_or_else(|| {
        StorageError::Registry(format!("unknown storage provider `{provider_str}`"))
    })?;

    let owner_kind_str: String = row
        .try_get("owner_kind")
        .map_err(|err| StorageError::Registry(err.to_string()))?;
    let owner_kind = StorageOwnerKind::parse(&owner_kind_str).ok_or_else(|| {
        StorageError::Registry(format!("unknown storage owner_kind `{owner_kind_str}`"))
    })?;
    let owner_id: Uuid = row
        .try_get("owner_id")
        .map_err(|err| StorageError::Registry(err.to_string()))?;

    Ok(StorageObjectRecord {
        object_id: row
            .try_get("object_id")
            .map_err(|err| StorageError::Registry(err.to_string()))?,
        version_id: row
            .try_get("version_id")
            .map_err(|err| StorageError::Registry(err.to_string()))?,
        provider,
        external_file_id: row
            .try_get("external_file_id")
            .map_err(|err| StorageError::Registry(err.to_string()))?,
        parent_folder_id: row
            .try_get("parent_folder_id")
            .map_err(|err| StorageError::Registry(err.to_string()))?,
        plaintext_sha256: row
            .try_get("plaintext_sha256")
            .map_err(|err| StorageError::Registry(err.to_string()))?,
        ciphertext_sha256: row
            .try_get("ciphertext_sha256")
            .map_err(|err| StorageError::Registry(err.to_string()))?,
        key_id: row
            .try_get("key_id")
            .map_err(|err| StorageError::Registry(err.to_string()))?,
        size_bytes: row
            .try_get("size_bytes")
            .map_err(|err| StorageError::Registry(err.to_string()))?,
        owner: StorageOwner {
            kind: owner_kind,
            id: owner_id,
        },
        created_at: row
            .try_get("created_at")
            .map_err(|err| StorageError::Registry(err.to_string()))?,
    })
}

fn decode_pool_row(
    row: &sqlx::postgres::PgRow,
    max_age_secs: i64,
    strict_mode: bool,
) -> Result<PhysicalPoolState, StorageError> {
    Ok(PhysicalPoolState {
        pool_id: row
            .try_get("pool_id")
            .map_err(|err| StorageError::Registry(err.to_string()))?,
        expected_owner_permission_id: row
            .try_get("expected_owner_permission_id")
            .map_err(|err| StorageError::Registry(err.to_string()))?,
        limit_bytes: row
            .try_get("limit_bytes")
            .map_err(|err| StorageError::Registry(err.to_string()))?,
        usage_bytes: row
            .try_get("usage_bytes")
            .map_err(|err| StorageError::Registry(err.to_string()))?,
        safety_margin_bytes: row
            .try_get("safety_margin_bytes")
            .map_err(|err| StorageError::Registry(err.to_string()))?,
        reserved_bytes: row
            .try_get("reserved_bytes")
            .map_err(|err| StorageError::Registry(err.to_string()))?,
        observed_at: row
            .try_get("observed_at")
            .map_err(|err| StorageError::Registry(err.to_string()))?,
        max_age_secs,
        strict_mode,
    })
}

/// Deterministic in-memory [`StorageObjectRegistry`] for unit and integration tests.
#[derive(Debug, Default)]
pub struct InMemoryStorageObjectRegistry {
    objects: RwLock<HashMap<(String, String), StorageObjectRecord>>,
    pools: RwLock<HashMap<String, PhysicalPoolState>>,
}

impl InMemoryStorageObjectRegistry {
    /// Creates an empty in-memory registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the total number of registered object versions.
    pub fn object_count(&self) -> usize {
        self.objects
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .len()
    }
}

#[async_trait::async_trait]
impl StorageObjectRegistry for InMemoryStorageObjectRegistry {
    async fn get(
        &self,
        object_id: &str,
        version_id: &str,
    ) -> Result<Option<StorageObjectRecord>, StorageError> {
        let guard = self
            .objects
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        Ok(guard
            .get(&(object_id.to_owned(), version_id.to_owned()))
            .cloned())
    }

    async fn upsert(&self, record: &StorageObjectRecord) -> Result<(), StorageError> {
        let mut guard = self
            .objects
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.insert(
            (record.object_id.clone(), record.version_id.clone()),
            record.clone(),
        );
        Ok(())
    }

    async fn delete(
        &self,
        object_id: &str,
        version_id: &str,
    ) -> Result<Option<StorageObjectRecord>, StorageError> {
        let mut guard = self
            .objects
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        Ok(guard.remove(&(object_id.to_owned(), version_id.to_owned())))
    }

    async fn find_by_external_file_id(
        &self,
        provider: StorageProviderKind,
        external_file_id: &str,
    ) -> Result<Option<StorageObjectRecord>, StorageError> {
        let guard = self
            .objects
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        Ok(guard
            .values()
            .find(|r| {
                r.provider == provider && r.external_file_id.as_deref() == Some(external_file_id)
            })
            .cloned())
    }

    async fn list_for_owner(
        &self,
        owner: StorageOwner,
    ) -> Result<Vec<StorageObjectRecord>, StorageError> {
        let guard = self
            .objects
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut records: Vec<StorageObjectRecord> = guard
            .values()
            .filter(|r| r.owner == owner)
            .cloned()
            .collect();
        records.sort_by(|a, b| {
            a.created_at
                .cmp(&b.created_at)
                .then_with(|| a.object_id.cmp(&b.object_id))
                .then_with(|| a.version_id.cmp(&b.version_id))
        });
        Ok(records)
    }

    async fn upsert_physical_pool_state(
        &self,
        state: &PhysicalPoolState,
    ) -> Result<(), StorageError> {
        let mut guard = self
            .pools
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let existing_reserved = guard
            .get(&state.pool_id)
            .map_or(state.reserved_bytes, |prev| prev.reserved_bytes);
        let mut merged = state.clone();
        merged.reserved_bytes = existing_reserved;
        guard.insert(state.pool_id.clone(), merged);
        Ok(())
    }

    async fn get_physical_pool_state(
        &self,
        pool_id: &str,
    ) -> Result<Option<PhysicalPoolState>, StorageError> {
        let guard = self
            .pools
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        Ok(guard.get(pool_id).cloned())
    }
}
