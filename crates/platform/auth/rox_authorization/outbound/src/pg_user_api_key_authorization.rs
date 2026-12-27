//! PostgreSQL user API key authorization facts.

#[cfg(test)]
mod test;

use rox_user_id::user_id::RoxUserIdStr;
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use thiserror::Error;

use rox_authorization_core::{
    models::{AccountManagerCredential, ResolvedApiKeyUser},
    ports::UserApiKeyAuthorizationRepo,
};

/// Prefixes belonging exclusively to OmniRoute / Rox model inference Bearer keys.
///
/// Keys matching these prefixes must never authenticate against Rox application APIs
/// (`x-macro-user-api-key`) and are rejected before any database query.
const INFERENCE_KEY_PREFIXES: &[&str] =
    &["sk-rox-", "sk-or-", "rox_", "or-", "or_", "omni-", "omni_"];

/// Returns `true` when `raw_key` matches an OmniRoute inference API key prefix
/// (case-insensitive), excluding explicit Rox application key prefixes (`rox_app_`).
pub fn is_inference_api_key_format(raw_key: &str) -> bool {
    let trimmed = raw_key.trim();
    if trimmed
        .get(.."rox_app_".len())
        .is_some_and(|head| head.eq_ignore_ascii_case("rox_app_"))
    {
        return false;
    }

    INFERENCE_KEY_PREFIXES.iter().any(|prefix| {
        trimmed
            .get(..prefix.len())
            .is_some_and(|head| head.eq_ignore_ascii_case(prefix))
    })
}

/// SHA-256 of a raw user API key's UTF-8 bytes.
///
/// Must stay identical to `user_api_key::hash_key` and `bearer_token::hash_token`.
fn hash_user_api_key(api_key: &str) -> [u8; 32] {
    Sha256::digest(api_key.as_bytes()).into()
}

/// PostgreSQL facts required by user API key authorization policy.
#[derive(Clone, Debug)]
pub struct PgUserApiKeyAuthorizationRepo {
    pool: PgPool,
}

impl PgUserApiKeyAuthorizationRepo {
    /// Create a PostgreSQL user API key authorization repository.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

/// User API key authorizer backed by PostgreSQL.
pub type PgUserApiKeyAuthorizer =
    rox_authorization_core::user_api_key_authorizer::UserApiKeyAuthorizerService<
        PgUserApiKeyAuthorizationRepo,
    >;

/// PostgreSQL user API key authorization repository error.
#[derive(Debug, Error)]
pub enum PgUserApiKeyAuthorizationRepoError {
    /// A database operation failed.
    #[error("user api key authorization database operation failed")]
    Database(#[from] sqlx::Error),
    /// Persisted user data could not be represented as a Rox user identifier.
    #[error("invalid persisted user identity")]
    InvalidUserIdentity,
}

#[derive(Debug)]
struct ApiKeyUserRow {
    id: String,
    fusion_user_id: Option<uuid::Uuid>,
    organization_id: Option<i32>,
    account_manager_grant_id: Option<uuid::Uuid>,
    manager_user_id: Option<String>,
}

impl TryFrom<ApiKeyUserRow> for ResolvedApiKeyUser {
    type Error = PgUserApiKeyAuthorizationRepoError;

    fn try_from(row: ApiKeyUserRow) -> Result<Self, Self::Error> {
        let rox_user_id = RoxUserIdStr::try_from(row.id)
            .map_err(|_| PgUserApiKeyAuthorizationRepoError::InvalidUserIdentity)?;
        let fusion_user_id = row
            .fusion_user_id
            .ok_or(PgUserApiKeyAuthorizationRepoError::InvalidUserIdentity)?
            .to_string();
        let account_manager = match (row.account_manager_grant_id, row.manager_user_id) {
            (Some(grant_id), Some(manager_user_id)) => Some(AccountManagerCredential {
                grant_id,
                manager_user_id: RoxUserIdStr::try_from(manager_user_id)
                    .map_err(|_| PgUserApiKeyAuthorizationRepoError::InvalidUserIdentity)?,
            }),
            _ => None,
        };

        Ok(Self {
            rox_user_id,
            fusion_user_id,
            organization_id: row.organization_id,
            account_manager,
        })
    }
}

impl UserApiKeyAuthorizationRepo for PgUserApiKeyAuthorizationRepo {
    type Err = PgUserApiKeyAuthorizationRepoError;

