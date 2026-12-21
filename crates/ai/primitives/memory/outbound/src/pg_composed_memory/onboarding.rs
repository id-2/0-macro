//! Explicit memory is still one CAS-protected document. Track only imported lines;
//! a manual replace/delete changes ownership even if the text subsequently matches.
use super::DbResult;
use memory_core::{
    models::{ExplicitMemory, MemoryEdit, MemoryRollbackCounts},
    ports::{MemoryError, Result},
};
use rox_user_id::user_id::RoxUserIdStr;
use rox_uuid::{Uuid, generate_uuid_v7};
use serde::{Deserialize, Serialize};
use sqlx::{PgExecutor, PgPool, Postgres, Transaction, types::Json};
use std::collections::HashSet;

#[derive(Deserialize, Serialize)]
struct LineOrigin {
    /// One-based line position at the stored onboarding revision.
    line: usize,
    run_id: Uuid,
    id: Uuid,
}

#[derive(Default)]
struct StoredMemory {
    content: String,
    revision: i64,
    origins: Vec<LineOrigin>,
}

type Tx<'a> = Transaction<'a, Postgres>;

/// Lock the caller's run and report whether its intake was frozen for rollback.
async fn lock_owned_run(tx: &mut Tx<'_>, user: &RoxUserIdStr<'_>, run_id: Uuid) -> Result<bool> {
    sqlx::query_scalar::<_, bool>(
        "SELECT rollback_started_at IS NOT NULL FROM byo_onboarding_run \
         WHERE id = $1 AND user_id = $2 FOR UPDATE",
    )
    .bind(run_id)
    .bind(user.as_ref())
    .fetch_optional(&mut **tx)
    .await
    .db()?
    .ok_or(MemoryError::ImportRunUnavailable)
}

pub(super) async fn require_active_run<'e>(
    executor: impl PgExecutor<'e>,
    user: &RoxUserIdStr<'_>,
    run_id: Uuid,
) -> Result<()> {
    let allowed = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS (SELECT 1 FROM byo_onboarding_run WHERE id = $1 AND user_id = $2 \
         AND state = 'active' AND rollback_started_at IS NULL \
         AND updated_at > clock_timestamp() - INTERVAL '24 hours')",
    )
    .bind(run_id)
    .bind(user.as_ref())
    .fetch_one(executor)
    .await
    .db()?;
    allowed
        .then_some(())
        .ok_or(MemoryError::ImportRunUnavailable)
}

async fn lock_explicit(
    tx: &mut Tx<'_>,
    user: &RoxUserIdStr<'_>,
    create: bool,
) -> Result<StoredMemory> {
    if create {
        sqlx::query("INSERT INTO memory_explicit (user_id) VALUES ($1) ON CONFLICT DO NOTHING")
            .bind(user.as_ref())
            .execute(&mut **tx)
            .await
            .db()?;
    }
    let row = sqlx::query_as::<_, (String, i64, Option<i64>, Json<Vec<LineOrigin>>)>(
        "SELECT content, revision, onboarding_revision, onboarding_lines \
         FROM memory_explicit WHERE user_id = $1 FOR UPDATE",
    )
    .bind(user.as_ref())
    .fetch_optional(&mut **tx)
    .await
    .db()?;
    Ok(row.map_or_else(
        StoredMemory::default,
        |(content, revision, anchor, Json(origins))| {
            StoredMemory {
                content,
                revision,
                // An older process that does not know about origins may have edited this document.
                origins: if anchor == Some(revision) {
                    origins
                } else {
                    Vec::new()
                },
            }
        },
    ))
}

async fn write_explicit(
    tx: &mut Tx<'_>,
    user: &RoxUserIdStr<'_>,
    expected: i64,
    content: &str,
    origins: &[LineOrigin],
) -> Result<i64> {
    sqlx::query_scalar::<_, i64>(
        "UPDATE memory_explicit SET content = $2, revision = revision + 1, updated_at = NOW(), \
         onboarding_revision = revision + 1, onboarding_lines = $4 \
         WHERE user_id = $1 AND revision = $3 RETURNING revision",
    )
    .bind(user.as_ref())
    .bind(content)
    .bind(expected)
    .bind(Json(origins))
    .fetch_optional(&mut **tx)
    .await
    .db()?
    .ok_or(MemoryError::Conflict)
}

pub(super) async fn save_manual_edit(
    pool: &PgPool,
    user: &RoxUserIdStr<'_>,
    expected: i64,
    content: &str,
    edit: &MemoryEdit,
) -> Result<ExplicitMemory> {
    let mut tx = pool.begin().await.db()?;
    let mut current = lock_explicit(&mut tx, user, true).await?;
    if current.revision != expected {
        return Err(MemoryError::Conflict);
    }

    let (line, disposition) = match *edit {
        MemoryEdit::Insert { line, .. } => (line, None),
        MemoryEdit::Replace { line, .. } => (line, Some("preserved")),
        MemoryEdit::Delete { line } => (line, Some("deleted")),
    };
    if let Some(disposition) = disposition
        && let Ok(index) = current
            .origins
            .binary_search_by_key(&line, |origin| origin.line)
    {
        let origin = current.origins.remove(index);
        sqlx::query(
            "UPDATE byo_onboarding_item SET details = jsonb_build_object('state', $3::text) \
             WHERE run_id = $1 AND kind = 'memory' AND item_key = $2 AND details->>'state' = 'active'",
        )
        .bind(origin.run_id)
        .bind(origin.id.to_string())
        .bind(disposition)
        .execute(&mut *tx)
        .await
        .db()?;
    }
    for origin in &mut current.origins {
        match edit {
            MemoryEdit::Insert { .. } if origin.line >= line => origin.line += 1,
            MemoryEdit::Delete { .. } if origin.line > line => origin.line -= 1,
            _ => {}
        }
    }
    let revision = write_explicit(&mut tx, user, expected, content, &current.origins).await?;
    tx.commit().await.db()?;
    Ok(ExplicitMemory {
        content: content.to_owned(),
        revision,
    })
}

