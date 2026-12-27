//! Fail-closed ordering for the durable part of account deletion.

use std::collections::HashSet;

use rootcause::Report;
use rox_user_id::user_id::RoxUserIdStr;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::service::account_lifecycle::{ClosedAccount, ErasureReceipt, record_erasure_receipt};

/// Receipt outcome recorded into `account_erasure_receipt` when a service step erased its data.
pub const ERASURE_OUTCOME_ERASED: &str = "erased";
/// Receipt outcome recorded when a service step failed; erasure must not be marked.
pub const ERASURE_OUTCOME_FAILED: &str = "failed";
/// Receipt outcome recorded when a service deliberately keeps data (e.g. the
/// closure and audit rows, which are retained for accountability).
pub const ERASURE_OUTCOME_RETAINED: &str = "retained";
/// Receipt outcome recorded when a step is blocked pending owner review
/// (e.g. shared team resources that refuse to untie).
pub const ERASURE_OUTCOME_BLOCKED: &str = "blocked";

/// Erasure receipt service: scheduled work stopped before sessions tear down.
pub const ERASURE_SERVICE_SCHEDULED_ACTIONS: &str = "scheduled_actions";
/// Erasure receipt service: agent sessions deleted through the harness.
pub const ERASURE_SERVICE_AGENT_SESSIONS: &str = "agent_sessions";
/// Erasure receipt service: agent teammate mailbox released.
pub const ERASURE_SERVICE_AGENT_MAILBOX: &str = "agent_mailbox";
/// Erasure receipt service: teams left / owned teams deleted.
pub const ERASURE_SERVICE_TEAMS: &str = "teams";
/// Erasure receipt service: documents, chats, and projects deleted.
pub const ERASURE_SERVICE_ITEMS: &str = "items";
/// Erasure receipt service: onboarding row deleted.
pub const ERASURE_SERVICE_ONBOARDING: &str = "onboarding";
/// Erasure receipt service: contact lists dropped.
pub const ERASURE_SERVICE_CONTACTS: &str = "contacts";
/// Erasure receipt service: profile rows deleted.
pub const ERASURE_SERVICE_PROFILE: &str = "profile";
/// Erasure receipt service: billing customer deleted once every profile is gone.
pub const ERASURE_SERVICE_BILLING_CUSTOMER: &str = "billing_customer";
/// Erasure receipt service: account row deleted after all profiles are cleaned up.
pub const ERASURE_SERVICE_ACCOUNT: &str = "account";
/// Informational receipt service: closure and audit rows are kept by design.
pub const ERASURE_SERVICE_CLOSURE_AUDIT: &str = "closure_audit";

/// Every gateway step whose receipt must read `erased` (or `retained`) before
/// the closure may be marked erased.
pub const REQUIRED_ERASURE_SERVICES: &[&str] = &[
    ERASURE_SERVICE_SCHEDULED_ACTIONS,
    ERASURE_SERVICE_AGENT_SESSIONS,
    ERASURE_SERVICE_AGENT_MAILBOX,
    ERASURE_SERVICE_TEAMS,
    ERASURE_SERVICE_ITEMS,
    ERASURE_SERVICE_ONBOARDING,
    ERASURE_SERVICE_CONTACTS,
    ERASURE_SERVICE_PROFILE,
    ERASURE_SERVICE_BILLING_CUSTOMER,
    ERASURE_SERVICE_ACCOUNT,
];

/// True when every required service has a successful (`erased`/`retained`)
/// receipt for the generation and none failed or was blocked.
pub fn receipts_cover_required(receipts: &[ErasureReceipt]) -> bool {
    REQUIRED_ERASURE_SERVICES.iter().all(|service| {
        receipts.iter().any(|receipt| {
            receipt.service == *service
                && (receipt.outcome == ERASURE_OUTCOME_ERASED
                    || receipt.outcome == ERASURE_OUTCOME_RETAINED)
        })
    })
}

