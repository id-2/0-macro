//! Email-owned immutable occurrence ledger and atomic historical projection.
use super::EmailPgRepo;
use chrono::{DateTime, Utc};
use email_core::mail_import::{models::*, *};
use email_types::service::{label::Label, message::Message, thread::Thread};
use rox_user_id::user_id::RoxUserIdStr;
use sqlx::{PgConnection, PgPool, Postgres, Transaction};
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

struct JobRow {
    id: Uuid,
    owner_id: String,
    target_link_id: Uuid,
    manifest: serde_json::Value,
    state: String,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}
struct LockedJobRow {
    target_link_id: Uuid,
    state: String,
    source_key: Option<String>,
}

struct KeyedItemRow {
    target_link_id: Uuid,
    job_state: String,
    updated_at: DateTime<Utc>,
    entry: serde_json::Value,
    fallback_received_at: String,
    state: String,
    message_id: Option<Uuid>,
    thread_id: Option<Uuid>,
    error: Option<String>,
    deleted: bool,
    duplicate: bool,
    rollback: Option<String>,
}

struct ItemRow {
    job_id: Uuid,
    key: String,
    state: String,
    message_id: Option<Uuid>,
    thread_id: Option<Uuid>,
    error: Option<String>,
    deleted: bool,
    duplicate: bool,
    rollback: Option<String>,
}
fn infrastructure(_: impl std::fmt::Display) -> ImportError {
    ImportError::Infrastructure
}
fn database(error: sqlx::Error) -> ImportError {
    if super::is_lock_timeout(&error) {
        ImportError::Busy
    } else {
        ImportError::Infrastructure
    }
}
async fn begin(pool: &PgPool) -> Result<Transaction<'static, Postgres>, ImportError> {
    let mut tx = super::begin(pool).await.map_err(database)?;
    sqlx::query!("SET LOCAL statement_timeout = '15s'")
        .execute(&mut *tx)
        .await
        .map_err(database)?;
    Ok(tx)
}

/// The manifest, state and occurrence receipts in one response share a snapshot.
async fn begin_read(pool: &PgPool) -> Result<Transaction<'static, Postgres>, ImportError> {
    let mut tx = begin(pool).await?;
    sqlx::query!("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
        .execute(&mut *tx)
        .await
        .map_err(database)?;
    Ok(tx)
}
fn state(value: &str) -> Result<ImportState, ImportError> {
    serde_json::from_value(serde_json::Value::String(value.to_owned())).map_err(infrastructure)
}
fn stored_outcome(value: Option<String>) -> Result<Option<ImportRollbackOutcome>, ImportError> {
    value
        .map(|value| serde_json::from_value(serde_json::Value::String(value)))
        .transpose()
        .map_err(infrastructure)
}
fn outcome_name(outcome: ImportRollbackOutcome) -> &'static str {
    match outcome {
        ImportRollbackOutcome::Removed => "removed",
        ImportRollbackOutcome::KeptChanged => "kept_changed",
        ImportRollbackOutcome::KeptDuplicate => "kept_duplicate",
        ImportRollbackOutcome::AlreadyDeleted => "already_deleted",
    }
}
fn state_name(state: ImportState) -> &'static str {
    match state {
        ImportState::Planned => "planned",
        ImportState::Running => "running",
        ImportState::Paused => "paused",
        ImportState::Completed => "completed",
        ImportState::Cancelled => "cancelled",
        ImportState::RolledBack => "rolled_back",
    }
}

async fn owner_lock(conn: &mut PgConnection, actor: &str, target: Uuid) -> Result<(), ImportError> {
    let owner = sqlx::query!(
        "SELECT rox_id, provider::text AS provider, disconnect_requested_at, deleting_at FROM email_links WHERE id = $1 FOR NO KEY UPDATE",
        target,
    ).fetch_optional(&mut *conn).await.map_err(database)?.ok_or(ImportError::NotFound)?;
    authorize_target(
        &owner.rox_id,
        actor,
        owner.provider.as_deref() == Some("ROX"),
        owner.disconnect_requested_at.is_some() || owner.deleting_at.is_some(),
    )
}

/// Always lock link before job, like connection lifecycle writes. The first
/// indexed lookup is only a locator: ownership is rechecked under both locks.
async fn locked_job(
    conn: &mut PgConnection,
    actor: &str,
    id: Uuid,
) -> Result<LockedJobRow, ImportError> {
    let target = sqlx::query_scalar!(
        "SELECT target_link_id FROM email_import_jobs WHERE id = $1 AND owner_id = $2",
        id,
        actor,
    )
    .fetch_optional(&mut *conn)
    .await
    .map_err(database)?
    .ok_or(ImportError::NotFound)?;
    owner_lock(conn, actor, target).await?;
    let job = sqlx::query_as!(LockedJobRow,
        "SELECT target_link_id, state, source_key FROM email_import_jobs WHERE id = $1 AND owner_id = $2 FOR UPDATE",
        id, actor,
    ).fetch_optional(&mut *conn).await.map_err(database)?.ok_or(ImportError::NotFound)?;
    if job.target_link_id != target {
        return Err(ImportError::Conflict("destination changed"));
    }
    Ok(job)
}

