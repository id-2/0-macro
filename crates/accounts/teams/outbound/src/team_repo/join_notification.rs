//! RoxDB admission outbox. Network delivery holds a lease, not a transaction.

use std::collections::HashSet;

use rox_user_id::{cowlike::CowLike, user_id::RoxUserIdStr};
use teams_core::join_notification::{
    AdmissionRecovery, LeasedTeamJoinNotification, TeamJoinAudience, TeamJoinNotification,
    TeamJoinOutbox, TeamMemberJoinMethod,
};
use teams_core::model::TeamError;
use uuid::Uuid;

use super::{TeamRepositoryImpl, team_error, type_err};

impl TeamRepositoryImpl {
    #[tracing::instrument(name = "team.join_notification.record", skip_all, fields(team_id = %join.team_id, notification_id = %join.id), err)]
    pub(super) async fn insert_join_notification(
        &self,
        join: &TeamJoinNotification,
    ) -> Result<(), TeamError> {
        let method = match join.method {
            TeamMemberJoinMethod::InviteAccepted => "invite_accepted",
            TeamMemberJoinMethod::DomainAutoJoin => "domain_auto_join",
            TeamMemberJoinMethod::InviteLink => "invite_link",
            TeamMemberJoinMethod::TeamAgent => "team_agent",
        };
        let customer = match &join.recovery {
            Some(AdmissionRecovery::EndPersonalPlan(customer)) => Some(customer.as_str()),
            _ => None,
        };
        sqlx::query!(
            r#"
            INSERT INTO team_join_notification_outbox
                (id, team_id, member_id, method, traceparent, recoverable, personal_plan_customer)
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            ON CONFLICT (id) DO NOTHING
            "#,
            join.id,
            join.team_id,
            join.member_id.as_ref(),
            method,
            join.traceparent,
            join.recovery.is_some(),
            customer,
        )
        .execute(&self.pool)
        .await
        .map_err(team_error)?;
        Ok(())
    }

    pub(super) async fn confirm_join_notification(&self, id: Uuid) -> Result<(), TeamError> {
        sqlx::query!(
            r#"
            WITH confirmed AS (
                UPDATE team_join_notification_outbox
                SET confirmed = true, available_at = now(), lease_id = NULL,
                    recoverable = false, personal_plan_customer = NULL
                WHERE id = $1 AND NOT confirmed
                RETURNING id, team_id, member_id
            )
            UPDATE team_user m SET admission_id = NULL
            FROM confirmed c
            WHERE m.team_id = c.team_id AND m.user_id = c.member_id AND m.admission_id = c.id
            "#,
            id,
        )
        .execute(&self.pool)
        .await
        .map_err(team_error)?;
        Ok(())
    }

    pub(super) async fn abandon_join_notification(&self, id: Uuid) -> Result<(), TeamError> {
        sqlx::query!(
            "DELETE FROM team_join_notification_outbox WHERE id = $1 AND NOT confirmed",
            id
        )
        .execute(&self.pool)
        .await
        .map_err(team_error)?;
        Ok(())
    }
}

