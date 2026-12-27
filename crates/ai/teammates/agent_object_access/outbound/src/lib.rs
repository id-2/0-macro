//! Graded agent access in RoxDB. A request's answer and the grant it makes
//! commit together.
use agent_object_access_core::{
    models::{
        AccessLevel, AccessRequest, AgentDefault, Answer, Denial, DenyReason, FragmentSelector,
        Grant, ObjectKind, ObjectRef, RequestStatus,
    },
    ports::{AccessError, AccessRepository, Holdings},
};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use rox_user_id::{cowlike::CowLike, user_id::RoxUserIdStr};
use sqlx::{PgPool, Postgres, Transaction, types::Json};
use uuid::Uuid;

pub mod contents;
pub mod tasks;

#[cfg(test)]
mod test;

/// Graded agent access in RoxDB.
pub struct PgAccessRepository {
    pool: PgPool,
}

impl PgAccessRepository {
    /// Store in `pool`.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    /// A transaction no statement or lock wait can hold for long.
    async fn bounded_transaction(&self) -> Result<Transaction<'static, Postgres>, AccessError> {
        let mut transaction = self.pool.begin().await.map_err(database_error)?;
        sqlx::query!("SET LOCAL statement_timeout = '5s'")
            .execute(&mut *transaction)
            .await
            .map_err(database_error)?;
        sqlx::query!("SET LOCAL lock_timeout = '2s'")
            .execute(&mut *transaction)
            .await
            .map_err(database_error)?;
        Ok(transaction)
    }
}

/// Logs the error's SQLSTATE only: a database message can quote row values.
fn database_error(error: sqlx::Error) -> AccessError {
    let code = error
        .as_database_error()
        .and_then(|error| error.code())
        .map(|code| code.into_owned());
    tracing::warn!(
        code = code.as_deref().unwrap_or("none"),
        "agent object access database error"
    );
    AccessError::Unavailable
}

/// A unique index refused the write: a concurrent change won.
fn conflict_or_database_error(error: sqlx::Error) -> AccessError {
    if error
        .as_database_error()
        .is_some_and(|error| error.is_unique_violation())
    {
        AccessError::Conflict
    } else {
        database_error(error)
    }
}

fn corrupt(what: &str) -> AccessError {
    tracing::warn!(what, "agent object access row unreadable");
    AccessError::Unavailable
}

fn user(id: String) -> Result<RoxUserIdStr<'static>, AccessError> {
    RoxUserIdStr::parse_from_str(&id)
        .map(CowLike::into_owned)
        .map_err(|_| corrupt("user id"))
}

fn kind(text: &str) -> Result<ObjectKind, AccessError> {
    ObjectKind::parse(text).ok_or_else(|| corrupt("object kind"))
}

fn level(text: &str) -> Result<AccessLevel, AccessError> {
    AccessLevel::parse(text).ok_or_else(|| corrupt("level"))
}

fn fragment(value: Option<Json<FragmentSelector>>) -> Option<FragmentSelector> {
    value.map(|Json(fragment)| fragment)
}

struct GrantRow {
    id: Uuid,
    agent_user_id: String,
    user_id: String,
    object_kind: String,
    object_id: String,
    level: String,
    fragment: Option<Json<FragmentSelector>>,
    external_model: bool,
    task_id: Option<Uuid>,
    request_id: Option<Uuid>,
    created_at: DateTime<Utc>,
    expires_at: Option<DateTime<Utc>>,
}

impl TryFrom<GrantRow> for Grant {
    type Error = AccessError;

    fn try_from(row: GrantRow) -> Result<Self, AccessError> {
        Ok(Self {
            id: row.id,
            agent: user(row.agent_user_id)?,
            owner: user(row.user_id)?,
            object: ObjectRef {
                kind: kind(&row.object_kind)?,
                id: row.object_id,
            },
            level: level(&row.level)?,
            fragment: fragment(row.fragment),
            external_model: row.external_model,
            task: row.task_id,
            request: row.request_id,
            created_at: row.created_at,
            expires_at: row.expires_at,
        })
    }
}