/// Point pending occurrences (all, or one `key`) that an earlier job of the
/// same source and mailbox created at that message instead of importing them
/// again. Callers hold the link lock, which serializes every import write of
/// the mailbox. A removed rollback outcome makes an occurrence importable
/// again; a message the owner deleted stays deleted.
async fn mark_duplicates(
    conn: &mut PgConnection,
    actor: &str,
    id: Uuid,
    job: &LockedJobRow,
    key: Option<&str>,
) -> Result<u64, ImportError> {
    let Some(source_key) = &job.source_key else {
        return Ok(0);
    };
    let marked = sqlx::query!(
        r#"
        UPDATE email_import_items i SET state = 'imported', duplicate = true,
            message_id = p.message_id, thread_id = p.thread_id, error = NULL
        FROM (
            SELECT DISTINCT ON (n.key) n.key, prior.message_id, prior.thread_id
            FROM email_import_items n
            -- Occurrence keys hash the source tag, so a job made before
            -- source keys existed can match only its own source.
            JOIN email_import_jobs pj ON pj.target_link_id = $2
                AND (pj.source_key = $3 OR pj.source_key IS NULL)
                AND pj.owner_id = $4 AND pj.id <> $1
            JOIN email_import_items prior ON prior.job_id = pj.id AND prior.key = n.key
            WHERE n.job_id = $1 AND n.state = 'pending' AND ($5::text IS NULL OR n.key = $5)
                AND prior.state = 'imported' AND NOT prior.duplicate
                AND prior.rollback IS DISTINCT FROM 'removed'
            ORDER BY n.key, pj.created_at, pj.id
        ) p
        WHERE i.job_id = $1 AND i.key = p.key AND i.state = 'pending'
        "#,
        id,
        job.target_link_id,
        source_key,
        actor,
        key,
    )
    .execute(&mut *conn)
    .await
    .map_err(database)?;
    Ok(marked.rows_affected())
}

async fn item_state(conn: &mut PgConnection, id: Uuid, key: &str) -> Result<String, ImportError> {
    // Generic plans can otherwise use the ordinal index and filter a whole
    // job by key. Seek from the exact primary-key position and reject misses.
    sqlx::query_scalar!(
        r#"
        SELECT state AS "state!" FROM (
            SELECT job_id, key, state FROM email_import_items
            WHERE (job_id, key) >= ($1, $2)
            ORDER BY job_id, key LIMIT 1
        ) item
        WHERE job_id = $1 AND key = $2
        "#,
        id,
        key
    )
    .fetch_optional(&mut *conn)
    .await
    .map_err(database)?
    .ok_or(ImportError::NotFound)
}

#[tracing::instrument(name = "read_mail_import_item", skip_all)]
async fn read_item(
    conn: &mut PgConnection,
    actor: &str,
    id: Uuid,
    key: &str,
) -> Result<ImportItemSnapshot, ImportError> {
    // Use the same primary-key seek as item_state. The fallback branches are
    // for legacy records not yet projected; COALESCE avoids reading the large
    // manifest when both small columns were supplied by the writer or migration.
    let row = sqlx::query_as!(
        KeyedItemRow,
        r#"
        SELECT j.target_link_id, j.state AS job_state, j.updated_at,
            COALESCE(i.frozen_entry, j.manifest->'entries'->(i.ordinal - 1)) AS "entry!",
            COALESCE(j.fallback_received_at, j.manifest->>'fallback_received_at') AS "fallback_received_at!",
            i.state, i.message_id, i.thread_id, i.error,
            (i.state = 'imported' AND m.id IS NULL) AS "deleted!",
            i.duplicate, i.rollback
        FROM (
            SELECT job_id, key, ordinal, frozen_entry, state, message_id, thread_id, error,
                duplicate, rollback
            FROM email_import_items
            WHERE (job_id, key) >= ($1, $3)
            ORDER BY job_id, key LIMIT 1
        ) i
        JOIN email_import_jobs j ON j.id = i.job_id
        JOIN email_links l ON l.id = j.target_link_id
        LEFT JOIN LATERAL (
            SELECT id FROM email_messages WHERE id = i.message_id OFFSET 0
        ) m ON true
        WHERE i.job_id = $1 AND i.key = $3 AND j.owner_id = $2
            AND l.rox_id = $2 AND l.provider = 'ROX'
            AND l.disconnect_requested_at IS NULL AND l.deleting_at IS NULL
        "#,
        id,
        actor,
        key,
    )
    .fetch_optional(&mut *conn)
    .await
    .map_err(database)?
    .ok_or(ImportError::NotFound)?;

    let entry: ImportEntry = serde_json::from_value(row.entry).map_err(infrastructure)?;
    if entry.key != key {
        return Err(ImportError::Infrastructure);
    }
    Ok(ImportItemSnapshot {
        receipt: ImportItemReceipt {
            job_id: id,
            target_link_id: row.target_link_id,
            job_state: state(&row.job_state)?,
            item: ImportItem {
                entry,
                state: serde_json::from_value(serde_json::Value::String(row.state))
                    .map_err(infrastructure)?,
                message_id: row.message_id,
                thread_id: row.thread_id,
                error: row.error,
                deleted: row.deleted,
                duplicate: row.duplicate,
                rollback: stored_outcome(row.rollback)?,
            },
            updated_at: row.updated_at,
        },
        fallback_received_at: parse_received_date(&row.fallback_received_at)
            .map_err(infrastructure)?,
    })
}

