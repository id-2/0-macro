use std::collections::HashMap;

use entity_kind::EntityType;
use model_notifications::TeamMemberJoinedMetadata;
use notification_core::{
    models::SendNotificationRequestBuilder, service::NotificationIngress, trace_context,
};
use roles_and_permissions_core::port::UserRolesAndPermissionsService;
use rootcause::{Report, prelude::ResultExt as _};
use rox_event_broker_core::RoxEventBroker;
use tracing::Instrument as _;

use crate::{
    contacts_enqueuer::ContactsEnqueuer,
    crm_enqueuer::CrmEnqueuer,
    customer_repo::CustomerRepository,
    join_notification::{AdmissionRecovery, LeasedTeamJoinNotification, TeamJoinOutbox},
    open_seat_release::OpenSeatRelease,
    owned_entity_cleanup::OwnedEntityCleanup,
    team_analytics::TeamAnalytics,
    team_channels::TeamChannels,
    team_crm_settings_repo::TeamCrmSettingsRepository,
    team_repo::TeamRepository,
};

use super::TeamServiceImpl;

impl<Provider, TR, CR, CS, RPS, NS, CE, TCSR, TA, CNE, EB, OSR, OEC>
    TeamServiceImpl<Provider, TR, CR, CS, RPS, NS, CE, TCSR, TA, CNE, EB, OSR, OEC>
where
    Provider: stripe_provider::StripeTypes,
    TR: TeamRepository<Provider> + TeamJoinOutbox,
    CR: CustomerRepository<Provider>,
    CS: TeamChannels,
    RPS: UserRolesAndPermissionsService,
    NS: NotificationIngress,
    CE: CrmEnqueuer,
    TCSR: TeamCrmSettingsRepository,
    TA: TeamAnalytics,
    CNE: ContactsEnqueuer,
    EB: RoxEventBroker,
    OSR: OpenSeatRelease,
    OEC: OwnedEntityCleanup,
{
    /// Lease a bounded batch for the relay.
    pub fn claim_join_notifications(
        &self,
        deliver_notifications: bool,
    ) -> impl Future<Output = Result<Vec<LeasedTeamJoinNotification>, crate::model::TeamError>> + Send
    {
        self.team_repository.claim(deliver_notifications)
    }

    /// Recover a held admission and deliver one claimed notification. An error
    /// leaves the job in the outbox for a later attempt.
    pub fn deliver_join_notification(
        &self,
        claimed: LeasedTeamJoinNotification,
    ) -> impl Future<Output = Result<(), Report>> + Send {
        let span = tracing::info_span!(
            "team.join_notification.deliver",
            team_id = %claimed.join.team_id,
            notification_id = %claimed.join.id,
        );
        if let Some(traceparent) = &claimed.join.traceparent {
            trace_context::link(
                &span,
                &HashMap::from([("traceparent".to_owned(), traceparent.clone())]),
            );
        }
        self.deliver_claimed_join_notification(claimed)
            .instrument(span)
    }

    async fn deliver_claimed_join_notification(
        &self,
        claimed: LeasedTeamJoinNotification,
    ) -> Result<(), Report> {
        let join = &claimed.join;
        if !join.confirmed {
            if let Some(recovery) = &join.recovery {
                let _admission = self
                    .customer_repository
                    .lock_member_admission(&join.member_id)
                    .await?;
                if self.team_repository.can_resume(&claimed).await? {
                    if let AdmissionRecovery::EndPersonalPlan(expected) = recovery {
                        let customer = self
                            .team_repository
                            .get_stripe_customer_id(&join.member_id)
                            .await?
                            .filter(|customer| customer.as_ref() == expected.as_str())
                            .ok_or_else(|| Report::new(std::io::Error::other(
                                "the admission's original billing customer no longer matches the member",
                            )))?;
                        self.end_personal_plan(&customer).await?;
                    }
                    // This clears the exact fence and releases the notification
                    // to a fresh lease; it never dispatches from a held claim.
                    self.team_repository.confirm_member_join(join.id).await?;
                } else {
                    // A removed/replaced membership or a stale lease is not
                    // permission to change billing or confirm another join.
                    self.team_repository.acknowledge(&claimed).await?;
                }
            } else if chrono::Utc::now() - claimed.created_at > chrono::Duration::days(1) {
                self.team_repository.park_unconfirmed(&claimed).await?;
                tracing::warn!(
                    "parked an unconfirmed team join notification without a recovery handoff"
                );
            }
            return Ok(());
        }
        let member_name = self
            .team_repository
            .get_user_display_name(&join.member_id)
            .await?;
        if let Some(audience) = self.team_repository.audience(join).await? {
            let request = SendNotificationRequestBuilder {
                notification_entity: EntityType::Team.with_entity_string(join.team_id.to_string()),
                secondary_notification_entity: None,
                notification: TeamMemberJoinedMetadata {
                    team_id: join.team_id,
                    team_name: audience.team_name,
                    member_id: join.member_id.clone(),
                    member_name,
                    join_method: join.method,
                },
                sender_id: Some(join.member_id.clone()),
                recipient_ids: audience.recipient_ids,
            }
            .into_request_with_id(join.id)
            .with_apns()
            .with_conn_gateway();

            if !self.team_repository.can_dispatch(&claimed).await? {
                return Ok(());
            }
            self.notification_ingress
                .send_notification(request)
                .await
                .context("enqueue team join notification")?;
        }

        self.team_repository.acknowledge(&claimed).await?;
        Ok(())
    }
}