/// Outcome of one erased service step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErasureStepOutcome {
    pub service: &'static str,
    pub outcome: &'static str,
    pub detail: Option<String>,
}

/// Result of a receipted erasure run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErasureRunOutcome {
    /// Every required service erased; receipts are all successful.
    Complete,
    /// A blocker (e.g. shared team resources that refuse to untie) needs owner
    /// review: nothing past it was erased. The caller records the block via
    /// `block_erasure` with a reason and review date.
    Blocked {
        service: &'static str,
        reason: String,
    },
    /// A step failed: state stays closed so a retry continues from the receipts.
    Failed { service: &'static str },
}

#[cfg(test)]
mod test;

/// Owning services and persistence needed to remove an account.
pub trait UserDeletionGateway: Send + Sync {
    /// Stop future scheduled work before tearing down sessions.
    fn delete_scheduled_actions(
        &self,
        user: &RoxUserIdStr<'static>,
    ) -> impl Future<Output = Result<(), Report>> + Send;
    /// Delete sessions through the harness so live resources are released first.
    fn delete_agent_sessions(
        &self,
        user: &RoxUserIdStr<'static>,
    ) -> impl Future<Output = Result<(), Report>> + Send;
    /// Delete an agent teammate's email mailbox and its mail through
    /// email_service; anyone without one is done.
    fn delete_agent_mailbox(
        &self,
        user: &RoxUserIdStr<'static>,
    ) -> impl Future<Output = Result<(), Report>> + Send;
    /// Delete the teams the user owns and leave the rest through the teams
    /// service, so subscriptions, member roles, and team events are handled
    /// instead of the membership silently cascading away with the profile.
    fn leave_teams(
        &self,
        user: &RoxUserIdStr<'static>,
    ) -> impl Future<Output = Result<(), Report>> + Send;
    /// Delete documents, chats, and projects through their owning service.
    fn delete_items(
        &self,
        user: &RoxUserIdStr<'static>,
    ) -> impl Future<Output = Result<(), Report>> + Send;
    /// Delete the profile's onboarding-flow row. It is keyed by the profile id
    /// with no foreign key to the profile, so it would otherwise outlive it.
    fn delete_onboarding(
        &self,
        user: &RoxUserIdStr<'static>,
    ) -> impl Future<Output = Result<(), Report>> + Send;
    /// Drop the user's contact lists and remove them from everyone else's.
    /// Queued before the profile is deleted, because a retry after that no
    /// longer lists the profile.
    fn delete_contacts(
        &self,
        user: &RoxUserIdStr<'static>,
    ) -> impl Future<Output = Result<(), Report>> + Send;
    /// Delete the profile only after all owning services have succeeded.
    fn delete_profile(
        &self,
        user: &RoxUserIdStr<'static>,
        account: &Uuid,
    ) -> impl Future<Output = Result<(), Report>> + Send;
    /// Delete the account's billing customer once every profile is gone and
    /// before the account row that remembers the customer, so a failure here
    /// is retried instead of orphaning the customer. Deleting the customer
    /// also cancels any subscription it still has, so this must run after the
    /// team subscription has been handled through `leave_teams`.
    fn delete_billing_customer(
        &self,
        account: &Uuid,
    ) -> impl Future<Output = Result<(), Report>> + Send;
    /// Delete the account only after all profiles have been cleaned up.
    fn delete_account(&self, account: &Uuid) -> impl Future<Output = Result<(), Report>> + Send;
}