    async fn find_key_owner(&self, api_key: &str) -> Result<Option<ResolvedApiKeyUser>, Self::Err> {
        if is_inference_api_key_format(api_key) {
            tracing::warn!("rejected inference key presented in x-macro-user-api-key");
            return Ok(None);
        }

        let key_hash = hash_user_api_key(api_key);
        // A manager credential acts as the managed account, so nothing past
        // this point can tell what that person keeps from the agent holding
        // it. While they keep anything, or let none of it reach an external
        // model, which every agent uses, the credential does not work.
        let row = sqlx::query_as!(
            ApiKeyUserRow,
            r#"
            SELECT
                u.id AS "id!",
                u.rox_user_id AS "fusion_user_id?",
                u."organizationId" AS "organization_id?",
                NULL::uuid AS "account_manager_grant_id?",
                NULL::text AS "manager_user_id?"
            FROM "UserApiKey" k
            JOIN "User" u ON u.id = k.user_id
            WHERE k.hash = $1
            UNION ALL
            SELECT
                u.id,
                u.rox_user_id,
                u."organizationId",
                g.id,
                g.manager_user_id
            FROM account_manager_grants g
            JOIN "User" u ON u.id = g.managed_user_id
            WHERE g.key_hash = $1
              AND g.status = 'active'
              AND NOT EXISTS (
                  SELECT 1 FROM agent_object_access_defaults preset
                  WHERE preset.agent_user_id = g.manager_user_id
                    AND preset.user_id = g.managed_user_id
                    AND (preset.level NOT IN ('read_content', 'modify') OR NOT preset.external_model)
              )
              AND NOT EXISTS (
                  SELECT 1 FROM agent_object_access_grants standing
                  WHERE standing.agent_user_id = g.manager_user_id
                    AND standing.user_id = g.managed_user_id
                    AND standing.task_id IS NULL
                    AND standing.revoked_at IS NULL
                    AND (standing.expires_at IS NULL OR standing.expires_at > now())
                    AND (
                        standing.level NOT IN ('read_content', 'modify')
                        OR NOT standing.external_model
                    )
              )
            "#,
            &key_hash[..],
        )
        .fetch_optional(&self.pool)
        .await?;

        row.map(ResolvedApiKeyUser::try_from).transpose()
    }

    async fn mark_account_manager_grant_used(&self, grant_id: uuid::Uuid) -> Result<(), Self::Err> {
        // Throttled, and skips a row another request is updating, so a busy
        // credential never queues its requests on the row lock.
        sqlx::query!(
            r#"
            UPDATE account_manager_grants
            SET last_used_at = now()
            WHERE id = (
                SELECT id FROM account_manager_grants
                WHERE id = $1
                  AND (last_used_at IS NULL OR last_used_at < now() - interval '1 minute')
                FOR UPDATE SKIP LOCKED
            )
            "#,
            grant_id,
        )
        .execute(&self.pool)
        .await?;

        Ok(())
    }
}

#[cfg(test)]
mod inference_key_guard_tests {
    use super::*;

    #[test]
    fn detects_all_inference_key_prefixes_case_insensitively() {
        for key in [
            "sk-rox-abc123",
            "SK-ROX-ABC123",
            "sk-or-abc123",
            "SK-OR-abc123",
            "rox_secret_123",
            "ROX_secret_123",
            "or-secret-123",
            "OR-secret-123",
            "or_secret_123",
            "OR_secret_123",
            "omni-secret-123",
            "OMNI-secret-123",
            "omni_secret_123",
            "OMNI_secret_123",
        ] {
            assert!(
                is_inference_api_key_format(key),
                "expected {key} to be classified as an inference key"
            );
        }

        for app_key in [
            "mak_authorization_test_secret",
            "rox_app_valid_app_key",
            "ROX_APP_valid_app_key",
            "rox_app_key",
            "app_key_123",
            "legacy_unprefixed_key",
        ] {
            assert!(
                !is_inference_api_key_format(app_key),
                "expected {app_key} NOT to be classified as an inference key"
            );
        }
    }

    #[tokio::test]
    async fn rejects_inference_keys_before_touching_database() {
        // Lazy pool pointed at an unreachable port: any SQL query would fail with a DB error.
        let pool = PgPool::connect_lazy("postgres://nobody@127.0.0.1:1/none")
            .expect("lazy pool creation must succeed");
        let repo = PgUserApiKeyAuthorizationRepo::new(pool);

        for inference_key in [
            "sk-rox-live-token",
            "sk-or-v1-token",
            "rox_personal_token",
            "ROX_personal_token",
            "or-token-123",
            "or_token_123",
            "omni-token-123",
            "omni_token_123",
        ] {
            let result = repo.find_key_owner(inference_key).await;
            assert!(
                matches!(result, Ok(None)),
                "inference key {inference_key} must return Ok(None) without querying Postgres, got {result:?}"
            );
        }
    }
}
