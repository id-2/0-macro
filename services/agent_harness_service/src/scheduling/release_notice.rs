//! Tells everyone who had private agents when they became personal bots what
//! changed, once each. The migrations of that release list whom to tell
//! (`personal_bot_release_notices`).

use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result};
use entity_kind::EntityType;
use model_notifications::{PingAgent, PingMetadata};
use notification_core::models::SendNotificationRequestBuilder;
use notification_core::service::NotificationIngress;
use rox_user_id::user_id::RoxUserIdStr;
use serde::Deserialize;
use sqlx::PgPool;
use sqlx::types::Json;
use uuid::Uuid;

use super::readers::{Readers, Wording};

#[cfg(test)]
mod test;

/// How often people who weren't told yet are looked for.
pub(super) const INTERVAL: Duration = Duration::from_secs(60);

/// Most people told in one pass.
const PER_PASS: i64 = 200;

/// The namespace the notices' ids are derived in, so sending one again, from
/// here or another instance, creates no second one. Fixed forever.
const NOTIFICATION_ID_NAMESPACE: Uuid = Uuid::from_u128(0x2f8e_6a11_4b0d_4c57_8a3e_91c4_70d2_5e36);

/// A bot whose tag repeated another's.
#[derive(Debug, Deserialize)]
struct Renamed {
    from: String,
    to: String,
}

/// Tell the next people who haven't been told.
#[tracing::instrument(name = "release_notice.send", skip_all, err)]
pub(super) async fn send_due<Ingress: NotificationIngress>(
    pool: &PgPool,
    ingress: &Ingress,
    readers: &Arc<dyn Readers>,
) -> Result<()> {
    let due = sqlx::query!(
        r#"
        SELECT user_id, renamed AS "renamed: Json<Vec<Renamed>>"
        FROM personal_bot_release_notices WHERE sent_at IS NULL
        ORDER BY user_id LIMIT $1
        "#,
        PER_PASS,
    )
    .fetch_all(pool)
    .await?;

    for notice in due {
        let sent = match RoxUserIdStr::try_from(notice.user_id.clone()) {
            Ok(owner) => tell(ingress, readers, owner, &notice.renamed).await,
            // An id nobody can be reached by would come up in every pass.
            Err(_) => Ok(()),
        };
        // One that fails doesn't hold up the others; the next pass tries it.
        if let Err(error) = sent {
            tracing::warn!(?error, "could not tell an owner about their personal bots");
            continue;
        }
        sqlx::query!(
            "UPDATE personal_bot_release_notices SET sent_at = now() WHERE user_id = $1",
            notice.user_id,
        )
        .execute(pool)
        .await?;
    }
    Ok(())
}

async fn tell<Ingress: NotificationIngress>(
    ingress: &Ingress,
    readers: &Arc<dyn Readers>,
    owner: RoxUserIdStr<'static>,
    renamed: &[Renamed],
) -> Result<()> {
    let wording = readers.wording(&owner).await;
    let request = SendNotificationRequestBuilder {
        notification_entity: EntityType::User.with_entity_string(owner.to_string()),
        secondary_notification_entity: None,
        notification: PingMetadata {
            body: body(wording, renamed),
            entity_name: None,
            agent: Some(PingAgent {
                id: bot_id::ROX_NEW_BOT_ID.as_uuid(),
                name: "Rox".to_owned(),
                avatar_url: None,
            }),
            message: None,
        },
        sender_id: None,
        recipient_ids: HashSet::from([owner.clone()]),
    }
    .into_request_with_id(Uuid::new_v5(
        &NOTIFICATION_ID_NAMESPACE,
        owner.as_ref().as_bytes(),
    ))
    .with_conn_gateway();
    ingress
        .send_notification(request)
        .await
        .map_err(|error| anyhow::anyhow!("{error}"))
        .context("could not send a release notice")?;
    Ok(())
}

fn body(wording: Wording, renamed: &[Renamed]) -> String {
    let (mut body, repeated, became) = match wording {
        Wording::English => (
            "Your private agents are now personal bots. Their automations keep running, but ask \
             you before they act outside Rox. Run an automation's trial once, and it can do what \
             the trial shows without asking. Rox now chooses the model for your bots."
                .to_owned(),
            " Some of your bots had the same tag, so these changed: ",
            "is now",
        ),
        Wording::Russian => (
            "Ваши личные агенты стали персональными ботами. Их автоматизации работают дальше, но \
             спрашивают вас, прежде чем сделать что-то за пределами Rox. Выполните пробный запуск \
             автоматизации один раз, и она сможет делать показанное в нём сама. Модель для ботов \
             теперь выбирает Rox."
                .to_owned(),
            " У некоторых ботов совпадали теги, поэтому они изменились: ",
            "теперь",
        ),
    };
    if !renamed.is_empty() {
        let changes: Vec<String> = renamed
            .iter()
            .map(|bot| format!("@{} {became} @{}", bot.from, bot.to))
            .collect();
        body.push_str(repeated);
        body.push_str(&changes.join(", "));
        body.push('.');
    }
    body
}
