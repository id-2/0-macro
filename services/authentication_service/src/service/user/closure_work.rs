//! Ends what a closed account still has running: its inference keys, routines
//! and agent sessions.
//!
//! Closing commits first and this work follows over HTTP, so any part of it can
//! fail or be cut off by a restart. Each step leaves a receipt for the closure's
//! generation, and [`finish_due_closures`] repeats the steps without a
//! successful one.
//!
//! Only closures that [`expect_work`] marked are repeated. Accounts closed before
//! it existed keep what they have until an operator marks them too, because
//! ending work deletes it for good (`docs/runbooks/rox-owner-admin.md`).

#[cfg(test)]
mod test;

use std::collections::BTreeSet;

use chrono::{DateTime, Duration, Utc};
use rootcause::Report;
use rox_user_id::user_id::RoxUserIdStr;
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::delete_user::{
    ERASURE_OUTCOME_ERASED, ERASURE_OUTCOME_FAILED, ERASURE_OUTCOME_RETAINED, UserDeletionGateway,
};
use crate::service::account_lifecycle::{LifecycleError, erasure_receipts, record_erasure_receipt};

/// How long after a closure, or after the last attempt at its work, the sweep
/// waits before it steps in: the request that closed the account does it first.
const RETRY_AFTER: Duration = Duration::minutes(10);
/// Closures one sweep works through, the longest untried first.
const SWEEP_LIMIT: i64 = 20;

/// Work a closure ends. Keys go first because the rest can take minutes. The
/// names differ from the erasure's receipts: erasure repeats these steps itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    InferenceKeys,
    ScheduledActions,
    AgentSessions,
}

impl Step {
    const ALL: [Self; 3] = [
        Self::InferenceKeys,
        Self::ScheduledActions,
        Self::AgentSessions,
    ];

    const fn receipt(self) -> &'static str {
        match self {
            Self::InferenceKeys => "closure_inference_keys",
            Self::ScheduledActions => "closure_scheduled_actions",
            Self::AgentSessions => "closure_agent_sessions",
        }
    }
}

/// What revoking an account's inference keys came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeysRevoked {
    /// Every key the account had is revoked.
    All,
    /// This deployment issues no inference keys.
    NotIssued,
}

/// Revokes a closed account's personal inference keys.
pub trait InferenceKeyRevoker: Send + Sync {
    /// Revoke every key of `account`; keys already revoked are fine.
    fn revoke_all(&self, account: Uuid)
    -> impl Future<Output = Result<KeysRevoked, Report>> + Send;
}

/// Whether a closure has nothing left running.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClosureWork {
    /// Every step has succeeded.
    Finished,
    /// Some step failed; the sweep repeats it.
    Unfinished,
    /// The account isn't closed at this generation any more. Nothing was ended
    /// after that was seen.
    Superseded,
}

/// Marks every step as still to be done, in the transaction that closes the
/// account, so the sweep finds the closure even if nothing else runs.
pub(crate) async fn expect_work(
    conn: &mut PgConnection,
    account: Uuid,
    generation: i64,
) -> Result<(), LifecycleError> {
    for step in Step::ALL {
        record_erasure_receipt(
            conn,
            account,
            generation,
            step.receipt(),
            ERASURE_OUTCOME_FAILED,
            Some("not started"),
        )
        .await?;
    }
    Ok(())
}

/// Whether some step of the closure at `generation` hasn't succeeded yet. A
/// restore has to wait for it: the sweep leaves restored accounts alone, so the
/// step would never run and its keys would stay valid.
pub(crate) async fn work_unfinished(
    conn: &mut PgConnection,
    account: Uuid,
    generation: i64,
) -> Result<bool, sqlx::Error> {
    let steps = Step::ALL.map(Step::receipt);
    sqlx::query_scalar(
        "SELECT EXISTS (
             SELECT 1 FROM account_erasure_receipt
             WHERE account_id = $1 AND generation = $2
               AND service = ANY($3) AND outcome = 'failed')",
    )
    .bind(account)
    .bind(generation)
    .bind(steps.as_slice())
    .fetch_one(conn)
    .await
}

/// Runs the steps of the closure at `generation` that haven't succeeded yet. A
/// step that fails doesn't keep the others from running.
#[tracing::instrument(
    name = "account_closure.finish",
    skip_all,
    fields(account_id = %account, generation, outcome = tracing::field::Empty),
    err
)]
pub async fn finish_closure(
    db: &PgPool,
    gateway: &impl UserDeletionGateway,
    keys: &impl InferenceKeyRevoker,
    account: Uuid,
    generation: i64,
) -> Result<ClosureWork, LifecycleError> {
    let done: BTreeSet<String> = erasure_receipts(db, account, generation)
        .await?
        .into_iter()
        .filter(|receipt| receipt.outcome != ERASURE_OUTCOME_FAILED)
        .map(|receipt| receipt.service)
        .collect();
    let mut work = ClosureWork::Finished;
    for step in Step::ALL {
        if done.contains(step.receipt()) {
            continue;
        }
        // Ending work deletes it for good. The closure is held until the step is
        // over, so a restore comes before it or after it, never during it.
        let mut tx = db.begin().await?;
        if !hold_closure(&mut tx, account, generation).await? {
            work = ClosureWork::Superseded;
            break;
        }
        let outcome = match run(step, db, gateway, keys, account).await {
            Ok(outcome) => outcome,
            Err(error) => {
                tracing::error!(error = ?error, step = step.receipt(), "a closed account still has work running");
                work = ClosureWork::Unfinished;
                ERASURE_OUTCOME_FAILED
            }
        };
        record_erasure_receipt(&mut tx, account, generation, step.receipt(), outcome, None).await?;
        tx.commit().await?;
    }
    tracing::Span::current().record("outcome", tracing::field::debug(work));
    Ok(work)
}