struct RequestRow {
    id: Uuid,
    agent_user_id: String,
    user_id: String,
    object_kind: String,
    object_id: String,
    level: String,
    fragment: Option<Json<FragmentSelector>>,
    external_model: bool,
    task_id: Uuid,
    reason: String,
    fragment_digest: Option<Vec<u8>>,
    status: String,
    answered_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
    expires_at: DateTime<Utc>,
}

impl TryFrom<RequestRow> for AccessRequest {
    type Error = AccessError;

    fn try_from(row: RequestRow) -> Result<Self, AccessError> {
        Ok(Self {
            id: row.id,
            agent: user(row.agent_user_id)?,
            owner: user(row.user_id)?,
            object: ObjectRef {
                kind: kind(&row.object_kind)?,
                id: row.object_id,
            },
            level: level(&row.level)?,
            fragment: fragment(row.fragment),
            external_model: row.external_model,
            task: row.task_id,
            reason: row.reason,
            fragment_digest: row.fragment_digest,
            status: RequestStatus::parse(&row.status).ok_or_else(|| corrupt("status"))?,
            answered_at: row.answered_at,
            created_at: row.created_at,
            expires_at: row.expires_at,
        })
    }
}

async fn insert_grant(
    transaction: &mut Transaction<'static, Postgres>,
    grant: &Grant,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        r#"
        INSERT INTO agent_object_access_grants (
            id, agent_user_id, user_id, object_kind, object_id, level, fragment,
            external_model, task_id, request_id, created_at, expires_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
        "#,
        grant.id,
        grant.agent.as_ref(),
        grant.owner.as_ref(),
        grant.object.kind.as_str(),
        grant.object.id,
        grant.level.as_str(),
        grant.fragment.as_ref().map(Json) as Option<Json<&FragmentSelector>>,
        grant.external_model,
        grant.task,
        grant.request,
        grant.created_at,
        grant.expires_at,
    )
    .execute(&mut **transaction)
    .await?;
    Ok(())
}