impl TeamJoinOutbox for TeamRepositoryImpl {
    #[tracing::instrument(name = "team.join_notification.claim", skip_all, err)]
    async fn claim(
        &self,
        deliver_notifications: bool,
    ) -> Result<Vec<LeasedTeamJoinNotification>, TeamError> {
        let lease_id = Uuid::now_v7();
        let rows = sqlx::query!(
            r#"
            WITH due AS (
                SELECT id
                FROM team_join_notification_outbox
                WHERE available_at <= now()
                  AND ($2 OR (NOT confirmed AND recoverable))
                ORDER BY available_at, id
                LIMIT 16
                FOR UPDATE SKIP LOCKED
            )
            UPDATE team_join_notification_outbox AS job
            SET available_at = now() + interval '2 minutes', lease_id = $1
            FROM due
            WHERE job.id = due.id
            RETURNING job.id, job.team_id, job.member_id, job.method, job.traceparent,
                      job.confirmed, job.created_at, job.recoverable, job.personal_plan_customer
            "#,
            lease_id,
            deliver_notifications,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(team_error)?;
        let mut malformed = Vec::new();
        let jobs = rows.into_iter()
            .filter_map(|row| {
                let Ok(member_id) = RoxUserIdStr::parse_from_str(&row.member_id) else {
                    tracing::error!(notification_id = %row.id, "quarantining team join notification with an invalid member id");
                    malformed.push(row.id);
                    return None;
                };
                let method = match row.method.as_str() {
                    "invite_accepted" => TeamMemberJoinMethod::InviteAccepted,
                    "domain_auto_join" => TeamMemberJoinMethod::DomainAutoJoin,
                    "invite_link" => TeamMemberJoinMethod::InviteLink,
                    "team_agent" => TeamMemberJoinMethod::TeamAgent,
                    _ => {
                        tracing::error!(notification_id = %row.id, "quarantining team join notification with an invalid method");
                        malformed.push(row.id);
                        return None;
                    }
                };
                Some(LeasedTeamJoinNotification {
                    join: TeamJoinNotification {
                        id: row.id,
                        team_id: row.team_id,
                        member_id: member_id.into_owned(),
                        method,
                        traceparent: row.traceparent,
                        confirmed: row.confirmed,
                        recovery: row.recoverable.then(|| match row.personal_plan_customer {
                            Some(customer) => AdmissionRecovery::EndPersonalPlan(customer),
                            None => AdmissionRecovery::Confirm,
                        }),
                    },
                    lease_id,
                    created_at: row.created_at,
                })
            })
            .collect();

        if !malformed.is_empty()
            && let Err(error) = sqlx::query!(
                r#"
                UPDATE team_join_notification_outbox
                SET available_at = 'infinity', lease_id = NULL
                WHERE id = ANY($1) AND lease_id = $2
                "#,
                &malformed,
                lease_id,
            )
            .execute(&self.pool)
            .await
        {
            tracing::error!(
                ?error,
                "could not quarantine invalid team join notifications"
            );
        }
        Ok(jobs)
    }

    async fn can_resume(&self, claimed: &LeasedTeamJoinNotification) -> Result<bool, TeamError> {
        sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS (
                SELECT FROM team_join_notification_outbox j
                JOIN team_user m ON (m.team_id,m.user_id,m.admission_id)=(j.team_id,j.member_id,j.id)
                WHERE j.id=$1 AND j.lease_id=$2 AND j.available_at>now()
                  AND NOT j.confirmed AND j.recoverable
            )",
        )
        .bind(claimed.join.id)
        .bind(claimed.lease_id)
        .fetch_one(&self.pool)
        .await
        .map_err(team_error)
    }

    async fn park_unconfirmed(
        &self,
        claimed: &LeasedTeamJoinNotification,
    ) -> Result<(), TeamError> {
        sqlx::query!(
            r#"
            UPDATE team_join_notification_outbox
            SET available_at = 'infinity', lease_id = NULL
            WHERE id = $1 AND lease_id = $2 AND available_at > now()
                AND NOT confirmed AND NOT recoverable
            "#,
            claimed.join.id,
            claimed.lease_id,
        )
        .execute(&self.pool)
        .await
        .map_err(team_error)?;
        Ok(())
    }

    async fn audience(
        &self,
        join: &TeamJoinNotification,
    ) -> Result<Option<TeamJoinAudience>, TeamError> {
        let mut tx = self.pool.begin().await.map_err(team_error)?;
        sqlx::query!("SET LOCAL statement_timeout = '5s'")
            .execute(&mut *tx)
            .await
            .map_err(team_error)?;
        let rows = sqlx::query!(
            r#"
            SELECT team.name AS team_name, member.user_id
            FROM team
            JOIN team_user AS member ON member.team_id = team.id
            WHERE team.id = $1 AND member.user_id != $2 AND member.team_role IN ('owner', 'admin')
            "#,
            join.team_id,
            join.member_id.as_ref(),
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(team_error)?;
        tx.commit().await.map_err(team_error)?;

        let Some(team_name) = rows.first().map(|row| row.team_name.clone()) else {
            return Ok(None);
        };
        let recipient_ids = rows
            .into_iter()
            .map(|row| {
                RoxUserIdStr::parse_from_str(&row.user_id)
                    .map(RoxUserIdStr::into_owned)
                    .map_err(type_err)
                    .map_err(team_error)
            })
            .collect::<Result<HashSet<_>, _>>()?;
        Ok(Some(TeamJoinAudience {
            team_name,
            recipient_ids,
        }))
    }

    async fn can_dispatch(&self, claimed: &LeasedTeamJoinNotification) -> Result<bool, TeamError> {
        sqlx::query_scalar!(
            r#"
            SELECT EXISTS (
                SELECT 1 FROM team_join_notification_outbox
                WHERE id = $1 AND lease_id = $2 AND available_at > now()
                    AND confirmed
            ) AS "can_dispatch!"
            "#,
            claimed.join.id,
            claimed.lease_id,
        )
        .fetch_one(&self.pool)
        .await
        .map_err(team_error)
    }

    async fn acknowledge(&self, claimed: &LeasedTeamJoinNotification) -> Result<(), TeamError> {
        sqlx::query!(
            "DELETE FROM team_join_notification_outbox WHERE id = $1 AND lease_id = $2 AND available_at>now()",
            claimed.join.id,
            claimed.lease_id,
        )
        .execute(&self.pool)
        .await
        .map_err(team_error)?;
        Ok(())
    }
}
