//! What a person withheld from an agent: the standing levels of
//! `agent_object_access` below `read_content`.
//!
//! A share says who may open an object. A person may still keep an object
//! shared with an agent closed to it, so an agent's access is its share only
//! when nothing here withholds the object. Standing levels only: a grant for
//! one task never opens the object everywhere, because no caller of an access
//! check knows a verified task.

use std::collections::HashMap;

use agent_object_access_core::models::{AccessLevel as AgentLevel, ObjectKind};
use rox_user_id::{lowercased::Lowercase, user_id::RoxUserId};
use sqlx::{PgConnection, PgPool, Postgres, Transaction};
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

/// The start of a check: a transaction whose statements stop after a few
/// seconds, so a check under a bad plan fails, and a failed check refuses.
async fn begin(pool: &PgPool) -> Result<Transaction<'static, Postgres>, sqlx::Error> {
    let mut tx = Box::pin(pool.begin()).await?;
    sqlx::query!("SET LOCAL statement_timeout = '5s'")
        .execute(&mut *tx)
        .await?;
    Ok(tx)
}

/// One of a person's objects that levels are set on.
struct LevelledObject {
    owner: String,
    id: String,
}

/// An agent's standing levels on some objects of one kind.
#[derive(Default)]
struct StandingLevels {
    /// By owner.
    defaults: HashMap<String, AgentLevel>,
    /// By object, then owner.
    grants: HashMap<String, HashMap<String, AgentLevel>>,
}

impl StandingLevels {
    /// Reads the levels on their own, by index: joined to the objects, a plan
    /// from stale statistics rescans every level the agent holds per object.
    async fn load(
        tx: &mut PgConnection,
        agent: &str,
        kind: ObjectKind,
        objects: &[LevelledObject],
    ) -> Result<Self, sqlx::Error> {
        if objects.is_empty() {
            return Ok(Self::default());
        }
        let mut owners: Vec<String> = objects.iter().map(|object| object.owner.clone()).collect();
        owners.sort_unstable();
        owners.dedup();
        let mut ids: Vec<String> = objects.iter().map(|object| object.id.clone()).collect();
        ids.sort_unstable();
        ids.dedup();
        let mut levels = Self::default();
        let defaults = sqlx::query!(
            r#"
            SELECT user_id, level
            FROM agent_object_access_defaults
            WHERE agent_user_id = $1 AND object_kind = $2 AND user_id = ANY($3)
            "#,
            agent,
            kind.as_str(),
            &owners,
        )
        .fetch_all(&mut *tx)
        .await?;
        for row in defaults {
            levels.defaults.insert(row.user_id, parse(&row.level)?);
        }
        let grants = sqlx::query!(
            r#"
            SELECT user_id, object_id, level
            FROM agent_object_access_grants
            WHERE agent_user_id = $1
              AND object_kind = $2
              AND user_id = ANY($3)
              AND object_id = ANY($4)
              AND task_id IS NULL
              AND revoked_at IS NULL
              AND (expires_at IS NULL OR expires_at > now())
            "#,
            agent,
            kind.as_str(),
            &owners,
            &ids,
        )
        .fetch_all(&mut *tx)
        .await?;
        for row in grants {
            levels
                .grants
                .entry(row.object_id)
                .or_default()
                .insert(row.user_id, parse(&row.level)?);
        }
        Ok(levels)
    }

    /// The level held on `object`: its own, else its owner's default, else
    /// what agents had before levels existed.
    fn on(&self, object: &LevelledObject) -> AgentLevel {
        self.grants
            .get(&object.id)
            .and_then(|by_owner| by_owner.get(&object.owner))
            .or_else(|| self.defaults.get(&object.owner))
            .copied()
            .unwrap_or(AgentLevel::CURRENT_BEHAVIOUR)
    }
}

fn parse(level: &str) -> Result<AgentLevel, sqlx::Error> {
    AgentLevel::parse(level)
        .ok_or_else(|| sqlx::Error::Decode("unknown agent object access level".into()))
}

