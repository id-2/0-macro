//! All writers serialize on the routine row, including a first open racing
//! an update from the list editor. There is no lock across validation or I/O
//! outside Postgres. Only the current revision is eligible for lazy creation.
use anyhow::Result;
use rox_uuid::Uuid;
use scheduled_action_core::flow::{
    FlowBinding, FlowLayoutUpdate, FlowOrder, FlowStepKind, InvalidFlow,
};
use scheduled_action_core::models::ActionPolicyError;
use serde_json::Value;
use sqlx::{PgConnection, PgPool};

#[cfg(test)]
mod test;

async fn lock_current(conn: &mut PgConnection, id: Uuid) -> Result<(i64, Value, bool)> {
    let row = sqlx::query!(
        r#"
        SELECT configuration_revision, task, enabled
        FROM scheduled_action
        WHERE id = $1
        FOR NO KEY UPDATE
        "#,
        id,
    )
    .fetch_optional(conn)
    .await?
    .ok_or(ActionPolicyError::NotFound)?;
    Ok((row.configuration_revision, row.task, row.enabled))
}

async fn load(conn: &mut PgConnection, id: Uuid, revision: i64) -> Result<Option<FlowBinding>> {
    let Some(row) = sqlx::query!(
        r#"
        SELECT f.layout_revision, f.positions,
               array_agg(n.node_id ORDER BY n.step_index) AS "node_ids!",
               array_agg(n.kind ORDER BY n.step_index) AS "kinds!"
        FROM scheduled_action_flow f
        JOIN scheduled_action_flow_node n USING (schedule_id, revision)
        WHERE f.schedule_id = $1 AND f.revision = $2
        GROUP BY f.schedule_id, f.revision
        "#,
        id,
        revision,
    )
    .fetch_optional(conn)
    .await?
    else {
        return Ok(None);
    };
    let step_kinds = row
        .kinds
        .iter()
        .map(|kind| match kind.as_str() {
            "agent" => Ok(FlowStepKind::Agent),
            "code" => Ok(FlowStepKind::Code),
            _ => Err(InvalidFlow),
        })
        .collect::<Result<_, _>>()?;
    Ok(Some(FlowBinding {
        schedule_id: id,
        revision,
        layout_revision: row.layout_revision,
        positions: serde_json::from_value(row.positions)?,
        node_ids: row.node_ids,
        step_kinds,
    }))
}

/// Called within the same transaction as the create or configuration write.
/// A collision is an invariant violation: never overwrite a historical map.
pub(super) async fn persist(conn: &mut PgConnection, binding: &FlowBinding) -> Result<()> {
    if !insert(conn, binding).await? {
        return Err(ActionPolicyError::UpdateConflict.into());
    }
    Ok(())
}

async fn insert(conn: &mut PgConnection, binding: &FlowBinding) -> Result<bool> {
    let kinds: Vec<_> = binding
        .step_kinds
        .iter()
        .map(|kind| match kind {
            FlowStepKind::Agent => "agent",
            FlowStepKind::Code => "code",
        })
        .collect();
    let positions = serde_json::to_value(&binding.positions)?;
    let inserted = sqlx::query!(
        r#"
        WITH created AS (
            INSERT INTO scheduled_action_flow (schedule_id, revision, positions)
            VALUES ($1, $2, $3)
            ON CONFLICT (schedule_id, revision) DO NOTHING
            RETURNING schedule_id, revision
        )
        INSERT INTO scheduled_action_flow_node (schedule_id, revision, step_index, node_id, kind)
        SELECT c.schedule_id, c.revision, (n.ordinality - 1)::smallint, n.node_id, n.kind
        FROM created c
        CROSS JOIN unnest($4::uuid[], $5::text[]) WITH ORDINALITY AS n(node_id, kind, ordinality)
        "#,
        binding.schedule_id,
        binding.revision,
        positions,
        &binding.node_ids[..],
        &kinds as &[&str],
    )
    .execute(conn)
    .await?;
    Ok(inserted.rows_affected() != 0)
}

async fn current(
    conn: &mut PgConnection,
    id: Uuid,
    revision: i64,
    task: &Value,
) -> Result<Option<FlowBinding>> {
    if let Some(binding) = load(conn, id, revision).await? {
        return Ok(Some(binding));
    }
    let binding = FlowBinding::initial(id, revision, task);
    if let Some(binding) = &binding
        && !insert(conn, binding).await?
    {
        // An idempotent backfill must use the already persisted IDs.
        return load(conn, id, revision).await;
    }
    Ok(binding)
}

pub(super) async fn open(
    pool: &PgPool,
    id: Uuid,
    requested: Option<i64>,
    update: Option<FlowLayoutUpdate>,
) -> Result<FlowBinding> {
    let mut tx = pool.begin().await?;
    let (revision, task, _) = lock_current(&mut tx, id).await?;
    let mut binding = match requested {
        Some(past) if past != revision => load(&mut tx, id, past).await?,
        _ => current(&mut tx, id, revision, &task).await?,
    }
    .ok_or(ActionPolicyError::NotFound)?;
    if let Some(update) = update {
        if binding.revision != revision {
            return Err(InvalidFlow.into());
        }
        let previous = binding.layout_revision;
        binding.apply_layout(update)?;
        let positions = serde_json::to_value(&binding.positions)?;
        let changed = sqlx::query!(
            r#"
            UPDATE scheduled_action_flow
            SET positions = $3, layout_revision = layout_revision + 1
            WHERE schedule_id = $1 AND revision = $2 AND layout_revision = $4
            "#,
            id,
            revision,
            positions,
            previous,
        )
        .execute(&mut *tx)
        .await?;
        if changed.rows_affected() != 1 {
            return Err(ActionPolicyError::UpdateConflict.into());
        }
    }
    tx.commit().await?;
    Ok(binding)
}

/// Recheck both versions after taking the lock, including when a concurrent
/// layout change did not advance the program revision.
pub(super) async fn prepare(
    conn: &mut PgConnection,
    id: Uuid,
    revision: i64,
    next: &Value,
    order: Option<&FlowOrder>,
) -> Result<Option<FlowBinding>> {
    let (base, task, enabled) = lock_current(conn, id).await?;
    let binding = current(conn, id, base, &task).await?;
    if let Some(order) = order {
        binding
            .as_ref()
            .ok_or(InvalidFlow)?
            .check_version(order.expected_revision, order.expected_layout_revision)?;
        // A routine can be switched on during validation. Only its locked
        // stored state is authoritative; a caller cannot claim it is paused.
        if enabled {
            return Err(ActionPolicyError::UpdateConflict.into());
        }
    }
    if base.checked_add(1) != Some(revision) {
        return Err(ActionPolicyError::UpdateConflict.into());
    }
    match binding {
        Some(binding) => Ok(Some(binding.successor(&task, next, order)?)),
        None => Ok(FlowBinding::initial(id, revision, next)),
    }
}
