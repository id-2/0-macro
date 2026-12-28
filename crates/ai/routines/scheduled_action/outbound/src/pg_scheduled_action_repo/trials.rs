//! A preview's replay receipt, routine claim and history row commit together.
//! A replay never acquires a new claim, prepares a session or changes drafts.

use super::*;
use crate::pg_run_log::PgRunLog;
use scheduled_action_core::dry_run::{
    DefinitionDigest, DryRun, TrialAdmission, TrialMode, TrialReceipt, TrialRequest, TrialView,
};
use scheduled_action_core::run_lifecycle::{BeginRun, NewRun, RunKey};

pub(super) async fn claim(
    conn: &mut PgConnection,
    id: &Uuid,
    revision: ConfigurationRevision,
) -> Result<ClaimToken> {
    let token = ClaimToken::generate();
    let now = Utc::now();
    let claimed = sqlx::query!(
            r#"
            UPDATE scheduled_action
            SET claimed = $1, claim_token = $4, updated_at = now()
            WHERE id = $2
              AND configuration_revision = $5
              AND bot_id IS NOT NULL
              AND block_reasons <@ ARRAY[$6]
              AND (claimed IS NULL OR claimed < $3)
              AND NOT EXISTS (
                  SELECT 1 FROM account_user_links link JOIN accounts account ON account.id = link.account_id
                  WHERE account.status = 'closed'
                    AND (link.user_profile_id = scheduled_action.owner
                         OR link.rox_user_id = (SELECT p.rox_user_id FROM "User" p WHERE p.id = scheduled_action.owner))
              )
            "#,
            now,
            *id,
            now - MAX_ACTION_TIME,
            token.as_uuid(),
            revision.get(),
            BlockReason::AwaitingDryRun.as_str(),
        )
        .execute(conn)
        .await?;
    if claimed.rows_affected() == 0 {
        return Err(AlreadyRunningError { action_id: *id }.into());
    }
    Ok(token)
}

pub(super) async fn replay(
    conn: &mut PgConnection,
    id: Uuid,
    request: TrialRequest,
) -> Result<Option<Uuid>> {
    let previous = sqlx::query!(
        r#"
        SELECT run_id, revision FROM scheduled_action_trial
        WHERE action_id = $1 AND idempotency_key = $2
        "#,
        id,
        request.idempotency_key,
    )
    .fetch_optional(conn)
    .await?;
    match previous {
        Some(row) if row.revision != request.expected_revision.get() => {
            bail!(ActionPolicyError::UpdateConflict)
        }
        Some(row) => Ok(Some(row.run_id)),
        None => Ok(None),
    }
}

pub(super) async fn admit(
    pool: &PgPool,
    id: Uuid,
    request: TrialRequest,
    definition: DefinitionDigest,
    started_at: DateTime<Utc>,
) -> Result<TrialAdmission> {
    let mut tx = pool.begin().await?;
    // Serialize on the same row as edits. The next statement sees any receipt
    // committed by a simultaneous start that held this lock before us.
    let revision = sqlx::query_scalar!(
        "SELECT configuration_revision FROM scheduled_action WHERE id = $1 FOR UPDATE",
        id,
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ActionPolicyError::NotFound)?;
    if revision != request.expected_revision.get() {
        bail!(ActionPolicyError::UpdateConflict);
    }
    if let Some(run_id) = replay(&mut tx, id, request).await? {
        tx.commit().await?;
        return Ok(TrialAdmission::Replay(run_id));
    }

    let token = claim(&mut tx, &id, request.expected_revision).await?;
    let run_id = token.as_uuid();
    let run = NewRun {
        action_id: id,
        key: RunKey::Manual(run_id),
        run_id,
        started_at,
        dry_run: Some(DryRun {
            by_person: false,
            definition,
        }),
    };
    if PgRunLog::begin_on(&mut tx, run).await? != BeginRun::Started {
        bail!(ActionPolicyError::UpdateConflict);
    }
    sqlx::query!(
        r#"
        INSERT INTO scheduled_action_trial (action_id, idempotency_key, revision, run_id)
        VALUES ($1, $2, $3, $4)
        "#,
        id,
        request.idempotency_key,
        revision,
        run_id,
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(TrialAdmission::Started(token))
}

pub(super) async fn find(pool: &PgPool, id: Uuid, run: Option<Uuid>) -> Result<Option<TrialView>> {
    let trial = sqlx::query!(
        r#"
        SELECT t.run_id, t.revision, r.status, r.started_at, r.finished_at
        FROM scheduled_action_trial t
        JOIN scheduled_action_run r ON r.run_id = t.run_id AND r.action_id = t.action_id
        WHERE t.action_id = $1 AND r.dry_run
          AND t.run_id = COALESCE($2::uuid, (
            SELECT run_id FROM scheduled_action_trial
            WHERE action_id = $1 ORDER BY admitted_at DESC, run_id DESC LIMIT 1
          ))
        "#,
        id,
        run,
    )
    .fetch_optional(pool)
    .await?;
    trial
        .map(|t| {
            Ok(TrialView {
                receipt: TrialReceipt {
                    run_id: t.run_id,
                    revision: t.revision,
                    mode: TrialMode::DryRun,
                },
                status: t.status.parse().context("unknown trial run status")?,
                started_at: t.started_at,
                finished_at: t.finished_at,
                claim_expired: false,
                drafts: Vec::new(),
            })
        })
        .transpose()
}
