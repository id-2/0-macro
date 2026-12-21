//! Who reads a notice and which bot it is from: the language an owner uses
//! the app in, and a bot as notifications show it.

use bot_id::BotId;
use model_notifications::PingAgent;
use rox_user_id::user_id::RoxUserIdStr;
use sqlx::PgPool;

#[cfg(test)]
pub(super) mod test;

/// The languages notices are written in.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Wording {
    /// Also for a language there is no text in, and an unknown one.
    #[default]
    English,
    Russian,
}

/// Looks readers and bots up. Object-safe: whoever sends a notice holds it
/// erased. A notice is worth sending without either, so nothing here fails.
#[async_trait::async_trait]
pub(super) trait Readers: Send + Sync + 'static {
    /// The language `owner` chose, or else their team did.
    async fn wording(&self, owner: &RoxUserIdStr<'static>) -> Wording;

    /// The bot a notice is from.
    async fn bot(&self, bot: BotId) -> Option<PingAgent>;
}

/// [`Readers`] over the users, teams and bots tables.
pub(super) struct PgReaders(pub(super) PgPool);

#[async_trait::async_trait]
impl Readers for PgReaders {
    async fn wording(&self, owner: &RoxUserIdStr<'static>) -> Wording {
        let language = sqlx::query_scalar!(
            r#"
            SELECT COALESCE(person.language, (
                SELECT team.language FROM team_user AS member
                JOIN team ON team.id = member.team_id
                WHERE member.user_id = person.id AND team.language IS NOT NULL
                LIMIT 1
            )) AS language
            FROM "User" AS person WHERE person.id = $1
            "#,
            owner.as_ref(),
        )
        .fetch_optional(&self.0)
        .await
        .inspect_err(|error| tracing::warn!(?error, "could not read a reader's language"));
        match language.ok().flatten().flatten().as_deref() {
            Some("ru") => Wording::Russian,
            _ => Wording::English,
        }
    }

    async fn bot(&self, bot: BotId) -> Option<PingAgent> {
        let found = sqlx::query!(
            "SELECT name, avatar_url FROM bots WHERE id = $1",
            bot.as_uuid(),
        )
        .fetch_optional(&self.0)
        .await
        .inspect_err(|error| tracing::warn!(?error, "could not read the bot a notice is from"))
        .ok()??;
        Some(PingAgent {
            id: bot.as_uuid(),
            name: found.name,
            avatar_url: found.avatar_url,
        })
    }
}