#[async_trait]
impl AccessRepository for PgAccessRepository {
    async fn holdings(
        &self,
        agent: &RoxUserIdStr<'_>,
        owner: &RoxUserIdStr<'_>,
        object: &ObjectRef,
        task: Option<Uuid>,
    ) -> Result<Holdings, AccessError> {
        // One snapshot: a default and a grant changed between two reads must
        // never combine into access neither state allowed.
        let mut transaction = self.pool.begin().await.map_err(database_error)?;
        sqlx::query!("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
            .execute(&mut *transaction)
            .await
            .map_err(database_error)?;
        sqlx::query!("SET LOCAL statement_timeout = '5s'")
            .execute(&mut *transaction)
            .await
            .map_err(database_error)?;
        let default = sqlx::query!(
            r#"
            SELECT level, external_model
            FROM agent_object_access_defaults
            WHERE agent_user_id = $1 AND user_id = $2 AND object_kind = $3
            "#,
            agent.as_ref(),
            owner.as_ref(),
            object.kind.as_str(),
        )
        .fetch_optional(&mut *transaction)
        .await
        .map_err(database_error)?
        .map(|row| {
            Ok(AgentDefault {
                agent: agent.clone().into_owned(),
                owner: owner.clone().into_owned(),
                kind: object.kind,
                level: level(&row.level)?,
                external_model: row.external_model,
            })
        })
        .transpose()?;
        // The standing grant, then the task's, sort first, so the cap never
        // drops them; other tasks' grants only explain a refusal.
        let grants = sqlx::query_as!(
            GrantRow,
            r#"
            SELECT id, agent_user_id, user_id, object_kind, object_id, level,
                   fragment AS "fragment: Json<FragmentSelector>",
                   external_model, task_id, request_id, created_at, expires_at
            FROM agent_object_access_grants
            WHERE agent_user_id = $1 AND user_id = $2 AND object_kind = $3 AND object_id = $4
              AND revoked_at IS NULL
              AND (expires_at IS NULL OR expires_at > now())
            ORDER BY task_id IS NULL DESC, task_id = $5 DESC NULLS LAST, id DESC
            LIMIT 500
            "#,
            agent.as_ref(),
            owner.as_ref(),
            object.kind.as_str(),
            object.id,
            task,
        )
        .fetch_all(&mut *transaction)
        .await
        .map_err(database_error)?
        .into_iter()
        .map(Grant::try_from)
        .collect::<Result<Vec<_>, _>>()?;
        transaction.commit().await.map_err(database_error)?;
        Ok(Holdings { default, grants })
    }

    async fn defaults_of(
        &self,
        owner: &RoxUserIdStr<'_>,
        limit: i64,
    ) -> Result<Vec<AgentDefault>, AccessError> {
        sqlx::query!(
            r#"
            SELECT agent_user_id, object_kind, level, external_model
            FROM agent_object_access_defaults
            WHERE user_id = $1
            ORDER BY agent_user_id, object_kind
            LIMIT $2
            "#,
            owner.as_ref(),
            limit,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(database_error)?
        .into_iter()
        .map(|row| {
            Ok(AgentDefault {
                agent: user(row.agent_user_id)?,
                owner: owner.clone().into_owned(),
                kind: kind(&row.object_kind)?,
                level: level(&row.level)?,
                external_model: row.external_model,
            })
        })
        .collect()
    }

    async fn grants_of(
        &self,
        owner: &RoxUserIdStr<'_>,
        limit: i64,
    ) -> Result<Vec<Grant>, AccessError> {
        sqlx::query_as!(
            GrantRow,
            r#"
            SELECT id, agent_user_id, user_id, object_kind, object_id, level,
                   fragment AS "fragment: Json<FragmentSelector>",
                   external_model, task_id, request_id, created_at, expires_at
            FROM (
                -- OFFSET 0 keeps the planner from walking everyone's grants
                -- newest first until it has met $2 of this person's.
                SELECT * FROM agent_object_access_grants
                WHERE user_id = $1
                  AND revoked_at IS NULL
                  AND (expires_at IS NULL OR expires_at > now())
                OFFSET 0
            ) own
            ORDER BY id DESC
            LIMIT $2
            "#,
            owner.as_ref(),
            limit,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(database_error)?
        .into_iter()
        .map(Grant::try_from)
        .collect()
    }

    async fn set_default(&self, default: &AgentDefault) -> Result<(), AccessError> {
        sqlx::query!(
            r#"
            INSERT INTO agent_object_access_defaults (
                agent_user_id, user_id, object_kind, level, external_model
            )
            VALUES ($1, $2, $3, $4, $5)
            ON CONFLICT (agent_user_id, user_id, object_kind) DO UPDATE
            SET level = EXCLUDED.level,
                external_model = EXCLUDED.external_model,
                updated_at = now()
            "#,
            default.agent.as_ref(),
            default.owner.as_ref(),
            default.kind.as_str(),
            default.level.as_str(),
            default.external_model,
        )
        .execute(&self.pool)
        .await
        .map_err(database_error)?;
        Ok(())
    }

    async fn set_standing(&self, grant: &Grant, now: DateTime<Utc>) -> Result<(), AccessError> {
        if grant.task.is_some() || grant.request.is_some() {
            return Err(AccessError::Invalid(
                "a standing level has no task or request".to_owned(),
            ));
        }
        let mut transaction = self.bounded_transaction().await?;
        sqlx::query!(
            r#"
            UPDATE agent_object_access_grants
            SET revoked_at = $5
            WHERE agent_user_id = $1 AND user_id = $2 AND object_kind = $3 AND object_id = $4
              AND task_id IS NULL AND revoked_at IS NULL
            "#,
            grant.agent.as_ref(),
            grant.owner.as_ref(),
            grant.object.kind.as_str(),
            grant.object.id,
            now,
        )
        .execute(&mut *transaction)
        .await
        .map_err(database_error)?;
        // Judged after the lock wait: an already expired replacement must not
        // revoke the level it replaces. Dropping the transaction rolls back.
        if grant
            .expires_at
            .is_some_and(|expires| expires <= Utc::now())
        {
            return Err(AccessError::Invalid(
                "a grant must expire in the future".to_owned(),
            ));
        }
        insert_grant(&mut transaction, grant)
            .await
            .map_err(conflict_or_database_error)?;
        transaction.commit().await.map_err(database_error)
    }

    async fn revoke(
        &self,
        owner: &RoxUserIdStr<'_>,
        grant: Uuid,
        now: DateTime<Utc>,
    ) -> Result<bool, AccessError> {
        let revoked = sqlx::query!(
            r#"
            UPDATE agent_object_access_grants
            SET revoked_at = $3
            WHERE id = $1 AND user_id = $2 AND revoked_at IS NULL
            "#,
            grant,
            owner.as_ref(),
            now,
        )
        .execute(&self.pool)
        .await
        .map_err(database_error)?;
        Ok(revoked.rows_affected() == 1)
    }

    async fn open_request(
        &self,
        request: &AccessRequest,
        now: DateTime<Utc>,
    ) -> Result<(), AccessError> {
        let mut transaction = self.bounded_transaction().await?;
        // A lapsed ask must not block a new one.
        sqlx::query!(
            r#"
            UPDATE agent_object_access_requests
            SET status = 'expired'
            WHERE agent_user_id = $1 AND user_id = $7 AND object_kind = $2 AND object_id = $3
              AND level = $4 AND task_id = $5 AND status = 'open' AND expires_at <= $6
            "#,
            request.agent.as_ref(),
            request.object.kind.as_str(),
            request.object.id,
            request.level.as_str(),
            request.task,
            now,
            request.owner.as_ref(),
        )
        .execute(&mut *transaction)
        .await
        .map_err(database_error)?;
        let inserted = sqlx::query!(
            r#"
            INSERT INTO agent_object_access_requests (
                id, agent_user_id, user_id, object_kind, object_id, level, fragment,
                external_model, task_id, reason, status, created_at, expires_at,
                fragment_digest
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, 'open', $11, $12, $13)
            ON CONFLICT (agent_user_id, user_id, object_kind, object_id, level, task_id)
                WHERE status = 'open'
            DO NOTHING
            "#,
            request.id,
            request.agent.as_ref(),
            request.owner.as_ref(),
            request.object.kind.as_str(),
            request.object.id,
            request.level.as_str(),
            request.fragment.as_ref().map(Json) as Option<Json<&FragmentSelector>>,
            request.external_model,
            request.task,
            request.reason,
            request.created_at,
            request.expires_at,
            request.fragment_digest,
        )
        .execute(&mut *transaction)
        .await
        .map_err(database_error)?;
        if inserted.rows_affected() == 0 {
            return Err(AccessError::Conflict);
        }
        transaction.commit().await.map_err(database_error)
    }

    async fn request_of_agent(
        &self,
        agent: &RoxUserIdStr<'_>,
        request: Uuid,
    ) -> Result<Option<AccessRequest>, AccessError> {
        sqlx::query_as!(
            RequestRow,
            r#"
            SELECT id, agent_user_id, user_id, object_kind, object_id, level,
                   fragment AS "fragment: Json<FragmentSelector>",
                   external_model, task_id, reason, fragment_digest, status, answered_at,
                   created_at, expires_at
            FROM agent_object_access_requests
            WHERE id = $1 AND agent_user_id = $2
            "#,
            request,
            agent.as_ref(),
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(database_error)?
        .map(AccessRequest::try_from)
        .transpose()
    }

    async fn open_requests_for(
        &self,
        owner: &RoxUserIdStr<'_>,
        now: DateTime<Utc>,
        limit: i64,
    ) -> Result<Vec<AccessRequest>, AccessError> {
        sqlx::query_as!(
            RequestRow,
            r#"
            SELECT id, agent_user_id, user_id, object_kind, object_id, level,
                   fragment AS "fragment: Json<FragmentSelector>",
                   external_model, task_id, reason, fragment_digest, status, answered_at,
                   created_at, expires_at
            FROM agent_object_access_requests
            WHERE user_id = $1 AND status = 'open' AND expires_at > $2
            ORDER BY created_at DESC
            LIMIT $3
            "#,
            owner.as_ref(),
            now,
            limit,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(database_error)?
        .into_iter()
        .map(AccessRequest::try_from)
        .collect()
    }

    async fn answer(
        &self,
        owner: &RoxUserIdStr<'_>,
        request: Uuid,
        answer: Answer,
        now: DateTime<Utc>,
    ) -> Result<AccessRequest, AccessError> {
        let mut transaction = self.bounded_transaction().await?;
        let row = sqlx::query_as!(
            RequestRow,
            r#"
            SELECT id, agent_user_id, user_id, object_kind, object_id, level,
                   fragment AS "fragment: Json<FragmentSelector>",
                   external_model, task_id, reason, fragment_digest, status, answered_at,
                   created_at, expires_at
            FROM agent_object_access_requests
            WHERE id = $1 AND user_id = $2
            FOR UPDATE
            "#,
            request,
            owner.as_ref(),
        )
        .fetch_optional(&mut *transaction)
        .await
        .map_err(database_error)?
        .ok_or(AccessError::NotFound)?;
        let mut asked = AccessRequest::try_from(row)?;
        // Judge expiry once the row is locked, not when the call began.
        let now = now.max(Utc::now());
        if asked.status_at(now) != RequestStatus::Open {
            return Err(AccessError::Conflict);
        }
        if let Answer::Approve {
            expires_at: Some(expires),
        } = answer
            && expires <= now
        {
            return Err(AccessError::Invalid(
                "a grant must expire in the future".to_owned(),
            ));
        }
        let status = match answer {
            Answer::Approve { .. } => RequestStatus::Approved,
            Answer::Deny => RequestStatus::Denied,
        };
        sqlx::query!(
            r#"
            UPDATE agent_object_access_requests
            SET status = $2, answered_at = $3
            WHERE id = $1
            "#,
            request,
            status.as_str(),
            now,
        )
        .execute(&mut *transaction)
        .await
        .map_err(database_error)?;
        asked.status = status;
        asked.answered_at = Some(now);
        if let Answer::Approve { expires_at } = answer {
            insert_grant(
                &mut transaction,
                &Grant::for_request(&asked, now, expires_at),
            )
            .await
            .map_err(database_error)?;
        }
        transaction.commit().await.map_err(database_error)?;
        Ok(asked)
    }

    async fn record_denial(&self, denial: &Denial) -> Result<(), AccessError> {
        sqlx::query!(
            r#"
            INSERT INTO agent_object_access_denials (
                id, agent_user_id, user_id, object_kind, object_id, need, reason, task_id,
                decided_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
            "#,
            denial.id,
            denial.agent.as_ref(),
            denial.owner.as_ref(),
            denial.object.kind.as_str(),
            denial.object.id,
            denial.need,
            denial.reason.as_str(),
            denial.task,
            denial.decided_at,
        )
        .execute(&self.pool)
        .await
        .map_err(database_error)?;
        Ok(())
    }

    async fn denials_for(
        &self,
        owner: &RoxUserIdStr<'_>,
        limit: i64,
    ) -> Result<Vec<Denial>, AccessError> {
        sqlx::query!(
            r#"
            SELECT id, agent_user_id, user_id, object_kind, object_id, need, reason, task_id,
                   decided_at
            FROM agent_object_access_denials
            WHERE user_id = $1
            ORDER BY decided_at DESC
            LIMIT $2
            "#,
            owner.as_ref(),
            limit,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(database_error)?
        .into_iter()
        .map(|row| {
            Ok(Denial {
                id: row.id,
                agent: user(row.agent_user_id)?,
                owner: user(row.user_id)?,
                object: ObjectRef {
                    kind: kind(&row.object_kind)?,
                    id: row.object_id,
                },
                need: row.need,
                reason: DenyReason::parse(&row.reason).ok_or_else(|| corrupt("reason"))?,
                task: row.task_id,
                decided_at: row.decided_at,
            })
        })
        .collect()
    }
}