/// Stops a closed account's scheduled work and sessions.
///
/// Stopping deletes them for good, so it takes the recorded closure: it can't
/// run for an account that stayed open. A stop that fails is only logged, and
/// nothing repeats it before the account's data is erased.
#[tracing::instrument(skip_all, fields(profile_count = users.len(), generation = closed.access_generation))]
pub async fn stop_closed_account_work(
    gateway: &impl UserDeletionGateway,
    closed: &ClosedAccount,
    users: &[RoxUserIdStr<'static>],
) {
    for user in users {
        if let Err(error) = gateway.delete_scheduled_actions(user).await {
            tracing::error!(error=?error, "unable to stop scheduled actions at closure");
        }
        if let Err(error) = gateway.delete_agent_sessions(user).await {
            tracing::error!(error=?error, "unable to stop agent sessions at closure");
        }
    }
}

/// Runs the gateway steps in fail-closed order and returns per-service outcomes
/// without touching the database, so the run is unit-testable.
///
/// `leave_teams` failing means shared resources refuse to untie, which is a
/// blocker for owner review rather than a plain failure. Any other first error
/// halts the run with [`ErasureRunOutcome::Failed`]; state stays closed so a
/// retry continues.
#[tracing::instrument(skip(gateway, users), fields(profile_count = users.len()))]
pub async fn run_erasure_steps(
    gateway: &impl UserDeletionGateway,
    account: &Uuid,
    users: &[RoxUserIdStr<'static>],
) -> (Vec<ErasureStepOutcome>, ErasureRunOutcome) {
    let mut outcomes = Vec::new();

    // Two stored profiles whose ids differ only in case share one canonical
    // id, and deleting it removes both rows, so each canonical id runs once.
    let mut deleted = HashSet::new();
    for user in users {
        if !deleted.insert(user.as_ref()) {
            continue;
        }
        // Each step runs strictly after the previous one succeeded: a blocker
        // halts with `Blocked`, any other error with `Failed`.
        let user_steps: [(&'static str, bool); 8] = [
            (ERASURE_SERVICE_SCHEDULED_ACTIONS, false),
            (ERASURE_SERVICE_AGENT_SESSIONS, false),
            (ERASURE_SERVICE_AGENT_MAILBOX, false),
            (ERASURE_SERVICE_TEAMS, true),
            (ERASURE_SERVICE_ITEMS, false),
            (ERASURE_SERVICE_ONBOARDING, false),
            (ERASURE_SERVICE_CONTACTS, false),
            (ERASURE_SERVICE_PROFILE, false),
        ];
        for (service, is_blocker) in user_steps {
            let result = match service {
                ERASURE_SERVICE_SCHEDULED_ACTIONS => gateway.delete_scheduled_actions(user).await,
                ERASURE_SERVICE_AGENT_SESSIONS => gateway.delete_agent_sessions(user).await,
                ERASURE_SERVICE_AGENT_MAILBOX => gateway.delete_agent_mailbox(user).await,
                ERASURE_SERVICE_TEAMS => gateway.leave_teams(user).await,
                ERASURE_SERVICE_ITEMS => gateway.delete_items(user).await,
                ERASURE_SERVICE_ONBOARDING => gateway.delete_onboarding(user).await,
                ERASURE_SERVICE_CONTACTS => gateway.delete_contacts(user).await,
                _ => gateway.delete_profile(user, account).await,
            };
            match result {
                Ok(()) => {
                    tracing::info!(%user, service, "erased service data");
                    outcomes.push(ErasureStepOutcome {
                        service,
                        outcome: ERASURE_OUTCOME_ERASED,
                        detail: None,
                    });
                }
                Err(error) => {
                    let reason = format!("{error:?}");
                    if is_blocker {
                        tracing::warn!(%user, service, reason = %reason, "erasure blocked: shared resources refuse to untie");
                        outcomes.push(ErasureStepOutcome {
                            service,
                            outcome: ERASURE_OUTCOME_BLOCKED,
                            detail: Some(reason.clone()),
                        });
                        return (outcomes, ErasureRunOutcome::Blocked { service, reason });
                    }
                    tracing::error!(%user, service, reason = %reason, "erasure step failed");
                    outcomes.push(ErasureStepOutcome {
                        service,
                        outcome: ERASURE_OUTCOME_FAILED,
                        detail: Some(reason),
                    });
                    return (outcomes, ErasureRunOutcome::Failed { service });
                }
            }
        }
    }
    for service in [ERASURE_SERVICE_BILLING_CUSTOMER, ERASURE_SERVICE_ACCOUNT] {
        let result = if service == ERASURE_SERVICE_BILLING_CUSTOMER {
            gateway.delete_billing_customer(account).await
        } else {
            gateway.delete_account(account).await
        };
        match result {
            Ok(()) => {
                tracing::info!(service, "erased service data");
                outcomes.push(ErasureStepOutcome {
                    service,
                    outcome: ERASURE_OUTCOME_ERASED,
                    detail: None,
                });
            }
            Err(error) => {
                let reason = format!("{error:?}");
                tracing::error!(service, reason = %reason, "erasure step failed");
                outcomes.push(ErasureStepOutcome {
                    service,
                    outcome: ERASURE_OUTCOME_FAILED,
                    detail: Some(reason),
                });
                return (outcomes, ErasureRunOutcome::Failed { service });
            }
        }
    }
    (outcomes, ErasureRunOutcome::Complete)
}

/// Runs the gateway steps and persists one receipt per service for `generation`.
///
/// A `closure_audit` receipt with outcome `retained` documents that closure and
/// audit rows are kept by design. The caller must still verify
/// [`receipts_cover_required`] and only then mark the closure erased.
pub async fn erase_user_data_with_receipts(
    gateway: &impl UserDeletionGateway,
    conn: &mut PgConnection,
    account: &Uuid,
    users: &[RoxUserIdStr<'static>],
    generation: i64,
) -> Result<ErasureRunOutcome, Report> {
    let (outcomes, outcome) = run_erasure_steps(gateway, account, users).await;
    for step in &outcomes {
        record_erasure_receipt(
            conn,
            *account,
            generation,
            step.service,
            step.outcome,
            step.detail.as_deref(),
        )
        .await
        .map_err(|error| Report::new(error).into_dynamic())?;
    }
    if matches!(outcome, ErasureRunOutcome::Complete) {
        record_erasure_receipt(
            conn,
            *account,
            generation,
            ERASURE_SERVICE_CLOSURE_AUDIT,
            ERASURE_OUTCOME_RETAINED,
            Some("closure and lifecycle audit rows are kept for accountability"),
        )
        .await
        .map_err(|error| Report::new(error).into_dynamic())?;
    }
    Ok(outcome)
}

/// Cleanup is retryable: failures preserve the profile/account and never fall
/// through to a cascading delete. Callers must await this and report failure.
///
/// Each completed step is logged so a failed or retried deletion can be traced
/// to the exact step it reached.
#[tracing::instrument(skip(gateway, users), fields(profile_count = users.len()), err)]
pub async fn delete_user_data(
    gateway: &impl UserDeletionGateway,
    account: &Uuid,
    users: &[RoxUserIdStr<'static>],
) -> Result<(), Report> {
    // Two stored profiles whose ids differ only in case share one canonical
    // id, and deleting it removes both rows, so each canonical id runs once.
    let mut deleted = HashSet::new();
    for (profile, user) in users.iter().enumerate() {
        if !deleted.insert(user.as_ref()) {
            continue;
        }
        gateway.delete_scheduled_actions(user).await?;
        tracing::info!(profile, "deleted scheduled actions");
        gateway.delete_agent_sessions(user).await?;
        tracing::info!(profile, "deleted agent sessions");
        gateway.delete_agent_mailbox(user).await?;
        tracing::info!("deleted agent mailbox");
        gateway.leave_teams(user).await?;
        tracing::info!(profile, "left and cleaned up teams");
        gateway.delete_items(user).await?;
        tracing::info!(profile, "deleted documents, chats, and projects");
        gateway.delete_onboarding(user).await?;
        tracing::info!(profile, "deleted onboarding state");
        gateway.delete_contacts(user).await?;
        tracing::info!(profile, "queued contacts deletion");
        gateway.delete_profile(user, account).await?;
        tracing::info!(profile, "deleted user profile");
    }
    gateway.delete_billing_customer(account).await?;
    tracing::info!("deleted billing customer");
    gateway.delete_account(account).await?;
    tracing::info!("deleted account");
    Ok(())
}