#[tracing::instrument(name = "assemble_mail_import", skip_all)]
async fn assemble(
    conn: &mut PgConnection,
    rows: Vec<JobRow>,
) -> Result<Vec<ImportJob>, ImportError> {
    let ids: Vec<_> = rows.iter().map(|row| row.id).collect();
    // Keep tombstone checks as primary-key probes. A normal join can hash
    // the entire message table for a bounded page of import receipts.
    let items = sqlx::query_as!(
        ItemRow,
        r#"
        SELECT i.job_id, i.key, i.state, i.message_id, i.thread_id, i.error,
            (i.state = 'imported' AND m.id IS NULL) AS "deleted!",
            i.duplicate, i.rollback
        FROM email_import_items i
        LEFT JOIN LATERAL (
            SELECT id FROM email_messages WHERE id = i.message_id OFFSET 0
        ) m ON true
        WHERE i.job_id = ANY($1)
        ORDER BY i.job_id, i.ordinal
    "#,
        &ids
    )
    .fetch_all(&mut *conn)
    .await
    .map_err(database)?;
    let mut by_key: HashMap<_, _> = items
        .into_iter()
        .map(|item| ((item.job_id, item.key.clone()), item))
        .collect();
    rows.into_iter()
        .map(|row| {
            let manifest: CreateImport =
                serde_json::from_value(row.manifest).map_err(infrastructure)?;
            let mut counts = ImportCounts::default();
            let entries = manifest
                .entries
                .into_iter()
                .map(|entry| {
                    let item = by_key
                        .remove(&(row.id, entry.key.clone()))
                        .ok_or(ImportError::Infrastructure)?;
                    let item_state: ImportItemState =
                        serde_json::from_value(serde_json::Value::String(item.state))
                            .map_err(infrastructure)?;
                    counts.total += 1;
                    counts.total_bytes += entry.size;
                    match item_state {
                        ImportItemState::Pending => counts.pending += 1,
                        ImportItemState::Failed => counts.failed += 1,
                        ImportItemState::Imported => {
                            counts.imported += 1;
                            counts.imported_bytes += entry.size;
                            counts.duplicates += u32::from(item.duplicate);
                        }
                    }
                    Ok(ImportItem {
                        entry,
                        state: item_state,
                        message_id: item.message_id,
                        thread_id: item.thread_id,
                        deleted: item.deleted,
                        duplicate: item.duplicate,
                        rollback: stored_outcome(item.rollback)?,
                        error: item.error,
                    })
                })
                .collect::<Result<Vec<_>, ImportError>>()?;
            Ok(ImportJob {
                id: row.id,
                target_link_id: row.target_link_id,
                state: state(&row.state)?,
                entries,
                counts,
                fallback_received_at: manifest.fallback_received_at,
                source: manifest.source,
                created_at: row.created_at,
                updated_at: row.updated_at,
            })
        })
        .collect()
}

