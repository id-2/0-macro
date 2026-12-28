//! What a person withheld from an agent: the standing levels of
//! `agent_object_access` below `read_content`, and content an external model
//! may not see. Whatever an agent opens enters its conversation, and every
//! agent's model is external today, so content without that permission is
//! withheld here, where it would be read. An executor that keeps content
//! inside Rox would make this depend on where the agent runs.
//!
//! A share says who may open an object. A person may still keep an object
//! shared with an agent closed to it, so an agent's access is its share only
//! when nothing here withholds the object. Standing levels only: a grant for
//! one task never opens the object everywhere, because no caller of an access
//! check knows a verified task.

use std::collections::HashMap;

use agent_object_access_core::models::{AccessLevel as AgentLevel, DenyReason, ObjectKind};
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

/// A stored level.
#[derive(Clone, Copy)]
struct StandingLevel {
    level: AgentLevel,
    external_model: bool,
}

impl StandingLevel {
    /// What agents had before levels existed.
    const CURRENT_BEHAVIOUR: Self = Self {
        level: AgentLevel::CURRENT_BEHAVIOUR,
        external_model: true,
    };

    fn parse(level: &str, external_model: bool) -> Result<Self, sqlx::Error> {
        let level = AgentLevel::parse(level)
            .ok_or_else(|| sqlx::Error::Decode("unknown agent object access level".into()))?;
        Ok(Self {
            level,
            external_model,
        })
    }

    /// The level left when it keeps content from the agent, and why.
    fn withholds(self) -> Option<(AgentLevel, DenyReason)> {
        if self.level < AgentLevel::ReadContent {
            Some((self.level, DenyReason::BelowLevel))
        } else if !self.external_model {
            // Everything below content stays open.
            Some((AgentLevel::ReadMetadata, DenyReason::ExternalModel))
        } else {
            None
        }
    }
}

/// An object withheld from an agent, and the person's object that decided.
struct Withheld {
    level: AgentLevel,
    reason: DenyReason,
    owner: String,
    kind: ObjectKind,
    object: String,
}

/// An agent's standing levels on some objects of one kind.
#[derive(Default)]
struct StandingLevels {
    /// By owner.
    defaults: HashMap<String, StandingLevel>,
    /// By object, then owner.
    grants: HashMap<String, HashMap<String, StandingLevel>>,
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
            SELECT user_id, level, external_model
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
            let level = StandingLevel::parse(&row.level, row.external_model)?;
            levels.defaults.insert(row.user_id, level);
        }
        let grants = sqlx::query!(
            r#"
            SELECT user_id, object_id, level, external_model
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
            let level = StandingLevel::parse(&row.level, row.external_model)?;
            levels
                .grants
                .entry(row.object_id)
                .or_default()
                .insert(row.user_id, level);
        }
        Ok(levels)
    }

    /// The level held on `object`: its own, else its owner's default, else
    /// what agents had before levels existed.
    fn on(&self, object: &LevelledObject) -> StandingLevel {
        self.grants
            .get(&object.id)
            .and_then(|by_owner| by_owner.get(&object.owner))
            .or_else(|| self.defaults.get(&object.owner))
            .copied()
            .unwrap_or(StandingLevel::CURRENT_BEHAVIOUR)
    }
}

/// Keeps the lowest level that withholds each `id`. `object` is the person's
/// object the level is on, which for a thread or a saved attachment is a
/// message.
fn withhold<Id: std::hash::Hash + Eq>(
    withheld: &mut HashMap<Id, Withheld>,
    id: Id,
    kind: ObjectKind,
    object: LevelledObject,
    level: StandingLevel,
) {
    let Some((level, reason)) = level.withholds() else {
        return;
    };
    if withheld
        .get(&id)
        .is_some_and(|lowest| lowest.level <= level)
    {
        return;
    }
    withheld.insert(
        id,
        Withheld {
            level,
            reason,
            owner: object.owner,
            kind,
            object: object.id,
        },
    );
}

fn levels<Id: std::hash::Hash + Eq>(withheld: HashMap<Id, Withheld>) -> HashMap<Id, AgentLevel> {
    withheld
        .into_iter()
        .map(|(id, withheld)| (id, withheld.level))
        .collect()
}

/// Puts a refusal in the person's log, once an hour for the same one: agents
/// retry. The refusal stands when it cannot be logged.
async fn log_refusal(pool: &PgPool, agent: &str, withheld: &Withheld) {
    if withheld.object.is_empty() {
        // A thread without messages: there is no object to name.
        return;
    }
    let need = match withheld.reason {
        DenyReason::ExternalModel => "external_model",
        DenyReason::BelowLevel | DenyReason::OutsideTask => "read_content",
    };
    if let Err(error) = insert_refusal(pool, agent, withheld, need).await {
        // The SQLSTATE only: a database message can quote the row, and a user
        // id is an email address.
        let code = error.as_database_error().and_then(|error| error.code());
        tracing::error!(
            code = code.as_deref().unwrap_or("none"),
            "refusal to an agent was not logged for its person"
        );
    }
}

