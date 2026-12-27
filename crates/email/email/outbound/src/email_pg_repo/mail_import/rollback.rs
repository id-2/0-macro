//! Storage steps of an import rollback. The domain decides what is unchanged.
use super::{begin, begin_read, database, infrastructure, locked_job, read_job, state};
use email_core::mail_import::{ImportError, models::*, rollback::*};
use rox_user_id::user_id::RoxUserIdStr;
use sqlx::{PgConnection, PgPool};
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

/// A message this job created whose outcome is not recorded yet.
struct Undecided {
    ordinal: i32,
    key: String,
    entry: serde_json::Value,
    message_id: Uuid,
    thread_id: Uuid,
}

struct FactRow {
    message_id: Uuid,
    provider_id: Option<String>,
    is_starred: bool,
    labels: Vec<String>,
    in_use: bool,
}

async fn undecided(
    conn: &mut PgConnection,
    id: Uuid,
    after: i32,
    limit: i64,
) -> Result<Vec<Undecided>, ImportError> {
    sqlx::query_as!(
        Undecided,
        r#"
        SELECT i.ordinal, i.key,
            COALESCE(i.frozen_entry, j.manifest->'entries'->(i.ordinal - 1)) AS "entry!",
            i.message_id AS "message_id!", i.thread_id AS "thread_id!"
        FROM email_import_items i JOIN email_import_jobs j ON j.id = i.job_id
        WHERE i.job_id = $1 AND i.ordinal > $2 AND i.state = 'imported'
            AND NOT i.already_present AND i.rollback IS NULL
        ORDER BY i.ordinal LIMIT $3
        "#,
        id,
        after,
        limit,
    )
    .fetch_all(&mut *conn)
    .await
    .map_err(database)
}

/// Read what became of the messages. A deleted message has no row.
#[tracing::instrument(name = "mail_import.rollback_facts", skip_all, fields(messages = items.len()))]
async fn facts(
    conn: &mut PgConnection,
    target: Uuid,
    items: &[Undecided],
) -> Result<HashMap<Uuid, (String, ImportedMessageFacts)>, ImportError> {
    let adopted = adopted(conn, target, items).await?;
    let messages: Vec<_> = items.iter().map(|item| item.message_id).collect();
    let threads: Vec<_> = items.iter().map(|item| item.thread_id).collect();
    // Every probe is correlated, so a bounded batch never hashes a mail table.
    // Type and ID are paired as equalities: with `= ANY` on both, stale
    // statistics make the planner read every row of a type per message.
    let rows = sqlx::query_as!(
        FactRow,
        r#"
        SELECT m.id AS "message_id!", m.provider_id, m.is_starred AS "is_starred!",
            ARRAY(
                SELECT l.provider_label_id
                FROM email_effective_message_labels e
                CROSS JOIN LATERAL (
                    SELECT provider_label_id FROM email_labels WHERE id = e.label_id OFFSET 0
                ) l
                WHERE e.message_id = m.id
            ) AS "labels!",
            (
                m.thread_id <> item.thread_id
                OR t.project_id IS NOT NULL
                OR EXISTS (SELECT 1 FROM email_messages o WHERE o.thread_id = t.id AND o.id <> m.id)
                OR EXISTS (SELECT 1 FROM email_messages o WHERE o.replying_to_id = m.id)
                OR EXISTS (SELECT 1 FROM email_scheduled_messages s WHERE s.message_id = m.id)
                OR EXISTS (
                    SELECT 1 FROM email_attachments a
                    WHERE a.message_id = m.id AND (
                        EXISTS (SELECT 1 FROM email_attachments_fwd f WHERE f.attachment_id = a.id)
                        OR EXISTS (SELECT 1 FROM document_email d WHERE d.email_attachment_id = a.id)
                    )
                )
                OR EXISTS (SELECT 1 FROM entity_access x WHERE x.entity_id IN (t.id, m.id))
                OR EXISTS (
                    SELECT 1
                    FROM UNNEST($3::text[]) AS kind(name)
                    CROSS JOIN (VALUES (t.id), (m.id)) AS entity(id)
                    CROSS JOIN LATERAL (
                        SELECT 1 FROM reminder x
                        WHERE x.entity_type = kind.name AND x.entity_id = entity.id
                        UNION ALL
                        SELECT 1 FROM favorite x
                        WHERE x.entity_type = kind.name AND x.entity_id = entity.id::text
                        UNION ALL
                        SELECT 1 FROM comms_entity_mentions x
                        WHERE x.entity_type = kind.name AND x.entity_id = entity.id::text
                        UNION ALL
                        SELECT 1 FROM comms_attachments x
                        WHERE x.entity_type = kind.name AND x.entity_id = entity.id::text
                        UNION ALL
                        SELECT 1 FROM comms_message_threads x
                        WHERE x.parent_entity_type = kind.name
                            AND x.parent_entity_id = entity.id::text
                        OFFSET 0
                    ) mentioned
                )
                OR EXISTS (
                    SELECT 1 FROM entity_properties x
                    WHERE x.entity_id = t.id::text AND x.entity_type = 'THREAD'
                )
            ) AS "in_use!"
        FROM UNNEST($1::uuid[], $2::uuid[]) AS item(message_id, thread_id)
        CROSS JOIN LATERAL (
            SELECT id, thread_id, provider_id, is_starred
            FROM email_messages WHERE id = item.message_id OFFSET 0
        ) m
        CROSS JOIN LATERAL (
            SELECT id, project_id FROM email_threads WHERE id = m.thread_id OFFSET 0
        ) t
        "#,
        &messages,
        &threads,
        &MAIL_ENTITY_TYPES.map(String::from),
    )
    .fetch_all(&mut *conn)
    .await
    .map_err(database)?;
    Ok(rows
        .into_iter()
        .map(|row| {
            let facts = ImportedMessageFacts {
                labels: row.labels,
                is_starred: row.is_starred,
                in_use: row.in_use || adopted.contains(&row.message_id),
            };
            (row.message_id, (row.provider_id.unwrap_or_default(), facts))
        })
        .collect())
}