async fn read_job(
    conn: &mut PgConnection,
    actor: &str,
    id: Uuid,
) -> Result<ImportJob, ImportError> {
    let row = sqlx::query_as!(JobRow, r#"
            SELECT j.id,j.owner_id,j.target_link_id,j.manifest,j.state,j.created_at,j.updated_at
            FROM email_import_jobs j JOIN email_links l ON l.id = j.target_link_id
            WHERE j.id = $1 AND j.owner_id = $2 AND l.rox_id = $2 AND l.provider = 'ROX' AND l.disconnect_requested_at IS NULL AND l.deleting_at IS NULL
        "#, id, actor).fetch_optional(&mut *conn).await.map_err(database)?.ok_or(ImportError::NotFound)?;
    assemble(conn, vec![row])
        .await?
        .pop()
        .ok_or(ImportError::Infrastructure)
}

async fn finish_upload(
    mut tx: Transaction<'static, Postgres>,
    actor: &str,
    id: Uuid,
    key: &str,
    receipt: ImportReceiptKind,
) -> Result<ImportUploadReceipt, ImportError> {
    let result = match receipt {
        ImportReceiptKind::Job => ImportUploadReceipt::Job(read_job(&mut tx, actor, id).await?),
        ImportReceiptKind::Item => {
            ImportUploadReceipt::Item(read_item(&mut tx, actor, id, key).await?.receipt)
        }
    };
    tx.commit().await.map_err(database)?;
    Ok(result)
}

async fn update_import_progress(conn: &mut PgConnection, id: Uuid) -> Result<(), ImportError> {
    sqlx::query!(r#"
                UPDATE email_import_jobs j SET
                    state = CASE WHEN NOT EXISTS (SELECT 1 FROM email_import_items i WHERE i.job_id = j.id AND i.state = 'pending')
                        THEN 'completed' ELSE 'running' END, updated_at = now()
                WHERE j.id = $1
            "#, id).execute(&mut *conn).await.map_err(database)?;
    Ok(())
}

impl ImportRepository for EmailPgRepo {
    async fn create(
        &self,
        actor: &RoxUserIdStr<'static>,
        manifest: &CreateImport,
    ) -> Result<ImportJob, ImportError> {
        validate_manifest(manifest)?;
        let actor = actor.as_ref();
        let value = serde_json::to_value(manifest).map_err(infrastructure)?;
        let mut tx = begin(&self.pool).await?;
        owner_lock(&mut tx, actor, manifest.target_link_id).await?;
        let inserted = sqlx::query_scalar!(
            r#"
            INSERT INTO email_import_jobs (id, owner_id, target_link_id, manifest, fallback_received_at, source_key)
            VALUES ($1,$2,$3,$4,$4::jsonb->>'fallback_received_at',$4::jsonb->'source'->>'key')
            ON CONFLICT (id) DO NOTHING RETURNING id
        "#,
            manifest.id,
            actor,
            manifest.target_link_id,
            &value
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(database)?
        .is_some();
        let job = sqlx::query_as!(JobRow,
            "SELECT id,owner_id,target_link_id,manifest,state,created_at,updated_at FROM email_import_jobs WHERE id = $1 FOR UPDATE",
            manifest.id,
        ).fetch_one(&mut *tx).await.map_err(database)?;
        if job.owner_id != actor {
            return Err(ImportError::NotFound);
        }
        if job.manifest != value {
            return Err(ImportError::Conflict(
                "job ID already belongs to a different manifest",
            ));
        }
        if inserted {
            sqlx::query!(
                r#"
                INSERT INTO email_import_items (job_id,key,ordinal,frozen_entry)
                SELECT $1, entry.value->>'key', entry.ordinal::int, entry.value
                FROM jsonb_array_elements($2::jsonb->'entries') WITH ORDINALITY AS entry(value,ordinal)
            "#,
                manifest.id,
                &value
            )
            .execute(&mut *tx)
            .await
            .map_err(database)?;
            // Earlier jobs of this source already hold some occurrences; they
            // are never uploaded again.
            let locked = LockedJobRow {
                target_link_id: manifest.target_link_id,
                state: job.state.clone(),
                source_key: manifest.source.as_ref().map(|source| source.key.clone()),
            };
            mark_duplicates(&mut tx, actor, manifest.id, &locked, None).await?;
        }
        let result = assemble(&mut tx, vec![job])
            .await?
            .pop()
            .ok_or(ImportError::Infrastructure)?;
        tx.commit().await.map_err(database)?;
        Ok(result)
    }

    async fn list(
        &self,
        actor: &RoxUserIdStr<'static>,
        cursor: Option<&ImportCursor>,
    ) -> Result<ImportPage, ImportError> {
        let mut tx = begin_read(&self.pool).await?;
        // Bound the owner scan before checking current inbox access. Otherwise
        // many removing inboxes could make a short page scan the whole history.
        let mut rows = sqlx::query!(
            r#"
            WITH page AS MATERIALIZED (
                SELECT id,owner_id,target_link_id,manifest,state,created_at,updated_at
                FROM email_import_jobs
                WHERE owner_id = $1 AND (created_at,id) < (
                    COALESCE($2::timestamptz,'infinity'::timestamptz),
                    COALESCE($3::uuid,'ffffffff-ffff-ffff-ffff-ffffffffffff'::uuid)
                )
                ORDER BY created_at DESC,id DESC LIMIT $4
            )
            SELECT page.id AS "id!",page.owner_id AS "owner_id!",
                page.target_link_id AS "target_link_id!",page.manifest AS "manifest!",
                page.state AS "state!",page.created_at AS "created_at!",
                page.updated_at AS "updated_at!",COALESCE(l.eligible,false) AS "eligible!"
            FROM page
            LEFT JOIN LATERAL (
                SELECT rox_id = $1 AND provider = 'ROX'
                    AND disconnect_requested_at IS NULL AND deleting_at IS NULL AS eligible
                FROM email_links WHERE id = page.target_link_id OFFSET 0
            ) l ON true
            ORDER BY page.created_at DESC,page.id DESC
            "#,
            actor.as_ref(),
            cursor.map(|cursor| cursor.created_at),
            cursor.map(|cursor| cursor.id),
            IMPORT_LIST_LIMIT + 1,
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(database)?;
        let limit = usize::try_from(IMPORT_LIST_LIMIT).map_err(infrastructure)?;
        let more = rows.len() > limit;
        rows.truncate(limit);
        // The boundary belongs to the raw owner page, including hidden inboxes.
        // It never grants access and remains usable after its job is deleted.
        let next_cursor = if more {
            rows.last().map(|row| ImportCursor {
                created_at: row.created_at,
                id: row.id,
            })
        } else {
            None
        };
        let jobs: Vec<_> = rows
            .into_iter()
            .filter(|row| row.eligible)
            .map(|row| JobRow {
                id: row.id,
                owner_id: row.owner_id,
                target_link_id: row.target_link_id,
                manifest: row.manifest,
                state: row.state,
                created_at: row.created_at,
                updated_at: row.updated_at,
            })
            .collect();
        let result = if jobs.is_empty() {
            Vec::new()
        } else {
            assemble(&mut tx, jobs).await?
        };
        tx.commit().await.map_err(database)?;
        Ok(ImportPage::from_parts(result, next_cursor))
    }

    async fn get(&self, actor: &RoxUserIdStr<'static>, id: Uuid) -> Result<ImportJob, ImportError> {
        let mut tx = begin_read(&self.pool).await?;
        let result = read_job(&mut tx, actor.as_ref(), id).await?;
        tx.commit().await.map_err(database)?;
        Ok(result)
    }

    async fn get_item(
        &self,
        actor: &RoxUserIdStr<'static>,
        id: Uuid,
        key: &str,
    ) -> Result<ImportItemSnapshot, ImportError> {
        let mut tx = begin_read(&self.pool).await?;
        let result = read_item(&mut tx, actor.as_ref(), id, key).await?;
        tx.commit().await.map_err(database)?;
        Ok(result)
    }

    async fn control(
        &self,
        actor: &RoxUserIdStr<'static>,
        id: Uuid,
        action: ImportAction,
    ) -> Result<ImportJob, ImportError> {
        let mut tx = begin(&self.pool).await?;
        let job = locked_job(&mut tx, actor.as_ref(), id).await?;
        let next = transition(state(&job.state)?, action)?;
        sqlx::query!(
            "UPDATE email_import_jobs SET state = $2, updated_at = now() WHERE id = $1",
            id,
            state_name(next),
        )
        .execute(&mut *tx)
        .await
        .map_err(database)?;
        if next == ImportState::Running {
            // A catch-up whose every occurrence was already imported has
            // nothing to upload and completes when started.
            update_import_progress(&mut tx, id).await?;
        }
        let result = read_job(&mut tx, actor.as_ref(), id).await?;
        tx.commit().await.map_err(database)?;
        Ok(result)
    }

    async fn stage(
        &self,
        actor: &RoxUserIdStr<'static>,
        id: Uuid,
        key: &str,
        blobs: &[ImportBlob],
        receipt: ImportReceiptKind,
    ) -> Result<Option<ImportUploadReceipt>, ImportError> {
        let mut tx = begin(&self.pool).await?;
        let job = locked_job(&mut tx, actor.as_ref(), id).await?;
        if state(&job.state)? == ImportState::Running
            && mark_duplicates(&mut tx, actor.as_ref(), id, &job, Some(key)).await? > 0
        {
            // Another job of this source committed the occurrence since this
            // job was created. Nothing is uploaded.
            update_import_progress(&mut tx, id).await?;
        }
        if item_state(&mut tx, id, key).await? != "pending" {
            return finish_upload(tx, actor.as_ref(), id, key, receipt)
                .await
                .map(Some);
        }
        require_running(state(&job.state)?)?;
        let keys = object_keys(blobs);
        let registered = sqlx::query_scalar!(
            r#"
            INSERT INTO email_draft_object_cleanup (object_key,available_at)
            SELECT key,now() + interval '1 hour' FROM unnest($1::text[]) AS key ORDER BY key
            ON CONFLICT (object_key) DO NOTHING
            RETURNING object_key
        "#,
            &keys
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(database)?;
        if registered.len() != keys.len() {
            return Err(ImportError::Busy);
        }
        tx.commit().await.map_err(database)?;
        Ok(None)
    }

    async fn commit(
        &self,
        actor: &RoxUserIdStr<'static>,
        id: Uuid,
        key: &str,
        mut message: Message,
        blobs: &[ImportBlob],
        receipt: ImportReceiptKind,
    ) -> Result<ImportUploadReceipt, ImportError> {
        let mut read = begin_read(&self.pool).await?;
        let before = read_item(&mut read, actor.as_ref(), id, key).await?.receipt;
        if before.item.state != ImportItemState::Pending {
            return match receipt {
                ImportReceiptKind::Job => {
                    finish_upload(read, actor.as_ref(), id, key, receipt).await
                }
                ImportReceiptKind::Item => {
                    read.commit().await.map_err(database)?;
                    Ok(ImportUploadReceipt::Item(before))
                }
            };
        }
        read.commit().await.map_err(database)?;
        require_running(before.job_state)?;
        let identity = format!("import:{id}:{key}");
        if message.link_id != before.target_link_id
            || message.provider_id.as_deref() != Some(identity.as_str())
            || message.provider_thread_id.as_deref() != Some(identity.as_str())
            || message.is_draft
            || message.is_sent
            || !message.labels.is_empty()
            || message.scheduled_send_time.is_some()
        {
            return Err(ImportError::Invalid(
                "historical message has active provider state",
            ));
        }
        validate_blobs(&message, &before.item.entry, blobs)?;

        let mut tx = begin(&self.pool).await?;
        let job = locked_job(&mut tx, actor.as_ref(), id).await?;
        if state(&job.state)? == ImportState::Running
            && mark_duplicates(&mut tx, actor.as_ref(), id, &job, Some(key)).await? > 0
        {
            // Staged objects keep their cleanup reservations and are collected.
            update_import_progress(&mut tx, id).await?;
        }
        if item_state(&mut tx, id, key).await? != "pending" {
            return finish_upload(tx, actor.as_ref(), id, key, receipt).await;
        }
        require_running(state(&job.state)?)?;
        let keys = object_keys(blobs);
        let safe = sqlx::query_scalar!(
            r#"
            SELECT object_key FROM email_draft_object_cleanup
            WHERE object_key = ANY($1) AND available_at > now()
                AND lease_id IS NULL AND lease_until IS NULL ORDER BY object_key FOR UPDATE
        "#,
            &keys
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(database)?;
        if safe.len() != keys.len() {
            return Err(ImportError::Busy);
        }
        // These email address facts share the message's transaction: a paused,
        // cancelled, disconnected or retried import cannot leave contact writes
        // behind. The link lock allows concurrent inserts' FK key-share locks.
        let recipients =
            email_db_client::contacts::upsert_message::parse_and_upsert_message_contacts_with_connection(
                &mut tx,
                job.target_link_id,
                email_db_client::parse::service_to_db::addresses_from_message(&message),
            )
            .await
            .map_err(|error| {
                if error
                    .chain()
                    .filter_map(|cause| cause.downcast_ref::<sqlx::Error>())
                    .any(super::is_lock_timeout)
                {
                    ImportError::Busy
                } else {
                    ImportError::Infrastructure
                }
            })?;
        // Reconstruct the source folders with the message: system roles use
        // the mailbox's system labels and other paths become user labels named
        // by the whole path. Archive needs no label. Manifests frozen before
        // folders were applied may name another system label ID; that path
        // stays provenance only.
        let labels = import_labels(&before.item.entry.folders);
        if !labels.is_empty() {
            let ids: Vec<Uuid> = labels.iter().map(|_| Uuid::now_v7()).collect();
            let names: Vec<String> = labels.iter().map(|(name, _)| (*name).into()).collect();
            let kinds: Vec<String> = labels.iter().map(|(_, kind)| (*kind).into()).collect();
            // Sorted inserts keep concurrent imports into one mailbox in the
            // same unique-index order; an existing label is reused as is.
            sqlx::query!(
                r#"
                INSERT INTO email_labels (id, link_id, provider_label_id, name, type)
                SELECT id, $2, label, label, kind::email_label_type_enum
                FROM UNNEST($1::uuid[], $3::text[], $4::text[]) AS t(id, label, kind)
                ORDER BY label
                ON CONFLICT (link_id, provider_label_id) DO NOTHING
            "#,
                &ids,
                job.target_link_id,
                &names,
                &kinds
            )
            .execute(&mut *tx)
            .await
            .map_err(database)?;
        }
        // Historical mail from Sent is sent mail; it is never queued again.
        message.is_sent = labels.iter().any(|(id, _)| *id == "SENT");
        message.labels = labels
            .iter()
            .map(|(name, _)| Label {
                id: None,
                link_id: job.target_link_id,
                provider_label_id: (*name).into(),
                name: Some((*name).into()),
                created_at: message.created_at,
                message_list_visibility: None,
                label_list_visibility: None,
                type_: None,
            })
            .collect();
        let thread = Thread {
            db_id: message.thread_db_id,
            provider_id: Some(identity),
            link_id: job.target_link_id,
            inbox_visible: false,
            is_read: message.is_read,
            latest_inbound_message_ts: None,
            latest_outbound_message_ts: None,
            latest_non_spam_message_ts: message.internal_date_ts,
            created_at: message.created_at,
            updated_at: message.updated_at,
            messages: Vec::new(),
        };
        let thread_id =
            email_db_client::threads::insert::insert_thread(&mut tx, &thread, job.target_link_id)
                .await
                .map_err(infrastructure)?;
        message.thread_db_id = thread_id;
        let message_id = email_db_client::messages::insert::insert_message_with_tx(
            &mut tx,
            thread_id,
            &mut message,
            job.target_link_id,
            recipients,
            true,
            None,
        )
        .await
        .map_err(infrastructure)?;
        let source = blobs
            .iter()
            .find(|blob| blob.attachment_provider_id.is_none())
            .ok_or(ImportError::Integrity)?;
        let source_attachment_keys: Vec<_> = blobs
            .iter()
            .filter(|blob| blob.attachment_provider_id.is_some())
            .map(|blob| blob.key.clone())
            .collect();
        sqlx::query!(
            r#"
            INSERT INTO email_message_source_blobs (message_id,object_key,sha256,size_bytes,attachment_object_keys)
            VALUES ($1,$2,$3,$4,$5)
        "#,
            message_id,
            &source.key,
            &source.sha256,
            source.size,
            &source_attachment_keys
        )
        .execute(&mut *tx)
        .await
        .map_err(database)?;
        let mut attachment_ids = Vec::new();
        let mut attachment_keys = Vec::new();
        let mut attachment_hashes = Vec::new();
        let mut attachment_sizes = Vec::new();
        for blob in blobs
            .iter()
            .filter(|blob| blob.attachment_provider_id.is_some())
        {
            let attachment = message
                .attachments
                .iter()
                .find(|attachment| attachment.provider_id == blob.attachment_provider_id)
                .ok_or(ImportError::Infrastructure)?;
            attachment_ids.push(attachment.db_id);
            attachment_keys.push(blob.key.clone());
            attachment_hashes.push(blob.sha256.clone());
            attachment_sizes.push(blob.size);
        }
        sqlx::query!(
            r#"
            INSERT INTO email_attachment_blobs (attachment_id,object_key,sha256,size_bytes)
            SELECT * FROM unnest($1::uuid[],$2::text[],$3::text[],$4::bigint[])
        "#,
            &attachment_ids,
            &attachment_keys,
            &attachment_hashes,
            &attachment_sizes
        )
        .execute(&mut *tx)
        .await
        .map_err(database)?;
        // Saved references own these objects now. A source-row deletion
        // trigger queues their exact keys again when the message is removed.
        sqlx::query!(
            "DELETE FROM email_draft_object_cleanup WHERE object_key = ANY($1)",
            &keys
        )
        .execute(&mut *tx)
        .await
        .map_err(database)?;
        // The job lock serializes item changes. Resolve the tuple in this
        // statement so a generic UPDATE plan cannot scan the ordinal index.
        sqlx::query!(r#"
            UPDATE email_import_items SET state = 'imported',message_id = $3,thread_id = $4,error = NULL
            WHERE ctid = (
                SELECT ctid FROM (
                    SELECT ctid, job_id, key FROM email_import_items
                    WHERE (job_id, key) >= ($1, $2)
                    ORDER BY job_id, key LIMIT 1
                ) item WHERE job_id = $1 AND key = $2
            )
        "#, id, key, message_id, thread_id).execute(&mut *tx).await.map_err(database)?;
        update_import_progress(&mut tx, id).await?;
        finish_upload(tx, actor.as_ref(), id, key, receipt).await
    }

    async fn failed(
        &self,
        actor: &RoxUserIdStr<'static>,
        id: Uuid,
        key: &str,
        code: &'static str,
        item_state: ImportItemState,
    ) -> Result<(), ImportError> {
        let mut tx = begin(&self.pool).await?;
        let job = locked_job(&mut tx, actor.as_ref(), id).await?;
        if state(&job.state)? == ImportState::Running {
            let next = match item_state {
                ImportItemState::Pending => "pending",
                ImportItemState::Failed => "failed",
                ImportItemState::Imported => {
                    return Err(ImportError::Invalid("failure cannot import a message"));
                }
            };
            sqlx::query!(
                r#"
                UPDATE email_import_items SET state = $4,error = $3
                WHERE state = 'pending' AND ctid = (
                    SELECT ctid FROM (
                        SELECT ctid, job_id, key FROM email_import_items
                        WHERE (job_id, key) >= ($1, $2)
                        ORDER BY job_id, key LIMIT 1
                    ) item WHERE job_id = $1 AND key = $2
                )
            "#,
                id,
                key,
                code,
                next
            )
            .execute(&mut *tx)
            .await
            .map_err(database)?;
            update_import_progress(&mut tx, id).await?;
        }
        tx.commit().await.map_err(database)?;
        Ok(())
    }

    async fn source_cursor(
        &self,
        actor: &RoxUserIdStr<'static>,
        target_link_id: Uuid,
        source_key: &str,
    ) -> Result<ImportSourceCursor, ImportError> {
        let actor = actor.as_ref();
        let mut tx = begin_read(&self.pool).await?;
        let owner = sqlx::query!(
            "SELECT rox_id, provider::text AS provider, disconnect_requested_at, deleting_at FROM email_links WHERE id = $1",
            target_link_id,
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(database)?
        .ok_or(ImportError::NotFound)?;
        authorize_target(
            &owner.rox_id,
            actor,
            owner.provider.as_deref() == Some("ROX"),
            owner.disconnect_requested_at.is_some() || owner.deleting_at.is_some(),
        )?;
        // Only jobs that completed every item cover their whole range.
        // Failed, cancelled and rolled-back jobs leave a gap that holds the cursor back until a
        // catch-up rereads it and deduplicates whatever they did import.
        let rows = sqlx::query!(
            r#"
            SELECT DISTINCT f.folder AS "folder!", f.uidvalidity AS "uidvalidity!",
                f.last_uid AS "last_uid!", coalesce(f.after_uid, 0) AS "after_uid!"
            FROM email_import_jobs j
            CROSS JOIN LATERAL jsonb_to_recordset(j.manifest->'source'->'folders')
                AS f(folder text, uidvalidity bigint, last_uid bigint, after_uid bigint)
            WHERE j.target_link_id = $1 AND j.source_key = $2 AND j.owner_id = $3
                AND j.state = 'completed' AND NOT EXISTS (SELECT 1 FROM email_import_items fi
                    WHERE fi.job_id = j.id AND fi.state <> 'imported')
            "#,
            target_link_id,
            source_key,
            actor,
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(database)?;
        tx.commit().await.map_err(database)?;
        let ranges = rows
            .into_iter()
            .map(|row| {
                Ok(ImportSourceFolder {
                    folder: row.folder,
                    uidvalidity: u32::try_from(row.uidvalidity).map_err(infrastructure)?,
                    last_uid: u32::try_from(row.last_uid).map_err(infrastructure)?,
                    after_uid: u32::try_from(row.after_uid).map_err(infrastructure)?,
                })
            })
            .collect::<Result<_, ImportError>>()?;
        Ok(ImportSourceCursor {
            source_key: source_key.into(),
            target_link_id,
            folders: source_positions(ranges),
        })
    }

    async fn rollback(
        &self,
        actor: &RoxUserIdStr<'static>,
        id: Uuid,
        preview: bool,
    ) -> Result<ImportRollbackReport, ImportError> {
        let actor = actor.as_ref();
        let mut tx = if preview {
            begin_read(&self.pool).await?
        } else {
            let mut tx = begin(&self.pool).await?;
            // Link before job, like every import write: no upload can commit
            // into this job or its mailbox until the rollback has finished.
            locked_job(&mut tx, actor, id).await?;
            tx
        };
        let job = read_job(&mut tx, actor, id).await?;
        if rollback_state(job.state)? {
            let report = rollback_report(
                id,
                job.state,
                false,
                job.entries.iter().filter_map(|item| {
                    Some((item.entry.key.as_str(), item.message_id, item.rollback?))
                }),
            );
            tx.commit().await.map_err(database)?;
            return Ok(report);
        }
        let created: Vec<&ImportItem> = job
            .entries
            .iter()
            .filter(|item| {
                item.state == ImportItemState::Imported && !item.duplicate && item.rollback.is_none()
            })
            .collect();
        let mut message_ids: Vec<Uuid> = created.iter().filter_map(|item| item.message_id).collect();
        message_ids.sort_unstable();
        if !preview {
            let mut thread_ids: Vec<Uuid> =
                created.iter().filter_map(|item| item.thread_id).collect();
            thread_ids.sort_unstable();
            // Thread row locks block new messages and drafts in these threads
            // (their FK key-share lock) and project filing until commit.
            sqlx::query!(
                "SELECT id FROM email_threads WHERE id = ANY($1) AND link_id = $2 ORDER BY id FOR UPDATE",
                &thread_ids,
                job.target_link_id,
            )
            .fetch_all(&mut *tx)
            .await
            .map_err(database)?;
            // Message row locks block flag changes, new labels and replies;
            // label row locks block label removal.
            sqlx::query!(
                "SELECT id FROM email_messages WHERE id = ANY($1) AND link_id = $2 ORDER BY id FOR UPDATE",
                &message_ids,
                job.target_link_id,
            )
            .fetch_all(&mut *tx)
            .await
            .map_err(database)?;
            sqlx::query!(
                "SELECT message_id FROM email_message_labels WHERE message_id = ANY($1) ORDER BY message_id, label_id FOR UPDATE",
                &message_ids,
            )
            .fetch_all(&mut *tx)
            .await
            .map_err(database)?;
        }
        let facts: HashMap<Uuid, (Uuid, RollbackFacts)> = sqlx::query!(
            r#"
            SELECT m.id, m.thread_id, m.is_starred,
                ARRAY(SELECT l.provider_label_id FROM email_message_labels ml
                    JOIN email_labels l ON l.id = ml.label_id WHERE ml.message_id = m.id) AS "labels!",
                NOT EXISTS (SELECT 1 FROM email_messages o
                    WHERE o.thread_id = m.thread_id AND o.id <> m.id) AS "alone!",
                -- A historical reply this job imported is not an owner reply.
                EXISTS (SELECT 1 FROM email_messages r
                    WHERE r.replying_to_id = m.id AND r.id <> ALL($1)) AS "replied!",
                EXISTS (SELECT 1 FROM email_threads t
                    WHERE t.id = m.thread_id AND t.project_id IS NOT NULL) AS "filed!"
            FROM email_messages m WHERE m.id = ANY($1) AND m.link_id = $2
            "#,
            &message_ids,
            job.target_link_id,
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(database)?
        .into_iter()
        .map(|row| {
            (
                row.id,
                (
                    row.thread_id,
                    RollbackFacts {
                        exists: true,
                        labels: row.labels,
                        is_starred: row.is_starred,
                        alone_in_thread: row.alone,
                        replied_to: row.replied,
                        thread_filed: row.filed,
                    },
                ),
            )
        })
        .collect();
        let mut outcomes: Vec<(&str, Option<Uuid>, ImportRollbackOutcome)> = Vec::new();
        let mut removed_messages = Vec::new();
        let mut removed_threads = Vec::new();
        for item in job
            .entries
            .iter()
            .filter(|item| item.state == ImportItemState::Imported && item.rollback.is_none())
        {
            let outcome = if item.duplicate {
                ImportRollbackOutcome::KeptDuplicate
            } else {
                let (outcome, thread) = match item.message_id.and_then(|id| facts.get(&id)) {
                    Some((thread, facts)) => {
                        let mut facts = facts.clone();
                        facts.alone_in_thread &= Some(*thread) == item.thread_id;
                        (rollback_outcome(&item.entry, &facts), Some(*thread))
                    }
                    None => (
                        rollback_outcome(&item.entry, &RollbackFacts::default()),
                        None,
                    ),
                };
                if outcome == ImportRollbackOutcome::Removed {
                    removed_messages.extend(item.message_id);
                    removed_threads.extend(thread);
                }
                outcome
            };
            outcomes.push((item.entry.key.as_str(), item.message_id, outcome));
        }
        if preview {
            tx.commit().await.map_err(database)?;
            return Ok(rollback_report(id, job.state, true, outcomes));
        }
        // The source-blob deletion trigger queues every imported object for
        // the deferred cleanup worker; labels and contacts are shared and stay.
        sqlx::query!(
            "DELETE FROM email_messages WHERE id = ANY($1) AND link_id = $2",
            &removed_messages,
            job.target_link_id,
        )
        .execute(&mut *tx)
        .await
        .map_err(database)?;
        sqlx::query!(
            r#"
            DELETE FROM email_threads t WHERE t.id = ANY($1) AND t.link_id = $2
                AND NOT EXISTS (SELECT 1 FROM email_messages m WHERE m.thread_id = t.id)
            "#,
            &removed_threads,
            job.target_link_id,
        )
        .execute(&mut *tx)
        .await
        .map_err(database)?;
        let keys: Vec<String> = outcomes.iter().map(|(key, _, _)| (*key).into()).collect();
        let names: Vec<String> = outcomes
            .iter()
            .map(|(_, _, outcome)| outcome_name(*outcome).into())
            .collect();
        sqlx::query!(
            r#"
            UPDATE email_import_items i SET rollback = o.outcome
            FROM UNNEST($2::text[], $3::text[]) AS o(key, outcome)
            WHERE i.job_id = $1 AND i.key = o.key
            "#,
            id,
            &keys,
            &names,
        )
        .execute(&mut *tx)
        .await
        .map_err(database)?;
        sqlx::query!(
            "UPDATE email_import_jobs SET state = 'rolled_back', updated_at = now() WHERE id = $1",
            id,
        )
        .execute(&mut *tx)
        .await
        .map_err(database)?;
        let report = rollback_report(id, ImportState::RolledBack, false, outcomes);
        tx.commit().await.map_err(database)?;
        Ok(report)
    }
}

fn object_keys(blobs: &[ImportBlob]) -> Vec<String> {
    let mut keys: Vec<_> = blobs.iter().map(|blob| blob.key.clone()).collect();
    keys.sort_unstable();
    keys.dedup();
    keys
}
fn validate_blobs(
    message: &Message,
    entry: &ImportEntry,
    blobs: &[ImportBlob],
) -> Result<(), ImportError> {
    let originals: Vec<_> = blobs
        .iter()
        .filter(|blob| blob.attachment_provider_id.is_none())
        .collect();
    if originals.len() != 1
        || originals[0].sha256 != entry.sha256
        || u64::try_from(originals[0].size).ok() != Some(entry.size)
    {
        return Err(ImportError::Integrity);
    }
    let mut parts = HashSet::new();
    for blob in blobs
        .iter()
        .filter(|blob| blob.attachment_provider_id.is_some())
    {
        let part = blob
            .attachment_provider_id
            .as_ref()
            .ok_or(ImportError::Infrastructure)?;
        if !parts.insert(part)
            || !message.attachments.iter().any(|attachment| {
                attachment.provider_id.as_ref() == Some(part)
                    && attachment.size_bytes == Some(blob.size)
            })
        {
            return Err(ImportError::Integrity);
        }
    }
    if parts.len() != message.attachments.len() {
        return Err(ImportError::Integrity);
    }
    Ok(())
}
