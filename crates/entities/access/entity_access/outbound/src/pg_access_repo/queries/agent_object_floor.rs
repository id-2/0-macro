//! What a person withheld from an agent: the standing levels of
//! `agent_object_access` below `read_content`.
//!
//! A share says who may open an object. A person may still keep an object
//! shared with an agent closed to it, so an agent's access is its share only
//! when nothing here withholds the object. Standing levels only: a grant for
//! one task never opens the object everywhere, because no caller of an access
//! check knows a verified task.

use std::collections::{HashMap, hash_map::Entry};

use agent_object_access_core::models::AccessLevel as AgentLevel;
use rox_user_id::{lowercased::Lowercase, user_id::RoxUserId};
use sqlx::PgPool;
use uuid::Uuid;

#[cfg(test)]
mod test;

/// Whether anyone set a level for this agent. Almost no agent has one, so the
/// checks below usually end here.
async fn has_levels(pool: &PgPool, agent: &str) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar!(
        r#"
        SELECT (
            EXISTS (
                SELECT 1 FROM agent_object_access_defaults WHERE agent_user_id = $1
            )
            OR EXISTS (
                SELECT 1 FROM agent_object_access_grants
                WHERE agent_user_id = $1 AND task_id IS NULL AND revoked_at IS NULL
            )
        ) AS "has_levels!"
        "#,
        agent,
    )
    .fetch_one(pool)
    .await
}

/// Keeps the lowest level of each object that is below `read_content`.
fn withhold<Id: std::hash::Hash + Eq>(
    withheld: &mut HashMap<Id, AgentLevel>,
    id: Id,
    level: &str,
) -> Result<(), sqlx::Error> {
    let level = AgentLevel::parse(level)
        .ok_or_else(|| sqlx::Error::Decode("unknown agent object access level".into()))?;
    if level >= AgentLevel::ReadContent {
        return Ok(());
    }
    match withheld.entry(id) {
        Entry::Occupied(mut lowest) => {
            let lowest = lowest.get_mut();
            *lowest = (*lowest).min(level);
        }
        Entry::Vacant(entry) => {
            entry.insert(level);
        }
    }
    Ok(())
}

/// The documents among `document_ids` whose owner keeps their content from
/// `user`, each with the level the agent holds instead. Empty for anyone who
/// is not an agent.
///
/// A document saved from an email attachment is also withheld while the
/// message it came from is. Tasks are documents in storage but another kind
/// of object, so a document level leaves them alone.
#[tracing::instrument(err, skip_all, fields(document_count = document_ids.len()))]
pub async fn documents_withheld_from_agent(
    pool: &PgPool,
    user: &RoxUserId<Lowercase<'_>>,
    document_ids: &[String],
) -> Result<HashMap<String, AgentLevel>, sqlx::Error> {
    let mut withheld = HashMap::new();
    if document_ids.is_empty()
        || !user.is_agent_account()
        || !has_levels(pool, user.as_ref()).await?
    {
        return Ok(withheld);
    }
    let rows = sqlx::query!(
        r#"
        SELECT document.id AS "document_id!",
               COALESCE(standing.level, preset.level, 'read_content') AS "level!"
        FROM "Document" document
        LEFT JOIN agent_object_access_grants standing
          ON standing.agent_user_id = $1
         AND standing.user_id = document.owner
         AND standing.object_kind = 'document'
         AND standing.object_id = document.id
         AND standing.task_id IS NULL
         AND standing.revoked_at IS NULL
         AND (standing.expires_at IS NULL OR standing.expires_at > now())
        LEFT JOIN agent_object_access_defaults preset
          ON preset.agent_user_id = $1
         AND preset.user_id = document.owner
         AND preset.object_kind = 'document'
        WHERE document.id = ANY($2)
          AND NOT EXISTS (
              SELECT 1 FROM document_sub_type
              WHERE document_sub_type.document_id = document.id
                AND document_sub_type.sub_type = 'task'
          )
        UNION ALL
        SELECT source.document_id,
               COALESCE(standing.level, preset.level, 'read_content')
        FROM document_email source
        JOIN email_attachments attachment ON attachment.id = source.email_attachment_id
        JOIN email_messages message ON message.id = attachment.message_id
        JOIN email_links link ON link.id = message.link_id
        LEFT JOIN agent_object_access_grants standing
          ON standing.agent_user_id = $1
         AND standing.user_id = link.rox_id
         AND standing.object_kind = 'email_message'
         AND standing.object_id = message.id::text
         AND standing.task_id IS NULL
         AND standing.revoked_at IS NULL
         AND (standing.expires_at IS NULL OR standing.expires_at > now())
        LEFT JOIN agent_object_access_defaults preset
          ON preset.agent_user_id = $1
         AND preset.user_id = link.rox_id
         AND preset.object_kind = 'email_message'
        WHERE source.document_id = ANY($2)
        "#,
        user.as_ref(),
        document_ids,
    )
    .fetch_all(pool)
    .await?;
    for row in rows {
        withhold(&mut withheld, row.document_id, &row.level)?;
    }
    Ok(withheld)
}

/// The email threads among `thread_ids` that hold a message whose mailbox
/// owner keeps its content from `user`, each with the lowest level the agent
/// holds on one of its messages. Empty for anyone who is not an agent.
///
/// A thread is read whole, so one withheld message withholds it. A thread
/// without messages follows its owner's level for all their mail.
#[tracing::instrument(err, skip_all, fields(thread_count = thread_ids.len()))]
pub async fn threads_withheld_from_agent(
    pool: &PgPool,
    user: &RoxUserId<Lowercase<'_>>,
    thread_ids: &[Uuid],
) -> Result<HashMap<Uuid, AgentLevel>, sqlx::Error> {
    let mut withheld = HashMap::new();
    if thread_ids.is_empty() || !user.is_agent_account() || !has_levels(pool, user.as_ref()).await?
    {
        return Ok(withheld);
    }
    let rows = sqlx::query!(
        r#"
        SELECT DISTINCT thread.id AS "thread_id!",
               COALESCE(standing.level, preset.level, 'read_content') AS "level!"
        FROM email_threads thread
        JOIN email_links link ON link.id = thread.link_id
        LEFT JOIN email_messages message ON message.thread_id = thread.id
        LEFT JOIN agent_object_access_grants standing
          ON standing.agent_user_id = $1
         AND standing.user_id = link.rox_id
         AND standing.object_kind = 'email_message'
         AND standing.object_id = message.id::text
         AND standing.task_id IS NULL
         AND standing.revoked_at IS NULL
         AND (standing.expires_at IS NULL OR standing.expires_at > now())
        LEFT JOIN agent_object_access_defaults preset
          ON preset.agent_user_id = $1
         AND preset.user_id = link.rox_id
         AND preset.object_kind = 'email_message'
        WHERE thread.id = ANY($2)
        "#,
        user.as_ref(),
        thread_ids,
    )
    .fetch_all(pool)
    .await?;
    for row in rows {
        withhold(&mut withheld, row.thread_id, &row.level)?;
    }
    Ok(withheld)
}
