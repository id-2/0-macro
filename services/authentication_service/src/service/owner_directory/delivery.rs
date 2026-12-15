use super::invitations;
use crate::service::{provisioning::load_provisioning_flags, signup_policy::SignupPolicy};
use chrono::{DateTime, Utc};
use feature_flags_core::rox_account::SideEffectOperation;
use sqlx::{PgConnection, PgPool};
use std::{sync::Arc, time::Duration};
use tracing::instrument::WithSubscriber;
use uuid::Uuid;

pub(super) struct Mail {
    delivery_id: Uuid,
    pub(super) email: String,
    display_name: String,
    team_name: Option<String>,
    plan_tier: String,
    ends_at: DateTime<Utc>,
}

impl Mail {
    pub(super) fn html(&self) -> String {
        // Email is informational, never an authentication or admission token.
        maud::html! {
            p { "Здравствуйте, " (self.display_name) "! Вас пригласили в Rox." }
            p { "Тариф: " (self.plan_tier) ". Срок действия до " (self.ends_at.format("%d.%m.%Y %H:%M UTC")) "." }
            @if let Some(team) = &self.team_name {
                p { "После регистрации вы войдёте в команду «" (team) "» как участник." }
            }
            p { "Подтвердите адрес, на который пришло это письмо, и создайте ключ входа Passkey." }
            p { a href="https://app.rox.one/app/welcome" { "Зарегистрироваться в Rox" } }
        }.into_string()
    }
}

// Commit before dispatch and release the pool connection during IO. If a
// replica dies after dispatch, only an explicit resend may send again.
pub(super) async fn claim(conn: &mut PgConnection) -> Result<Option<Mail>, sqlx::Error> {
    sqlx::query_as!(
        Mail,
        r#"WITH stale AS (
              UPDATE owner_invitations SET delivery_state='unknown'
              WHERE state='pending' AND delivery_state='sending' AND claimed_at < now()-interval '1 minute'
           ), next_mail AS (
              SELECT invitation_id FROM owner_invitations
              WHERE state='pending' AND delivery_state='queued' AND ends_at>clock_timestamp()
                AND (signup_account_id IS NULL OR sent_at IS NULL)
              ORDER BY queued_at, invitation_id LIMIT 1 FOR UPDATE SKIP LOCKED
           )
           UPDATE owner_invitations i SET delivery_state='sending', claimed_at=now()
           FROM next_mail m WHERE m.invitation_id=i.invitation_id
           RETURNING i.delivery_id,i.email,i.display_name,i.plan_tier,i.ends_at,
                     (SELECT t.name FROM team t WHERE t.id=i.team_id) AS "team_name?""#,
    ).fetch_optional(conn).await
}

pub(super) async fn finish(
    conn: &mut PgConnection,
    mail: &Mail,
    sent: bool,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE owner_invitations SET delivery_state=CASE WHEN $2 THEN 'sent' ELSE 'failed' END,
           sent_at=CASE WHEN $2 THEN now() ELSE sent_at END
         WHERE delivery_id=$1 AND state='pending' AND delivery_state IN ('sending','unknown')
           AND ends_at>clock_timestamp()",
        mail.delivery_id,
        sent,
    )
    .execute(conn)
    .await?;
    Ok(())
}

async fn deliver_one(
    db: &PgPool,
    ses: &ses_client::Ses,
    policy: &SignupPolicy,
) -> Result<bool, sqlx::Error> {
    if !load_provisioning_flags()
        .evaluate_side_effect(SideEffectOperation::NewAccountSignup, true)
        .execute_allowed
    {
        return Ok(false);
    }
    let mut claim_tx = db.begin().await?;
    if invitations::recover(&mut claim_tx, policy).await? {
        claim_tx.commit().await?;
        return Ok(true);
    }
    let mail = claim(&mut claim_tx).await?;
    claim_tx.commit().await?;
    let Some(mail) = mail else { return Ok(false) };
    let sent = if policy.authorize_public_email(&mail.email).is_ok() {
        let html = mail.html();
        // The shared SES adapter traces recipient fields. Keep PII out of
        // application spans, including during the provider's error path.
        let send = ses
            .send_email("auth@rox.one", &mail.email, "Приглашение в Rox", &html)
            .with_subscriber(tracing::Dispatch::none());
        // Neither a timeout nor a transport error proves non-delivery.
        // Leave the dispatch recoverable as unknown; do not retry it here.
        match tokio::time::timeout(Duration::from_secs(20), send).await {
            Ok(Ok(())) => true,
            _ => return Ok(true),
        }
    } else {
        false
    };
    finish(&mut *db.acquire().await?, &mail, sent).await?;
    Ok(true)
}

pub(crate) async fn deliver_invitations(
    db: PgPool,
    ses: Arc<ses_client::Ses>,
    policy: Arc<SignupPolicy>,
) {
    loop {
        match deliver_one(&db, &ses, &policy).await {
            Ok(true) => continue,
            Ok(false) => {}
            Err(_) => tracing::warn!("could not process owner invitation mail queue"),
        }
        tokio::time::sleep(Duration::from_secs(5)).await;
    }
}
