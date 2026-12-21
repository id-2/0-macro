//! The one gate every paid run passes: a personal bot's by its owner's daily
//! limit, any other by its confirmed sponsorship.

use std::sync::Arc;

use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use futures::future::BoxFuture;
use rox_user_id::user_id::RoxUserIdStr;
use rox_uuid::Uuid;

use super::BotLimitKeeper;
use crate::models::{ActionPolicyError, ScheduledAction};
use crate::sponsorship::{
    ConfirmSponsorshipRequest, RevokeSponsorshipRequest, ScheduledSponsorshipGate,
    SponsorshipGrant, SponsorshipHold, SponsorshipHoldRequest, SponsorshipStatus, SponsorshipView,
};

/// Asks the daily limit about a personal bot's routine and `sponsorship` about
/// every other. The two are one gate so that no run can skip its sponsorship
/// without being held to a limit.
pub struct BotLimitGate {
    sponsorship: Arc<dyn ScheduledSponsorshipGate>,
    limits: Arc<BotLimitKeeper>,
}

impl BotLimitGate {
    pub fn new(
        sponsorship: Arc<dyn ScheduledSponsorshipGate>,
        limits: Arc<BotLimitKeeper>,
    ) -> Self {
        Self {
            sponsorship,
            limits,
        }
    }
}

/// A bot's routine has no payment terms to agree to or withdraw.
fn has_no_terms() -> anyhow::Error {
    ActionPolicyError::InvalidSponsorshipTerms(
        "a bot's routine is paid from its owner's daily limit for bots".to_owned(),
    )
    .into()
}

impl ScheduledSponsorshipGate for BotLimitGate {
    fn is_enforced(&self) -> bool {
        self.sponsorship.is_enforced()
    }

    fn authorize_queue_start<'a>(
        &'a self,
        action: &'a ScheduledAction,
    ) -> BoxFuture<'a, Result<Option<SponsorshipGrant>>> {
        let Some(bot) = &action.bot else {
            return self.sponsorship.authorize_queue_start(action);
        };
        Box::pin(async move {
            self.limits.check(action.owner_user()?, bot).await?;
            Ok(None)
        })
    }

    fn authorize_queued_action_id(
        &self,
        action_id: Uuid,
    ) -> BoxFuture<'_, Result<Option<SponsorshipGrant>>> {
        Box::pin(async move {
            match self.limits.bot_routine(action_id).await? {
                Some((owner, bot)) => {
                    self.limits.check(&owner, &bot).await?;
                    Ok(None)
                }
                None => self.sponsorship.authorize_queued_action_id(action_id).await,
            }
        })
    }

    fn authorize_spending(
        &self,
        action_id: Uuid,
        step: Option<u16>,
    ) -> BoxFuture<'_, Result<Option<SponsorshipGrant>>> {
        Box::pin(async move {
            if self.limits.bot_routine(action_id).await?.is_none() {
                return self.sponsorship.authorize_spending(action_id, step).await;
            }
            // Admits a run whose check found nothing paid, too.
            self.limits.admit(action_id).await?;
            Ok(None)
        })
    }

    fn authorize_paid_send<'a>(
        &'a self,
        action: &'a ScheduledAction,
        queued_grant: Option<&'a SponsorshipGrant>,
    ) -> BoxFuture<'a, Result<Option<SponsorshipGrant>>> {
        if action.bot.is_none() {
            return self.sponsorship.authorize_paid_send(action, queued_grant);
        }
        Box::pin(async move {
            self.limits
                .admit(action.id.context("persisted action required")?)
                .await?;
            Ok(None)
        })
    }

    fn view_sponsorship<'a>(
        &'a self,
        action: &'a ScheduledAction,
    ) -> BoxFuture<'a, Result<SponsorshipView>> {
        Box::pin(async move {
            let view = self.sponsorship.view_sponsorship(action).await?;
            if action.bot.is_none() {
                return Ok(view);
            }
            Ok(SponsorshipView {
                requires_paid_sponsorship: false,
                status: SponsorshipStatus::NotRequired,
                enabled: action.enabled,
                pause_reason: None,
                pause_reason_message: None,
                ..view
            })
        })
    }

    fn confirm_sponsorship<'a>(
        &'a self,
        action: &'a ScheduledAction,
        confirmed_by: &'a RoxUserIdStr<'static>,
        request: ConfirmSponsorshipRequest,
    ) -> BoxFuture<'a, Result<SponsorshipView>> {
        if action.bot.is_some() {
            return Box::pin(async { Err(has_no_terms()) });
        }
        self.sponsorship
            .confirm_sponsorship(action, confirmed_by, request)
    }

    fn revoke_sponsorship<'a>(
        &'a self,
        action: &'a ScheduledAction,
        revoked_by: &'a RoxUserIdStr<'static>,
        request: RevokeSponsorshipRequest,
    ) -> BoxFuture<'a, Result<SponsorshipView>> {
        if action.bot.is_some() {
            return Box::pin(async { Err(has_no_terms()) });
        }
        self.sponsorship
            .revoke_sponsorship(action, revoked_by, request)
    }

    fn handle_scope_change<'a>(&'a self, action: &'a ScheduledAction) -> BoxFuture<'a, Result<()>> {
        if action.bot.is_some() {
            return Box::pin(async { Ok(()) });
        }
        self.sponsorship.handle_scope_change(action)
    }

    fn reserve_paid_send<'a>(
        &'a self,
        grant: &'a SponsorshipGrant,
        request: SponsorshipHoldRequest,
    ) -> BoxFuture<'a, Result<Option<SponsorshipHold>>> {
        self.sponsorship.reserve_paid_send(grant, request)
    }

    fn release_paid_send(&self, hold_id: Uuid, invocation_id: Uuid) -> BoxFuture<'_, Result<()>> {
        self.sponsorship.release_paid_send(hold_id, invocation_id)
    }

    fn forfeit_expired_holds(
        &self,
        now: DateTime<Utc>,
        limit: i64,
    ) -> BoxFuture<'_, Result<usize>> {
        self.sponsorship.forfeit_expired_holds(now, limit)
    }
}