/// Messages that another import of this inbox adopted instead of copying them
/// again. It counts them as delivered, so they stay until it is rolled back
/// too. Adoption takes the inbox lock, so none can start while a batch decides.
async fn adopted(
    conn: &mut PgConnection,
    target: Uuid,
    items: &[Undecided],
) -> Result<HashSet<Uuid>, ImportError> {
    let messages: Vec<_> = items.iter().map(|item| item.message_id).collect();
    // Only a job with a source adopts. message_id has no index, so the fence
    // walks this inbox's jobs; planned freely, it can scan every inbox's items.
    let rows = sqlx::query_scalar!(
        r#"
        SELECT DISTINCT i.message_id AS "message_id!"
        FROM email_import_jobs j
        CROSS JOIN LATERAL (
            SELECT message_id FROM email_import_items
            WHERE job_id = j.id AND already_present AND message_id = ANY($2) OFFSET 0
        ) i
        WHERE j.target_link_id = $1 AND j.source IS NOT NULL AND j.rolled_back_at IS NULL
        "#,
        target,
        &messages,
    )
    .fetch_all(&mut *conn)
    .await
    .map_err(database)?;
    Ok(rows.into_iter().collect())
}

/// Names other features store for a mail thread or message.
const MAIL_ENTITY_TYPES: [&str; 4] = ["email_thread", "thread", "email", "email_message"];

fn unchanged(item: &Undecided, facts: &ImportedMessageFacts) -> Result<bool, ImportError> {
    let entry: ImportEntry = serde_json::from_value(item.entry.clone()).map_err(infrastructure)?;
    Ok(is_unchanged(&entry, facts))
}

fn kept(item: &ImportItem) -> Result<ImportKeptMessage, ImportError> {
    let (Some(message_id), Some(thread_id)) = (item.message_id, item.thread_id) else {
        return Err(ImportError::Infrastructure);
    };
    Ok(ImportKeptMessage {
        key: item.entry.key.clone(),
        filename: item.entry.filename.clone(),
        message_id,
        thread_id,
    })
}

#[tracing::instrument(name = "mail_import.rollback_report", skip_all, fields(import_id = %id))]
pub(super) async fn report(
    pool: &PgPool,
    actor: &RoxUserIdStr<'static>,
    id: Uuid,
) -> Result<ImportRollbackReport, ImportError> {
    let mut tx = begin_read(pool).await?;
    let job = read_job(&mut tx, actor.as_ref(), id).await?;
    let mut report = ImportRollbackReport {
        job_id: id,
        target_link_id: job.target_link_id,
        rolled_back_at: job.rolled_back_at,
        removable: 0,
        removed: 0,
        already_deleted: 0,
        already_present: job.counts.already_present,
        kept: Vec::new(),
    };
    let open: HashMap<Uuid, bool> = {
        let items = undecided(&mut tx, id, 0, i64::from(i32::MAX)).await?;
        let facts = facts(&mut tx, job.target_link_id, &items).await?;
        items
            .iter()
            .filter_map(|item| Some((item, facts.get(&item.message_id)?)))
            .map(|(item, (_, facts))| Ok((item.message_id, unchanged(item, facts)?)))
            .collect::<Result<_, ImportError>>()?
    };
    tx.commit().await.map_err(database)?;
    for item in &job.entries {
        if item.state != ImportItemState::Imported || item.already_present {
            continue;
        }
        match item.rollback {
            Some(ImportRollbackOutcome::Removed) => report.removed += 1,
            // A kept message its owner deleted later is no longer in the inbox.
            _ if item.deleted => report.already_deleted += 1,
            Some(ImportRollbackOutcome::Kept) => report.kept.push(kept(item)?),
            None => match item.message_id.and_then(|message| open.get(&message)) {
                Some(true) => report.removable += 1,
                _ => report.kept.push(kept(item)?),
            },
        }
    }
    Ok(report)
}

