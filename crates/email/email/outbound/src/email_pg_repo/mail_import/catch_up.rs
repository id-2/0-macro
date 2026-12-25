//! Recognizes occurrences that an earlier import already delivered.
use super::database;
use email_core::mail_import::ImportError;
use sqlx::PgConnection;
use uuid::Uuid;

/// Point pending occurrences at the message an earlier job created for the same
/// key and bytes. The caller holds the inbox lock. A message its owner deleted
/// stays deleted; one that a rollback removed may be imported again.
///
/// The fences probe by key first. Planned freely with stale statistics, the
/// inbox's whole import history is read once per pending occurrence. The seek on
/// (job_id, key) is the one `item_state` uses: an equality there lets the planner
/// walk all of the job's pending rows for each key instead.
#[tracing::instrument(name = "mail_import.adopt", skip_all, fields(import_id = %id, adopted = tracing::field::Empty))]
pub(super) async fn adopt(
    conn: &mut PgConnection,
    id: Uuid,
    target: Uuid,
    keys: &[String],
) -> Result<u64, ImportError> {
    let adopted = sqlx::query!(
        r#"
        WITH found AS MATERIALIZED (
            SELECT n.key, p.message_id, p.thread_id
            FROM UNNEST($3::text[]) AS wanted(key)
            CROSS JOIN LATERAL (
                SELECT job_id, key, state, frozen_entry FROM email_import_items
                WHERE (job_id, key) >= ($1, wanted.key)
                ORDER BY job_id, key LIMIT 1
            ) n
            CROSS JOIN LATERAL (
                SELECT p.message_id, p.thread_id
                FROM (
                    SELECT job_id, ordinal, message_id, thread_id, frozen_entry
                    FROM email_import_items
                    WHERE key = n.key AND state = 'imported' AND NOT already_present
                        AND rollback IS DISTINCT FROM 'removed' AND job_id <> n.job_id
                    OFFSET 0
                ) p
                CROSS JOIN LATERAL (
                    SELECT target_link_id, manifest
                    FROM email_import_jobs WHERE id = p.job_id OFFSET 0
                ) j
                WHERE j.target_link_id = $2
                    AND COALESCE(p.frozen_entry, j.manifest->'entries'->(p.ordinal - 1))->>'sha256'
                        = n.frozen_entry->>'sha256'
                ORDER BY p.job_id DESC LIMIT 1
            ) p
            WHERE n.job_id = $1 AND n.key = wanted.key AND n.state = 'pending'
        )
        UPDATE email_import_items i
        SET state = 'imported', message_id = found.message_id, thread_id = found.thread_id,
            error = NULL, already_present = true
        FROM found
        WHERE i.job_id = $1 AND i.key = found.key
        "#,
        id,
        target,
        keys,
    )
    .execute(&mut *conn)
    .await
    .map_err(database)?
    .rows_affected();
    tracing::Span::current().record("adopted", adopted);
    Ok(adopted)
}

/// Adopt every occurrence the job still waits for.
pub(super) async fn adopt_pending(
    conn: &mut PgConnection,
    id: Uuid,
    target: Uuid,
) -> Result<u64, ImportError> {
    let keys = sqlx::query_scalar!(
        "SELECT key FROM email_import_items WHERE job_id = $1 AND state = 'pending'",
        id,
    )
    .fetch_all(&mut *conn)
    .await
    .map_err(database)?;
    adopt(conn, id, target, &keys).await
}

/// A folder reset renames every occurrence, so match the remaining ones by
/// bytes and folders. Ranks pair them one to one: a source holding two equal
/// messages in one folder keeps two, and a third is imported.
///
/// Both sides meet in one sorted set instead of a join, so the work stays one
/// pass over this source's history whatever the planner expects of its size.
#[tracing::instrument(name = "mail_import.adopt_after_reset", skip_all, fields(import_id = %id, adopted = tracing::field::Empty))]
pub(super) async fn adopt_after_reset(
    conn: &mut PgConnection,
    id: Uuid,
    target: Uuid,
    source_key: &str,
) -> Result<(), ImportError> {
    let adopted = sqlx::query!(
        r#"
        WITH delivered AS (
            SELECT message_id, thread_id, sha256, folders, job_id, ordinal
            FROM (
                SELECT *, bool_or(taken) OVER (PARTITION BY message_id) AS message_taken
                FROM (
                    SELECT p.message_id, p.thread_id, p.frozen_entry->>'sha256' AS sha256,
                        p.frozen_entry->'folders' AS folders, p.job_id, p.ordinal, false AS taken
                    FROM email_import_jobs j JOIN email_import_items p ON p.job_id = j.id
                    WHERE j.target_link_id = $2 AND j.source->>'key' = $3 AND j.id <> $1
                        AND p.state = 'imported' AND NOT p.already_present
                        AND p.rollback IS DISTINCT FROM 'removed'
                    UNION ALL
                    SELECT message_id, NULL, NULL, NULL, NULL, NULL, true
                    FROM email_import_items WHERE job_id = $1 AND state = 'imported'
                ) history
            ) checked
            WHERE NOT message_taken
        ), ranked AS (
            SELECT NULL AS key, message_id, thread_id, sha256, folders,
                row_number() OVER (PARTITION BY sha256, folders ORDER BY job_id, ordinal) AS rank
            FROM delivered
            UNION ALL
            SELECT key, NULL, NULL, frozen_entry->>'sha256', frozen_entry->'folders',
                row_number() OVER (
                    PARTITION BY frozen_entry->>'sha256', frozen_entry->'folders' ORDER BY ordinal
                )
            FROM email_import_items WHERE job_id = $1 AND state = 'pending'
        ), paired AS MATERIALIZED (
            SELECT max(key) AS key, max(message_id::text)::uuid AS message_id,
                max(thread_id::text)::uuid AS thread_id
            FROM ranked GROUP BY sha256, folders, rank
            HAVING count(key) = 1 AND count(message_id) = 1
        )
        UPDATE email_import_items i
        SET state = 'imported', message_id = paired.message_id, thread_id = paired.thread_id,
            error = NULL, already_present = true
        FROM paired
        WHERE i.job_id = $1 AND i.key = paired.key
        "#,
        id,
        target,
        source_key,
    )
    .execute(&mut *conn)
    .await
    .map_err(database)?
    .rows_affected();
    tracing::Span::current().record("adopted", adopted);
    Ok(())
}
