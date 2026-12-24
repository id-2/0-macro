//! Queries of `bot_template_origin`.

use std::collections::BTreeMap;

use uuid::Uuid;

use super::{PgLifecycleError, PgTx, malformed, port};
use crate::domain::bot_template::{BotInstall, BotLocale, BotOrigin, PartDigest};
use crate::domain::models::{OperationId, PackageId, PortError, UserId, Version};

struct Row {
    bot_id: Uuid,
    user_id: String,
    operation_id: Uuid,
    template_id: String,
    template_version: String,
    locale: String,
    timezone: String,
    instructions_digest: String,
    skills_digest: String,
    automation_digests: serde_json::Value,
}

impl TryFrom<Row> for BotOrigin {
    type Error = PortError;

    fn try_from(row: Row) -> Result<Self, PortError> {
        let automations: BTreeMap<String, PartDigest> =
            serde_json::from_value(row.automation_digests).map_err(PgLifecycleError::from)?;
        Ok(BotOrigin {
            bot_id: row.bot_id,
            user_id: UserId::new(row.user_id),
            operation_id: OperationId(row.operation_id),
            template_id: PackageId::parse(&row.template_id)
                .map_err(|_| malformed("template id"))?,
            version: Version::parse(&row.template_version)
                .map_err(|_| malformed("template version"))?,
            install: BotInstall {
                locale: BotLocale::parse(&row.locale).ok_or_else(|| malformed("locale"))?,
                timezone: row.timezone.parse().map_err(|_| malformed("time zone"))?,
            },
            instructions: PartDigest::from_stored(row.instructions_digest),
            skills: PartDigest::from_stored(row.skills_digest),
            automations,
        })
    }
}

fn digests(origin: &BotOrigin) -> Result<serde_json::Value, PortError> {
    Ok(serde_json::to_value(&origin.automations).map_err(PgLifecycleError::from)?)
}

pub(super) async fn insert(tx: &mut PgTx, origin: &BotOrigin) -> Result<(), PortError> {
    sqlx::query!(
        r#"INSERT INTO bot_template_origin (
               bot_id, user_id, operation_id, template_id, template_version, locale, timezone,
               instructions_digest, skills_digest, automation_digests)
           VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)"#,
        origin.bot_id,
        origin.user_id.as_str(),
        origin.operation_id.0,
        origin.template_id.as_str(),
        origin.version.as_str(),
        origin.install.locale.as_str(),
        origin.install.timezone.name(),
        origin.instructions.as_str(),
        origin.skills.as_str(),
        digests(origin)?
    )
    .execute(tx.connection())
    .await
    .map_err(port)?;
    Ok(())
}

pub(super) async fn of_user(tx: &mut PgTx, user_id: &UserId) -> Result<Vec<BotOrigin>, PortError> {
    sqlx::query_as!(
        Row,
        r#"SELECT bot_id, user_id, operation_id, template_id, template_version, locale, timezone,
                  instructions_digest, skills_digest, automation_digests
           FROM bot_template_origin
           WHERE user_id = $1
           ORDER BY created_at"#,
        user_id.as_str()
    )
    .fetch_all(tx.connection())
    .await
    .map_err(port)?
    .into_iter()
    .map(BotOrigin::try_from)
    .collect()
}

pub(super) async fn lock_installs(tx: &mut PgTx, user_id: &UserId) -> Result<(), PortError> {
    sqlx::query!(
        "SELECT pg_advisory_xact_lock(hashtextextended('bot-template-install:' || $1::text, 0))",
        user_id.as_str()
    )
    .fetch_one(tx.connection())
    .await
    .map_err(port)?;
    Ok(())
}

pub(super) async fn lock(
    tx: &mut PgTx,
    user_id: &UserId,
    bot_id: Uuid,
) -> Result<Option<BotOrigin>, PortError> {
    sqlx::query_as!(
        Row,
        r#"SELECT bot_id, user_id, operation_id, template_id, template_version, locale, timezone,
                  instructions_digest, skills_digest, automation_digests
           FROM bot_template_origin
           WHERE bot_id = $1 AND user_id = $2
           FOR UPDATE"#,
        bot_id,
        user_id.as_str()
    )
    .fetch_optional(tx.connection())
    .await
    .map_err(port)?
    .map(BotOrigin::try_from)
    .transpose()
}

pub(super) async fn update(tx: &mut PgTx, origin: &BotOrigin) -> Result<(), PortError> {
    sqlx::query!(
        r#"UPDATE bot_template_origin
           SET template_version = $2, instructions_digest = $3, skills_digest = $4,
               automation_digests = $5, updated_at = now()
           WHERE bot_id = $1"#,
        origin.bot_id,
        origin.version.as_str(),
        origin.instructions.as_str(),
        origin.skills.as_str(),
        digests(origin)?
    )
    .execute(tx.connection())
    .await
    .map_err(port)?;
    Ok(())
}

pub(super) async fn delete(tx: &mut PgTx, bot_id: Uuid) -> Result<(), PortError> {
    sqlx::query!("DELETE FROM bot_template_origin WHERE bot_id = $1", bot_id)
        .execute(tx.connection())
        .await
        .map_err(port)?;
    Ok(())
}
