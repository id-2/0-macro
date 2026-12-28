//! Composition of the support desk.

#[cfg(test)]
mod test;

use crate::{
    api::context::{AuthorizationService, EntityAccessService},
    config::Config,
};
use anyhow::Context;
use last_online_tracker_outbound::redis::RedisLastOnlineRepo;
use sqlx::PgPool;
use std::time::Duration;
use support_desk_core::{models::SupportSettings, service::SupportDeskService};
use support_desk_inbound::axum_router::SupportRouterState;
use support_desk_outbound::{pg_support_repo::PgSupportRepo, presence::LastOnlinePresence};
use tokio_util::sync::CancellationToken;

/// How often newcomers are given their support channel.
const PROVISION_INTERVAL: Duration = Duration::from_secs(60);

pub(crate) type SupportPresence = LastOnlinePresence<RedisLastOnlineRepo>;
pub(crate) type DssSupportDesk = SupportDeskService<PgSupportRepo, SupportPresence>;
pub(crate) type DssSupportState =
    SupportRouterState<PgSupportRepo, SupportPresence, EntityAccessService, AuthorizationService>;

/// The desk's account and operators. Half a configuration is a mistake, not a
/// desk that nobody answers.
fn settings(
    support_email: Option<&str>,
    operator_emails: Option<&str>,
) -> anyhow::Result<Option<SupportSettings>> {
    match (support_email, operator_emails) {
        (None, None) => Ok(None),
        (Some(support), Some(operators)) => SupportSettings::parse(support, operators).map(Some),
        _ => anyhow::bail!(
            "SUPPORT_USER_EMAIL and SUPPORT_OPERATOR_EMAILS must be set together or not at all"
        ),
    }
}

/// Build the desk from the service configuration.
pub(crate) async fn from_config(config: &Config, db: PgPool) -> anyhow::Result<DssSupportDesk> {
    let settings = settings(
        config.support_user_email.value(),
        config.support_operator_emails.value(),
    )?;
    let last_online = match config.last_online_redis_uri.value() {
        Some(uri) if settings.is_some() => Some(RedisLastOnlineRepo::new(
            redis::Client::open(uri)
                .context("invalid LAST_ONLINE_REDIS_URI")?
                .get_multiplexed_async_connection()
                .await
                .context("unable to connect to the last-online store")?,
        )),
        _ => None,
    };
    Ok(SupportDeskService::new(
        settings,
        PgSupportRepo::new(db),
        LastOnlinePresence(last_online),
    ))
}

/// Whether this deployment creates support channels.
pub(crate) fn creates_channels(config: &Config) -> bool {
    config.support_channels_enabled.value() == Some("true")
}

/// Keep giving workspaces, and people without one, their channel until shutdown.
pub(crate) async fn provision_channels(desk: DssSupportDesk, cancellation: CancellationToken) {
    let mut interval = tokio::time::interval(PROVISION_INTERVAL);
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            () = cancellation.cancelled() => return,
            _ = interval.tick() => {}
        }
        // The service records a failed round on its span; the next one retries.
        if let Ok(outcome) = desk.provision().await
            && outcome != Default::default()
        {
            tracing::info!(
                created = outcome.created,
                joined = outcome.joined,
                renamed = outcome.renamed,
                "support channels updated"
            );
        }
    }
}
