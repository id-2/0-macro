//! The rules of personal bots that need the owner's other bots, and the
//! default bot every user is given.

use super::{PgBotsRepo, insert_agent};
use crate::owner_language::wording_of;
use ai_toolset::action_policy::Wording;
use anyhow::Context;
use bot_id::BotId;
use bots_core::{
    models::{BotOwner, CreateAgentRequest, DefaultBotClaim, MAX_PERSONAL_BOTS},
    ports::{BotRepo, KeyedCreation, PersonalBotRefusal},
};
use chrono::{DateTime, Utc};
use rox_user_id::user_id::RoxUserIdStr;
use uuid::Uuid;

type Tx<'a> = sqlx::Transaction<'a, sqlx::Postgres>;

impl PgBotsRepo {
    /// Whose personal bot this is, deleted or not; none for any other bot.
    pub async fn personal_owner(
        &self,
        bot_id: BotId,
    ) -> anyhow::Result<Option<RoxUserIdStr<'static>>> {
        sqlx::query_scalar!(
            r#"
            SELECT owner_user_id AS "owner!: RoxUserIdStr<'static>"
            FROM bots
            WHERE id = $1 AND personal AND owner_user_id IS NOT NULL
            "#,
            bot_id.as_uuid(),
        )
        .fetch_optional(&self.pool)
        .await
        .context("failed to read whose personal bot it is")
    }
}

/// Hold the owner's personal bots until the transaction ends, so counting them
/// and picking a handle stay true until the write that relies on it commits.
async fn hold_personal_bots(tx: &mut Tx<'_>, owner_user_id: &str) -> anyhow::Result<()> {
    sqlx::query!(
        "SELECT pg_advisory_xact_lock(hashtextextended('personal-bots:' || $1, 0))",
        owner_user_id,
    )
    .execute(&mut **tx)
    .await
    .context("failed to hold the owner's personal bots")?;
    Ok(())
}

/// The owner's live personal bots, oldest first.
async fn personal_bot_ids(tx: &mut Tx<'_>, owner_user_id: &str) -> anyhow::Result<Vec<BotId>> {
    let ids = sqlx::query_scalar!(
        r#"
        SELECT id
        FROM bots
        WHERE owner_user_id = $1
          AND personal
          AND deleted_at IS NULL
        ORDER BY created_at ASC, id ASC
        "#,
        owner_user_id,
    )
    .fetch_all(&mut **tx)
    .await
    .context("failed to list the owner's personal bots")?;
    Ok(ids.into_iter().map(BotId::new_from_uuid).collect())
}

/// The handles starting with `prefix` that a personal bot of this owner may
/// not take: those of their other personal bots and of their teams' bots.
async fn taken_handles(
    tx: &mut Tx<'_>,
    owner_user_id: &str,
    prefix: &str,
    except: Option<BotId>,
) -> anyhow::Result<Vec<String>> {
    sqlx::query_scalar!(
        r#"
        SELECT lower(handle) AS "handle!"
        FROM bots
        WHERE owner_user_id = $1
          AND personal
          AND deleted_at IS NULL
          AND starts_with(lower(handle), $2)
          AND id IS DISTINCT FROM $3
        UNION
        SELECT lower(b.handle)
        FROM team_user tu
        INNER JOIN bots b ON b.team_id = tu.team_id
        WHERE tu.user_id = $1
          AND b.deleted_at IS NULL
          AND starts_with(lower(b.handle), $2)
          AND b.id IS DISTINCT FROM $3
        "#,
        owner_user_id,
        prefix,
        except.map(BotId::as_uuid),
    )
    .fetch_all(&mut **tx)
    .await
    .context("failed to read the handles in use")
}

async fn require_free_handle(
    tx: &mut Tx<'_>,
    owner_user_id: &str,
    handle: &str,
    except: Option<BotId>,
) -> anyhow::Result<()> {
    let taken = taken_handles(tx, owner_user_id, handle, except).await?;
    if taken.iter().any(|taken| taken == handle) {
        return Err(anyhow::Error::new(PersonalBotRefusal::HandleTaken));
    }
    Ok(())
}

/// Hold the owner's personal bots and refuse one more past the limit or with
/// a taken handle. `bot_id` is the agent becoming personal, none for a new one.
pub(super) async fn admit_new(
    tx: &mut Tx<'_>,
    owner_user_id: &str,
    handle: &str,
    bot_id: Option<BotId>,
) -> anyhow::Result<()> {
    hold_personal_bots(tx, owner_user_id).await?;
    if personal_bot_ids(tx, owner_user_id).await?.len() >= MAX_PERSONAL_BOTS {
        return Err(anyhow::Error::new(PersonalBotRefusal::LimitReached));
    }
    require_free_handle(tx, owner_user_id, handle, bot_id).await
}

