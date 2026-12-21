//! Email-owned immutable occurrence ledger and atomic historical projection.
use super::EmailPgRepo;
use chrono::{DateTime, Utc};
use email_core::mail_import::{models::*, *};
use email_types::service::{message::Message, thread::Thread};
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
struct ItemRow {
    job_id: Uuid,
    key: String,
    state: String,
    message_id: Option<Uuid>,
    thread_id: Option<Uuid>,
    error: Option<String>,
    deleted: bool,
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
fn state_name(state: ImportState) -> &'static str {
    match state {
        ImportState::Planned => "planned",
        ImportState::Running => "running",
        ImportState::Paused => "paused",
        ImportState::Completed => "completed",
        ImportState::Cancelled => "cancelled",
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
async fn locked_job(conn: &mut PgConnection, actor: &str, id: Uuid) -> Result<JobRow, ImportError> {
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
    let job = sqlx::query_as!(JobRow,
        "SELECT id, owner_id, target_link_id, manifest, state, created_at, updated_at FROM email_import_jobs WHERE id = $1 AND owner_id = $2 FOR UPDATE",
        id, actor,
    ).fetch_optional(&mut *conn).await.map_err(database)?.ok_or(ImportError::NotFound)?;
    if job.target_link_id != target {
        return Err(ImportError::Conflict("destination changed"));
    }
    Ok(job)
}

async fn item_state(conn: &mut PgConnection, id: Uuid, key: &str) -> Result<String, ImportError> {
    sqlx::query_scalar!(
        "SELECT state FROM email_import_items WHERE job_id = $1 AND key = $2",
        id,
        key
    )
    .fetch_optional(&mut *conn)
    .await
    .map_err(database)?
    .ok_or(ImportError::NotFound)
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
            (i.state = 'imported' AND m.id IS NULL) AS "deleted!"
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
                        }
                    }
                    Ok(ImportItem {
                        entry,
                        state: item_state,
                        message_id: item.message_id,
                        thread_id: item.thread_id,
                        deleted: item.deleted,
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
                created_at: row.created_at,
                updated_at: row.updated_at,
            })
        })
        .collect()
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
            INSERT INTO email_import_jobs (id, owner_id, target_link_id, manifest)
            VALUES ($1,$2,$3,$4) ON CONFLICT (id) DO NOTHING RETURNING id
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
            let keys: Vec<_> = manifest
                .entries
                .iter()
                .map(|entry| entry.key.clone())
                .collect();
            sqlx::query!(
                r#"
                INSERT INTO email_import_items (job_id,key,ordinal)
                SELECT $1, entry.key, entry.ordinal::int
                FROM unnest($2::text[]) WITH ORDINALITY AS entry(key,ordinal)
            "#,
                manifest.id,
                &keys
            )
            .execute(&mut *tx)
            .await
            .map_err(database)?;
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
        let row = sqlx::query_as!(JobRow, r#"
            SELECT j.id,j.owner_id,j.target_link_id,j.manifest,j.state,j.created_at,j.updated_at
            FROM email_import_jobs j JOIN email_links l ON l.id = j.target_link_id
            WHERE j.id = $1 AND j.owner_id = $2 AND l.rox_id = $2 AND l.provider = 'ROX' AND l.disconnect_requested_at IS NULL AND l.deleting_at IS NULL
        "#, id, actor.as_ref()).fetch_optional(&mut *tx).await.map_err(database)?.ok_or(ImportError::NotFound)?;
        let result = assemble(&mut tx, vec![row])
            .await?
            .pop()
            .ok_or(ImportError::Infrastructure)?;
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
        let mut job = locked_job(&mut tx, actor.as_ref(), id).await?;
        let next = transition(state(&job.state)?, action)?;
        job.state = state_name(next).to_owned();
        job.updated_at = sqlx::query_scalar!(
            "UPDATE email_import_jobs SET state = $2, updated_at = now() WHERE id = $1 RETURNING updated_at",
            id, &job.state,
        ).fetch_one(&mut *tx).await.map_err(database)?;
        let result = assemble(&mut tx, vec![job])
            .await?
            .pop()
            .ok_or(ImportError::Infrastructure)?;
        tx.commit().await.map_err(database)?;
        Ok(result)
    }

    async fn stage(
        &self,
        actor: &RoxUserIdStr<'static>,
        id: Uuid,
        key: &str,
        blobs: &[ImportBlob],
    ) -> Result<Option<ImportJob>, ImportError> {
        let mut tx = begin(&self.pool).await?;
        let job = locked_job(&mut tx, actor.as_ref(), id).await?;
        if item_state(&mut tx, id, key).await? != "pending" {
            let result = assemble(&mut tx, vec![job])
                .await?
                .pop()
                .ok_or(ImportError::Infrastructure)?;
            tx.commit().await.map_err(database)?;
            return Ok(Some(result));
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
    ) -> Result<ImportJob, ImportError> {
        let before = ImportRepository::get(self, actor, id).await?;
        let item = before
            .entries
            .iter()
            .find(|item| item.entry.key == key)
            .ok_or(ImportError::NotFound)?;
        if item.state != ImportItemState::Pending {
            return Ok(before);
        }
        require_running(before.state)?;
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
        validate_blobs(&message, &item.entry, blobs)?;
        let mut tx = begin(&self.pool).await?;
        let mut job = locked_job(&mut tx, actor.as_ref(), id).await?;
        if item_state(&mut tx, id, key).await? != "pending" {
            let result = assemble(&mut tx, vec![job])
                .await?
                .pop()
                .ok_or(ImportError::Infrastructure)?;
            tx.commit().await.map_err(database)?;
            return Ok(result);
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
        sqlx::query!(r#"
            UPDATE email_import_items SET state = 'imported',message_id = $3,thread_id = $4,error = NULL
            WHERE job_id = $1 AND key = $2
        "#, id, key, message_id, thread_id).execute(&mut *tx).await.map_err(database)?;
        let next = sqlx::query!(r#"
            UPDATE email_import_jobs j SET
                state = CASE WHEN NOT EXISTS (SELECT 1 FROM email_import_items i WHERE i.job_id = j.id AND i.state = 'pending')
                    THEN 'completed' ELSE 'running' END, updated_at = now()
            WHERE j.id = $1 RETURNING state,updated_at
        "#, id).fetch_one(&mut *tx).await.map_err(database)?;
        job.state = next.state;
        job.updated_at = next.updated_at;
        let result = assemble(&mut tx, vec![job])
            .await?
            .pop()
            .ok_or(ImportError::Infrastructure)?;
        tx.commit().await.map_err(database)?;
        Ok(result)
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
                WHERE job_id = $1 AND key = $2 AND state = 'pending'
            "#,
                id,
                key,
                code,
                next
            )
            .execute(&mut *tx)
            .await
            .map_err(database)?;
            sqlx::query!(r#"
                UPDATE email_import_jobs j SET
                    state = CASE WHEN NOT EXISTS (SELECT 1 FROM email_import_items i WHERE i.job_id = j.id AND i.state = 'pending')
                        THEN 'completed' ELSE 'running' END, updated_at = now()
                WHERE j.id = $1
            "#, id).execute(&mut *tx).await.map_err(database)?;
        }
        tx.commit().await.map_err(database)?;
        Ok(())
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