#[tracing::instrument(name = "mail_import.rollback_batch", skip_all, fields(
    import_id = %id,
    after,
    removed = tracing::field::Empty,
))]
pub(super) async fn batch(
    pool: &PgPool,
    actor: &RoxUserIdStr<'static>,
    id: Uuid,
    after: i32,
) -> Result<RollbackBatch, ImportError> {
    let mut tx = begin(pool).await?;
    let job = locked_job(&mut tx, actor.as_ref(), id).await?;
    require_finished(state(&job.state)?)?;
    let mut result = RollbackBatch {
        target_link_id: job.target_link_id,
        ..RollbackBatch::default()
    };
    if job.rolled_back {
        return Ok(result);
    }
    let items = undecided(&mut tx, id, after, ROLLBACK_BATCH).await?;
    lock_messages(&mut tx, &items).await?;
    // Read after the locks: a reply or a move that won them is now visible.
    let facts = facts(&mut tx, job.target_link_id, &items).await?;
    let mut remove = Vec::new();
    for item in &items {
        if let Some((_, facts)) = facts.get(&item.message_id)
            && unchanged(item, facts)?
        {
            remove.push(item.message_id);
        }
    }
    let deleted = delete_messages(&mut tx, &items, &remove).await?;
    // A message that was already gone keeps no outcome: its owner deleted it.
    let mut keys = Vec::new();
    let mut outcomes = Vec::new();
    for item in &items {
        let Some((provider_message_id, _)) = facts.get(&item.message_id) else {
            continue;
        };
        let removed = deleted.contains(&item.message_id);
        keys.push(item.key.clone());
        outcomes.push(if removed { "removed" } else { "kept" }.to_owned());
        if removed {
            result.removed.push(RemovedMessage {
                message_id: item.message_id,
                thread_id: item.thread_id,
                provider_message_id: provider_message_id.clone(),
            });
        }
    }
    sqlx::query!(
        r#"
        UPDATE email_import_items i SET rollback = decided.outcome
        FROM UNNEST($2::text[], $3::text[]) AS decided(key, outcome)
        WHERE i.job_id = $1 AND i.key = decided.key
        "#,
        id,
        &keys,
        &outcomes,
    )
    .execute(&mut *tx)
    .await
    .map_err(database)?;
    if i64::try_from(items.len()).map_err(infrastructure)? == ROLLBACK_BATCH {
        result.next = items.last().map(|item| item.ordinal);
    } else {
        sqlx::query!(
            "UPDATE email_import_jobs SET rolled_back_at = now(), updated_at = now() WHERE id = $1",
            id,
        )
        .execute(&mut *tx)
        .await
        .map_err(database)?;
    }
    tx.commit().await.map_err(database)?;
    tracing::Span::current().record("removed", result.removed.len());
    Ok(result)
}

/// Threads before messages, each in ID order. The row locks also hold back the
/// foreign-key checks of a reply or draft that is being written.
async fn lock_messages(conn: &mut PgConnection, items: &[Undecided]) -> Result<(), ImportError> {
    let threads: Vec<_> = items.iter().map(|item| item.thread_id).collect();
    let messages: Vec<_> = items.iter().map(|item| item.message_id).collect();
    sqlx::query!(
        "SELECT id FROM email_threads WHERE id = ANY($1) ORDER BY id FOR UPDATE",
        &threads,
    )
    .fetch_all(&mut *conn)
    .await
    .map_err(database)?;
    sqlx::query!(
        "SELECT id FROM email_messages WHERE id = ANY($1) ORDER BY id FOR UPDATE",
        &messages,
    )
    .fetch_all(&mut *conn)
    .await
    .map_err(database)?;
    Ok(())
}

/// Returns the messages storage really deleted; it may retain one that a
/// delivery still needs. Source and attachment objects follow through the
/// source row's cleanup trigger.
async fn delete_messages(
    conn: &mut PgConnection,
    items: &[Undecided],
    remove: &[Uuid],
) -> Result<Vec<Uuid>, ImportError> {
    if remove.is_empty() {
        return Ok(Vec::new());
    }
    let deleted = sqlx::query_scalar!(
        "DELETE FROM email_messages WHERE id = ANY($1) RETURNING id",
        remove,
    )
    .fetch_all(&mut *conn)
    .await
    .map_err(database)?;
    let threads: Vec<_> = items
        .iter()
        .filter(|item| deleted.contains(&item.message_id))
        .map(|item| item.thread_id)
        .collect();
    sqlx::query!(
        r#"
        DELETE FROM email_threads t WHERE t.id = ANY($1)
            AND NOT EXISTS (SELECT 1 FROM email_messages m WHERE m.thread_id = t.id)
        "#,
        &threads,
    )
    .execute(&mut *conn)
    .await
    .map_err(database)?;
    Ok(deleted)
}