/// Hold the owner's personal bots before an existing agent is saved as one.
/// Saving a personal bot again passes whatever its owner's count, and with the
/// handle it has; a new handle must be free. An agent that was not one yet is
/// admitted as a new one is.
pub(super) async fn admit_saved(
    tx: &mut Tx<'_>,
    owner_user_id: &str,
    handle: &str,
    bot_id: BotId,
) -> anyhow::Result<()> {
    hold_personal_bots(tx, owner_user_id).await?;
    let current_handle = sqlx::query_scalar!(
        r#"
        SELECT handle
        FROM bots
        WHERE id = $1
          AND owner_user_id = $2
          AND personal
          AND deleted_at IS NULL
        "#,
        bot_id.as_uuid(),
        owner_user_id,
    )
    .fetch_optional(&mut **tx)
    .await
    .context("failed to read the bot's current handle")?;

    match current_handle {
        Some(current) if current.eq_ignore_ascii_case(handle) => Ok(()),
        Some(_) => require_free_handle(tx, owner_user_id, handle, Some(bot_id)).await,
        None => admit_new(tx, owner_user_id, handle, Some(bot_id)).await,
    }
}

/// The owner of a live personal bot, or none for any other bot.
pub(super) async fn personal_bot_owner(
    tx: &mut Tx<'_>,
    bot_id: BotId,
) -> anyhow::Result<Option<String>> {
    let owner = sqlx::query_scalar!(
        "SELECT owner_user_id FROM bots WHERE id = $1 AND personal AND deleted_at IS NULL",
        bot_id.as_uuid(),
    )
    .fetch_optional(&mut **tx)
    .await
    .context("failed to read whether the bot is personal")?;
    Ok(owner.flatten())
}

/// Whether the bot is the one its present owner was given to start with.
pub(super) async fn is_default_bot(tx: &mut Tx<'_>, bot_id: BotId) -> anyhow::Result<bool> {
    sqlx::query_scalar!(
        r#"
        SELECT EXISTS (
            SELECT 1
            FROM default_bots d
            INNER JOIN bots b ON b.id = d.bot_id
            WHERE d.bot_id = $1
              AND d.user_id = b.owner_user_id
              AND b.personal
        ) AS "is_default!"
        "#,
        bot_id.as_uuid(),
    )
    .fetch_one(&mut **tx)
    .await
    .context("failed to read whether the bot is its owner's default")
}

/// `base`, or `base-2`, `base-3`, … past the handles in `taken`.
fn free_handle(base: &str, taken: &[String]) -> String {
    let is_free =
        |handle: &String| !taken.contains(handle) && bot_id::system_bot_by_handle(handle).is_none();
    std::iter::once(base.to_owned())
        .chain((2_u32..).map(|suffix| format!("{base}-{suffix}")))
        .find(is_free)
        .expect("only finitely many handles are taken")
}

struct DefaultBotRecord {
    bot_id: Option<Uuid>,
    completed: bool,
}

/// The user's record, naming the default bot only while it is live and theirs.
async fn default_bot_record(
    executor: impl sqlx::PgExecutor<'_>,
    user_id: &str,
) -> anyhow::Result<Option<DefaultBotRecord>> {
    sqlx::query_as!(
        DefaultBotRecord,
        r#"
        SELECT b.id AS "bot_id?", d.completed_at IS NOT NULL AS "completed!"
        FROM default_bots d
        LEFT JOIN bots b
          ON b.id = d.bot_id
         AND b.owner_user_id = d.user_id
         AND b.personal
         AND b.deleted_at IS NULL
        WHERE d.user_id = $1
        "#,
        user_id,
    )
    .fetch_optional(executor)
    .await
    .context("failed to read the user's default bot")
}

impl PgBotsRepo {
    pub(super) async fn create_personal_bot_inner(
        &self,
        user_id: RoxUserIdStr<'static>,
        bot_id: BotId,
        req: CreateAgentRequest,
    ) -> anyhow::Result<KeyedCreation> {
        let mut tx = self
            .pool
            .begin()
            .await
            .context("failed to begin personal bot creation transaction")?;
        // Held first, so a repeat waits for the request that is creating it.
        hold_personal_bots(&mut tx, user_id.as_ref()).await?;
        let id_in_use = sqlx::query_scalar!(
            r#"SELECT EXISTS (SELECT 1 FROM bots WHERE id = $1) AS "in_use!""#,
            bot_id.as_uuid(),
        )
        .fetch_one(&mut *tx)
        .await
        .context("failed to look for the bot")?;
        if id_in_use {
            let owner = personal_bot_owner(&mut tx, bot_id).await?;
            drop(tx);
            let existing = match owner {
                Some(owner) if owner == user_id.as_ref() => self.get_agent(bot_id).await?,
                _ => None,
            };
            return Ok(existing.map_or(KeyedCreation::IdTaken, KeyedCreation::Existing));
        }

        admit_new(&mut tx, user_id.as_ref(), &req.handle, None).await?;
        let owner = BotOwner::User {
            user_id: user_id.as_ref().to_owned(),
        };
        let agent = insert_agent(&mut tx, bot_id, owner, &user_id, req).await?;
        tx.commit()
            .await
            .context("failed to commit personal bot creation transaction")?;
        Ok(KeyedCreation::Created(agent))
    }