async fn insert_refusal(
    pool: &PgPool,
    agent: &str,
    withheld: &Withheld,
    need: &str,
) -> Result<(), sqlx::Error> {
    let mut tx = begin(pool).await?;
    sqlx::query!(
        r#"
        INSERT INTO agent_object_access_denials (
            id, agent_user_id, user_id, object_kind, object_id, need, reason
        )
        SELECT $1, $2, $3, $4, $5, $6, $7
        WHERE NOT EXISTS (
            SELECT 1 FROM agent_object_access_denials earlier
            WHERE earlier.user_id = $3
              AND earlier.decided_at > now() - interval '1 hour'
              AND earlier.agent_user_id = $2
              AND earlier.object_kind = $4
              AND earlier.object_id = $5
              AND earlier.need = $6
              AND earlier.reason = $7
              AND earlier.task_id IS NULL
        )
        "#,
        Uuid::now_v7(),
        agent,
        withheld.owner,
        withheld.kind.as_str(),
        withheld.object,
        need,
        withheld.reason.as_str(),
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await
}

/// For an agent opening one document: the level it holds instead when the
/// owner withholds the content, which is then logged for them.
pub async fn refuse_document_to_agent(
    pool: &PgPool,
    user: &RoxUserId<Lowercase<'_>>,
    document_id: &str,
) -> Result<Option<AgentLevel>, sqlx::Error> {
    let withheld = withheld_documents(pool, user, &[document_id.to_owned()]).await?;
    let Some(withheld) = withheld.get(document_id) else {
        return Ok(None);
    };
    log_refusal(pool, user.as_ref(), withheld).await;
    Ok(Some(withheld.level))
}

/// [`refuse_document_to_agent`], for an email thread.
pub async fn refuse_thread_to_agent(
    pool: &PgPool,
    user: &RoxUserId<Lowercase<'_>>,
    thread_id: Uuid,
) -> Result<Option<AgentLevel>, sqlx::Error> {
    let withheld = withheld_threads(pool, user, &[thread_id]).await?;
    let Some(withheld) = withheld.get(&thread_id) else {
        return Ok(None);
    };
    log_refusal(pool, user.as_ref(), withheld).await;
    Ok(Some(withheld.level))
}

/// The documents among `document_ids` whose owner keeps their content from
/// `user`, each with the level the agent holds instead. Empty for anyone who
/// is not an agent.
///
/// A document saved from an email attachment is also withheld while the
/// message it came from is. Tasks are documents in storage but another kind
/// of object, so a document level leaves them alone.
pub async fn documents_withheld_from_agent(
    pool: &PgPool,
    user: &RoxUserId<Lowercase<'_>>,
    document_ids: &[String],
) -> Result<HashMap<String, AgentLevel>, sqlx::Error> {
    withheld_documents(pool, user, document_ids)
        .await
        .map(levels)
}

#[tracing::instrument(err, skip_all, fields(document_count = document_ids.len()))]
async fn withheld_documents(
    pool: &PgPool,
    user: &RoxUserId<Lowercase<'_>>,
    document_ids: &[String],
) -> Result<HashMap<String, Withheld>, sqlx::Error> {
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
        let id = document.id.clone();
        withhold(&mut withheld, id, ObjectKind::Document, document, level);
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
    for (document, message) in documents.into_iter().zip(messages) {
        let level = levels.on(&message);
        withhold(
            &mut withheld,
            document,
            ObjectKind::EmailMessage,
            message,
            level,
        );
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
pub async fn threads_withheld_from_agent(
    pool: &PgPool,
    user: &RoxUserId<Lowercase<'_>>,
    thread_ids: &[Uuid],
) -> Result<HashMap<Uuid, AgentLevel>, sqlx::Error> {
    withheld_threads(pool, user, thread_ids).await.map(levels)
}

#[tracing::instrument(err, skip_all, fields(thread_count = thread_ids.len()))]
async fn withheld_threads(
    pool: &PgPool,
    user: &RoxUserId<Lowercase<'_>>,
    thread_ids: &[Uuid],
) -> Result<HashMap<Uuid, Withheld>, sqlx::Error> {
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
    for (thread, message) in threads.into_iter().zip(messages) {
        let level = levels.on(&message);
        withhold(
            &mut withheld,
            thread,
            ObjectKind::EmailMessage,
            message,
            level,
        );
    }
    tx.commit().await?;
    Ok(withheld)
}
