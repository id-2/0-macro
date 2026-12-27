#![deny(missing_docs)]
//! This crate contains model information for the user quota and the Rox storage quota engine.

pub mod storage_quota;

/// Default 1 TB (`1_099_511_627_776` bytes) personal storage quota contract
/// reported by `GET /auth/user/quota` when no override row is present.
pub const DEFAULT_STORAGE_QUOTA_BYTES: i64 = 1_099_511_627_776;

/// Document and message count ceiling for active 1 TB storage-backed accounts.
pub const UNLIMITED_ENTITY_QUOTA: u32 = u32::MAX;

const fn default_storage_quota_bytes() -> i64 {
    DEFAULT_STORAGE_QUOTA_BYTES
}

/// The UserQuota represents the user's current quota and storage byte contract.
#[derive(serde::Serialize, serde::Deserialize, Eq, PartialEq, Debug, Clone, utoipa::ToSchema)]
pub struct UserQuota {
    /// The user's total number of documents they have created.
    pub documents: i64,
    /// The user's total number of AI chat messages the user has sent.
    pub ai_chat_messages: i64,
    /// The maximum number of documents they can create.
    pub max_documents: u32,
    /// The maximum number of AI chat messages they can send.
    pub max_ai_chat_messages: u32,
    /// Total storage quota in bytes from `storage_accounts` (defaults to 1 TB).
    #[serde(default = "default_storage_quota_bytes")]
    pub quota_bytes: i64,
    /// Committed storage usage in bytes from `storage_accounts`.
    #[serde(default)]
    pub used_bytes: i64,
    /// In-flight reserved upload bytes from `storage_accounts`.
    #[serde(default)]
    pub reserved_bytes: i64,
    /// Remaining available storage bytes (`max(0, quota_bytes - used_bytes - reserved_bytes)`).
    #[serde(default = "default_storage_quota_bytes")]
    pub available_bytes: i64,
    /// Whether `used_bytes` covers every upload. `false` for an account whose
    /// earlier uploads are not counted yet: its usage is only a lower bound.
    #[serde(default)]
    pub usage_complete: bool,
}

impl UserQuota {
    /// Builds a [`UserQuota`] snapshot from entity counts and `storage_accounts` byte counters.
    pub fn with_storage_account(
        documents: i64,
        ai_chat_messages: i64,
        quota_bytes: i64,
        used_bytes: i64,
        reserved_bytes: i64,
    ) -> Self {
        let normalized_quota = quota_bytes.max(0);
        let normalized_used = used_bytes.max(0);
        let normalized_reserved = reserved_bytes.max(0);
        let available_bytes = normalized_quota
            .saturating_sub(normalized_used)
            .saturating_sub(normalized_reserved)
            .max(0);
        let max_documents = if available_bytes > 0 {
            MAXIMUM_USER_QUOTA.documents()
        } else {
            u32::try_from(documents.max(0)).unwrap_or(u32::MAX)
        };

        Self {
            documents,
            ai_chat_messages,
            max_documents,
            max_ai_chat_messages: MAXIMUM_USER_QUOTA.ai_chat_messages(),
            quota_bytes: normalized_quota,
            used_bytes: normalized_used,
            reserved_bytes: normalized_reserved,
            available_bytes,
            usage_complete: false,
        }
    }

    /// Says whether `used_bytes` covers every upload.
    pub fn with_usage_complete(self, usage_complete: bool) -> Self {
        Self {
            usage_complete,
            ..self
        }
    }
}

/// Stores a user's current entity counts prior to attaching `storage_accounts` bytes.
#[derive(Debug)]
pub struct CreateUserQuotaRequest {
    /// The user's total number of documents they have created.
    pub documents: i64,
    /// The user's total number of AI chat messages the user has sent.
    pub ai_chat_messages: i64,
}

impl From<CreateUserQuotaRequest> for UserQuota {
    fn from(request: CreateUserQuotaRequest) -> Self {
        Self::with_storage_account(
            request.documents,
            request.ai_chat_messages,
            DEFAULT_STORAGE_QUOTA_BYTES,
            0,
            0,
        )
    }
}

/// The maximum quota for creation of various entities.
pub struct MaximumUserQuota {
    pub(crate) documents: u32,
    pub(crate) ai_chat_messages: u32,
}

impl MaximumUserQuota {
    /// Get the maximum number of documents a user can create.
    pub fn documents(&self) -> u32 {
        self.documents
    }

    /// Get the maximum number of AI chat messages a user can send.
    pub fn ai_chat_messages(&self) -> u32 {
        self.ai_chat_messages
    }
}

/// Static entity ceiling for active 1 TB storage-backed accounts.
pub static MAXIMUM_USER_QUOTA: MaximumUserQuota = MaximumUserQuota {
    documents: UNLIMITED_ENTITY_QUOTA,
    ai_chat_messages: UNLIMITED_ENTITY_QUOTA,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_user_quota_reports_1tb_storage_without_10_doc_cap() {
        assert_eq!(DEFAULT_STORAGE_QUOTA_BYTES, 1_099_511_627_776);

        let quota = UserQuota::from(CreateUserQuotaRequest {
            documents: 25,
            ai_chat_messages: 42,
        });

        assert_eq!(quota.documents, 25);
        assert_eq!(quota.ai_chat_messages, 42);
        assert_eq!(quota.quota_bytes, DEFAULT_STORAGE_QUOTA_BYTES);
        assert_eq!(quota.used_bytes, 0);
        assert_eq!(quota.reserved_bytes, 0);
        assert_eq!(quota.available_bytes, DEFAULT_STORAGE_QUOTA_BYTES);
        assert_eq!(quota.max_documents, UNLIMITED_ENTITY_QUOTA);
        assert!(quota.max_documents > 10);
    }

    #[test]
    fn user_quota_reflects_storage_account_usage_and_exhaustion() {
        let active = UserQuota::with_storage_account(
            12,
            8,
            DEFAULT_STORAGE_QUOTA_BYTES,
            1_024 * 1_024,
            512 * 1_024,
        );
        assert_eq!(
            active.available_bytes,
            DEFAULT_STORAGE_QUOTA_BYTES - (1_024 * 1_024) - (512 * 1_024)
        );
        assert_eq!(active.max_documents, UNLIMITED_ENTITY_QUOTA);

        let exhausted = UserQuota::with_storage_account(
            14,
            8,
            DEFAULT_STORAGE_QUOTA_BYTES,
            DEFAULT_STORAGE_QUOTA_BYTES,
            1_024,
        );
        assert_eq!(exhausted.available_bytes, 0);
        assert_eq!(exhausted.max_documents, 14);
    }
}