/// Keeps the lowest level of each object that is below `read_content`.
fn withhold<Id: std::hash::Hash + Eq>(
    withheld: &mut HashMap<Id, AgentLevel>,
    id: Id,
    level: AgentLevel,
) {
    if level >= AgentLevel::ReadContent {
        return;
    }
    withheld
        .entry(id)
        .and_modify(|lowest| *lowest = (*lowest).min(level))
        .or_insert(level);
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
    let agent = user.as_ref();
    let mut tx = begin(pool).await?;
    let documents: Vec<LevelledObject> = sqlx::query_as!(
        LevelledObject,
        r#"
        SELECT document.owner, document.id
        FROM "Document" document
        WHERE document.id = ANY($1)
          AND NOT EXISTS (
              SELECT 1 FROM document_sub_type
              WHERE document_sub_type.document_id = document.id
                AND document_sub_type.sub_type = 'task'
              OFFSET 0
          )
        "#,
        document_ids,
    )
    .fetch_all(&mut *tx)
    .await?;
    let levels = StandingLevels::load(&mut tx, agent, ObjectKind::Document, &documents).await?;
    for document in documents {
        let level = levels.on(&document);
        withhold(&mut withheld, document.id, level);
    }

    // The fences keep each lookup by key whatever the planner expects.
    let sources = sqlx::query!(
        r#"
        SELECT source.document_id AS "document_id!",
               origin.owner AS "owner!",
               origin.message_id AS "message_id!"
        FROM (
            SELECT document_id, email_attachment_id
            FROM document_email
            WHERE document_id = ANY($1)
            OFFSET 0
        ) source
        CROSS JOIN LATERAL (
            SELECT link.rox_id AS owner, message.id::text AS message_id
            FROM email_attachments attachment
            JOIN email_messages message ON message.id = attachment.message_id
            JOIN email_links link ON link.id = message.link_id
            WHERE attachment.id = source.email_attachment_id
            OFFSET 0
        ) origin
        "#,
        document_ids,
    )
    .fetch_all(&mut *tx)
    .await?;
    let (documents, messages): (Vec<String>, Vec<LevelledObject>) = sources
        .into_iter()
        .map(|row| {
            let message = LevelledObject {
                owner: row.owner,
                id: row.message_id,
            };
            (row.document_id, message)
        })
        .unzip();
    let levels = StandingLevels::load(&mut tx, agent, ObjectKind::EmailMessage, &messages).await?;
    for (document, message) in documents.into_iter().zip(&messages) {
        withhold(&mut withheld, document, levels.on(message));
    }
    tx.commit().await?;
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
    let mut tx = begin(pool).await?;
    let rows = sqlx::query!(
        r#"
        SELECT thread.id AS "thread_id!",
               thread.owner AS "owner!",
               message.id AS "message_id?"
        FROM (
            SELECT email_threads.id, link.rox_id AS owner
            FROM email_threads
            JOIN email_links link ON link.id = email_threads.link_id
            WHERE email_threads.id = ANY($1)
            OFFSET 0
        ) thread
        LEFT JOIN LATERAL (
            SELECT email_messages.id::text AS id
            FROM email_messages
            WHERE email_messages.thread_id = thread.id
            OFFSET 0
        ) message ON true
        "#,
        thread_ids,
    )
    .fetch_all(&mut *tx)
    .await?;
    let (threads, messages): (Vec<Uuid>, Vec<LevelledObject>) = rows
        .into_iter()
        .map(|row| {
            let message = LevelledObject {
                owner: row.owner,
                // No message has an empty id, so an empty thread gets its
                // owner's default.
                id: row.message_id.unwrap_or_default(),
            };
            (row.thread_id, message)
        })
        .unzip();
    let levels =
        StandingLevels::load(&mut tx, user.as_ref(), ObjectKind::EmailMessage, &messages).await?;
    for (thread, message) in threads.into_iter().zip(&messages) {
        withhold(&mut withheld, thread, levels.on(message));
    }
    tx.commit().await?;
    Ok(withheld)
}