pub(super) async fn save_import(
    pool: &PgPool,
    user: &RoxUserIdStr<'_>,
    run_id: Uuid,
    expected: i64,
    content: &str,
    appended: usize,
) -> Result<()> {
    let mut tx = pool.begin().await.db()?;
    if lock_owned_run(&mut tx, user, run_id).await? {
        return Err(MemoryError::ImportRunUnavailable);
    }
    let mut current = lock_explicit(&mut tx, user, appended != 0).await?;
    // Check the time after acquiring both locks rather than using transaction time.
    require_active_run(&mut *tx, user, run_id).await?;
    if current.revision != expected {
        return Err(MemoryError::Conflict);
    }
    if appended != 0 {
        let first_line = content.lines().count() - appended + 1;
        let ids: Vec<_> = (0..appended)
            .map(|index| {
                let id = generate_uuid_v7();
                current.origins.push(LineOrigin {
                    line: first_line + index,
                    run_id,
                    id,
                });
                id
            })
            .collect();
        write_explicit(&mut tx, user, expected, content, &current.origins).await?;
        sqlx::query(
            "INSERT INTO byo_onboarding_item (run_id, kind, item_key, details) \
             SELECT $1, 'memory', id::text, '{\"state\":\"active\"}'::jsonb \
             FROM unnest($2::uuid[]) AS item(id)",
        )
        .bind(run_id)
        .bind(&ids)
        .execute(&mut *tx)
        .await
        .db()?;
        sqlx::query("UPDATE byo_onboarding_run SET updated_at = clock_timestamp() WHERE id = $1")
            .bind(run_id)
            .execute(&mut *tx)
            .await
            .db()?;
    }
    tx.commit().await.db()?;
    Ok(())
}

/// Roll back this frozen run's imported memory in the coordinator's transaction. Counts are
/// durable across retries; a manual replacement is preserved and a manual deletion
/// is excluded from both counts. Unknown ownership is always treated as preserved.
pub async fn rollback_onboarding_memory(
    tx: &mut Transaction<'_, Postgres>,
    user: &RoxUserIdStr<'_>,
    run_id: Uuid,
) -> Result<MemoryRollbackCounts> {
    if !lock_owned_run(tx, user, run_id).await? {
        return Err(MemoryError::ImportRunUnavailable);
    }
    let mut current = lock_explicit(tx, user, false).await?;
    let active: HashSet<String> = sqlx::query_scalar::<_, String>(
        "SELECT item_key FROM byo_onboarding_item WHERE run_id = $1 AND kind = 'memory' \
         AND details->>'state' = 'active'",
    )
    .bind(run_id)
    .fetch_all(&mut **tx)
    .await
    .db()?
    .into_iter()
    .collect();

    if !active.is_empty() {
        let mut line_numbers = Vec::new();
        let mut keys = Vec::new();
        let line_count = current.content.lines().count();
        current.origins.retain_mut(|origin| {
            if origin.run_id == run_id {
                let key = origin.id.to_string();
                if origin.line <= line_count && active.contains(&key) {
                    line_numbers.push(origin.line);
                    keys.push(key);
                }
                false
            } else {
                origin.line -= line_numbers.len();
                true
            }
        });
        if !line_numbers.is_empty() {
            let mut to_remove = line_numbers.into_iter().peekable();
            let mut kept = current
                .content
                .lines()
                .enumerate()
                .filter_map(|(index, line)| {
                    if to_remove.next_if_eq(&(index + 1)).is_some() {
                        None
                    } else {
                        Some(line)
                    }
                });
            let mut content = String::with_capacity(current.content.len());
            if let Some(first) = kept.next() {
                content.push_str(first);
                for line in kept {
                    content.push('\n');
                    content.push_str(line);
                }
            }
            write_explicit(tx, user, current.revision, &content, &current.origins).await?;
        }
        sqlx::query(
            "UPDATE byo_onboarding_item SET details = jsonb_build_object('state', \
             CASE WHEN item_key = ANY($2::text[]) THEN 'removed' ELSE 'preserved' END) \
             WHERE run_id = $1 AND kind = 'memory' AND details->>'state' = 'active'",
        )
        .bind(run_id)
        .bind(&keys)
        .execute(&mut **tx)
        .await
        .db()?;
    }

    let (removed, preserved) = sqlx::query_as::<_, (i64, i64)>(
        "SELECT COUNT(*) FILTER (WHERE details->>'state' = 'removed'), \
         COUNT(*) FILTER (WHERE details->>'state' = 'preserved') \
         FROM byo_onboarding_item WHERE run_id = $1 AND kind = 'memory'",
    )
    .bind(run_id)
    .fetch_one(&mut **tx)
    .await
    .db()?;
    Ok(MemoryRollbackCounts {
        removed: removed as usize,
        preserved: preserved as usize,
    })
}