    pub(super) async fn claim_default_bot_inner(
        &self,
        user_id: RoxUserIdStr<'static>,
        req: fn(Wording) -> CreateAgentRequest,
    ) -> anyhow::Result<DefaultBotClaim> {
        // Every visit after the first ends here, without a transaction.
        if let Some(record) = default_bot_record(&self.pool, user_id.as_ref()).await?
            && record.completed
        {
            return Ok(DefaultBotClaim {
                created: None,
                bot_id: record.bot_id.map(BotId::new_from_uuid),
                completed: true,
                personal_bot_ids: Vec::new(),
            });
        }

        let mut tx = self
            .pool
            .begin()
            .await
            .context("failed to begin default bot transaction")?;
        hold_personal_bots(&mut tx, user_id.as_ref()).await?;
        let personal_bot_ids = personal_bot_ids(&mut tx, user_id.as_ref()).await?;

        // Read again under the lock: another request may have created it.
        if let Some(record) = default_bot_record(&mut *tx, user_id.as_ref()).await? {
            return Ok(DefaultBotClaim {
                created: None,
                bot_id: record.bot_id.map(BotId::new_from_uuid),
                completed: record.completed,
                personal_bot_ids,
            });
        }

        let created = if personal_bot_ids.is_empty() {
            let wording = wording_of(&mut *tx, user_id.as_ref())
                .await
                .context("failed to read the user's language")?;
            let mut req = req(wording);
            let taken = taken_handles(&mut tx, user_id.as_ref(), &req.handle, None).await?;
            req.handle = free_handle(&req.handle, &taken);
            let owner = BotOwner::User {
                user_id: user_id.as_ref().to_owned(),
            };
            let bot_id = BotId::new_from_uuid(rox_uuid::generate_uuid_v7());
            let mut agent = insert_agent(&mut tx, bot_id, owner, &user_id, req).await?;
            agent.is_default = true;
            Some(agent)
        } else {
            None
        };
        let bot_id = created.as_ref().map(|agent| agent.bot.id);
        sqlx::query!(
            "INSERT INTO default_bots (user_id, bot_id) VALUES ($1, $2)",
            user_id.as_ref(),
            bot_id.map(BotId::as_uuid),
        )
        .execute(&mut *tx)
        .await
        .context("failed to record the user's default bot")?;
        tx.commit()
            .await
            .context("failed to commit default bot transaction")?;

        Ok(DefaultBotClaim {
            created,
            bot_id,
            completed: false,
            personal_bot_ids: bot_id.map_or(personal_bot_ids, |bot_id| vec![bot_id]),
        })
    }

    pub(super) async fn complete_default_bot_inner(
        &self,
        user_id: RoxUserIdStr<'static>,
    ) -> anyhow::Result<()> {
        sqlx::query!(
            "UPDATE default_bots SET completed_at = now() WHERE user_id = $1 AND completed_at IS NULL",
            user_id.as_ref(),
        )
        .execute(&self.pool)
        .await
        .context("failed to record a finished default bot")?;
        Ok(())
    }

    pub(super) async fn rename_untouched_default_bot_inner(
        &self,
        user_id: &RoxUserIdStr<'static>,
        name: &str,
    ) -> anyhow::Result<Option<(BotId, DateTime<Utc>)>> {
        // Every change to a bot's profile or settings moves `updated_at`.
        let renamed = sqlx::query!(
            r#"
            UPDATE bots AS bot
            SET name = $2, updated_at = now()
            FROM default_bots AS given
            WHERE given.user_id = $1
              AND bot.id = given.bot_id
              AND bot.owner_user_id = given.user_id
              AND bot.personal
              AND bot.deleted_at IS NULL
              AND bot.updated_at = bot.created_at
              AND bot.name <> $2
            RETURNING bot.id, bot.updated_at
            "#,
            user_id.as_ref(),
            name,
        )
        .fetch_optional(&self.pool)
        .await
        .context("failed to rename the user's default bot")?;
        Ok(renamed.map(|bot| (BotId::new_from_uuid(bot.id), bot.updated_at)))
    }
}
