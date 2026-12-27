//! Gives a person the storage of the plan they are on.

use sqlx::PgExecutor;
use uuid::Uuid;

#[cfg(test)]
mod test;

/// Raises `account_id`'s personal storage to what the owner set for their
/// plan, bought or assigned. Storage already given is never taken back, and
/// without a value from the owner nothing changes.
pub(crate) async fn raise_to_plan(
    db: impl PgExecutor<'_>,
    account_id: Uuid,
) -> Result<bool, sqlx::Error> {
    sqlx::query(
        "UPDATE storage_accounts s
         SET quota_bytes = t.storage_quota_bytes, version = s.version + 1, updated_at = now()
         FROM owner_effective_entitlement($1, now()) e
         JOIN owner_plan_terms t
           ON t.tier = CASE e.plan_tier WHEN 'rox_pilot' THEN 'free' ELSE e.plan_tier END
         WHERE s.owner_kind = 'account' AND s.owner_id = $1
           AND s.quota_bytes < t.storage_quota_bytes",
    )
    .bind(account_id)
    .execute(db)
    .await
    .map(|updated| updated.rows_affected() > 0)
}