async fn run(
    step: Step,
    db: &PgPool,
    gateway: &impl UserDeletionGateway,
    keys: &impl InferenceKeyRevoker,
    account: Uuid,
) -> Result<&'static str, Report> {
    if step == Step::InferenceKeys {
        return Ok(match keys.revoke_all(account).await? {
            KeysRevoked::All => ERASURE_OUTCOME_ERASED,
            KeysRevoked::NotIssued => ERASURE_OUTCOME_RETAINED,
        });
    }
    let mut failed = None;
    for profile in profiles(db, account).await? {
        let ended = match step {
            Step::ScheduledActions => gateway.delete_scheduled_actions(&profile).await,
            _ => gateway.delete_agent_sessions(&profile).await,
        };
        failed = ended.err().or(failed);
    }
    failed.map_or(Ok(ERASURE_OUTCOME_ERASED), Err)
}

/// Every profile that acts for `account`: the linked ones, and the others of
/// the same sign-ins, which have no link of their own.
async fn profiles(db: &PgPool, account: Uuid) -> Result<Vec<RoxUserIdStr<'static>>, Report> {
    let ids: Vec<String> = sqlx::query_scalar(
        r#"SELECT user_profile_id FROM account_user_links WHERE account_id = $1
           UNION
           SELECT p.id
           FROM account_user_links l JOIN "User" p ON p.rox_user_id = l.rox_user_id
           WHERE l.account_id = $1"#,
    )
    .bind(account)
    .fetch_all(db)
    .await?;
    // Stored ids that differ only in case are one canonical id.
    let mut profiles: Vec<RoxUserIdStr<'static>> = Vec::with_capacity(ids.len());
    for id in ids {
        let profile = match RoxUserIdStr::try_from(id) {
            Ok(profile) => profile,
            // Nothing can be owned by an id no service parses.
            Err(error) => {
                tracing::warn!(error = ?error, "skipping an unparsable profile id");
                continue;
            }
        };
        if !profiles
            .iter()
            .any(|known| known.as_ref() == profile.as_ref())
        {
            profiles.push(profile);
        }
    }
    Ok(profiles)
}

/// Whether the account is still closed at `generation`. If so, it can't be
/// restored until the transaction ends.
async fn hold_closure(
    conn: &mut PgConnection,
    account: Uuid,
    generation: i64,
) -> Result<bool, sqlx::Error> {
    let held: Option<i32> = sqlx::query_scalar(
        "SELECT 1
         FROM account_closure c JOIN accounts a ON a.id = c.account_id
         WHERE c.account_id = $1 AND c.generation = $2
           AND c.state = 'closed' AND a.status = 'closed'
         FOR SHARE OF c",
    )
    .bind(account)
    .bind(generation)
    .fetch_optional(conn)
    .await?;
    Ok(held.is_some())
}

/// One sweep over the marked closures whose work isn't finished. Every step can be
/// repeated, so replicas that sweep at the same moment only do it twice.
#[tracing::instrument(
    name = "account_closure.finish_due",
    skip_all,
    fields(due = tracing::field::Empty, finished = tracing::field::Empty),
    err
)]
pub async fn finish_due_closures(
    db: &PgPool,
    gateway: &impl UserDeletionGateway,
    keys: &impl InferenceKeyRevoker,
    now: DateTime<Utc>,
) -> Result<usize, LifecycleError> {
    let steps = Step::ALL.map(Step::receipt);
    let due: Vec<(Uuid, i64)> = sqlx::query_as(
        "SELECT c.account_id, c.generation
         FROM account_closure c
         CROSS JOIN LATERAL (
             SELECT count(*) FILTER (WHERE r.outcome = 'failed') AS unfinished,
                    max(r.recorded_at) AS tried_at
             FROM account_erasure_receipt r
             WHERE r.account_id = c.account_id AND r.generation = c.generation
               AND r.service = ANY($2)
         ) tried
         WHERE c.state = 'closed'
           AND tried.unfinished > 0
           AND tried.tried_at <= $1
         ORDER BY tried.tried_at, c.account_id
         LIMIT $3",
    )
    .bind(now - RETRY_AFTER)
    .bind(steps.as_slice())
    .bind(SWEEP_LIMIT)
    .fetch_all(db)
    .await?;
    let span = tracing::Span::current();
    span.record("due", due.len());
    let mut finished = 0;
    for (account, generation) in due {
        // The step's own span has the error; the next closure still gets its turn.
        if let Ok(ClosureWork::Finished) =
            finish_closure(db, gateway, keys, account, generation).await
        {
            finished += 1;
        }
    }
    span.record("finished", finished);
    Ok(finished)
}
