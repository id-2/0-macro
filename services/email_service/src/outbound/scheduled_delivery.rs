//! PostgreSQL and provider adapters for scheduled email delivery.
use crate::inbound_mail::{
    InboundEmailError, InboundMailboxLookup as _, InboundMessageDraft, InboundMessageStore as _,
    parse_rox_recipient_handle,
};
use crate::outbound::email_api::GmailApi;
use crate::outbound::resend_transport::{
    ResendAttachment, ResendEmailPayload, ResendMailTransport,
};
use crate::outbound::inbox_source::inbox_source;
use crate::util::gmail::send::{
    attachment_snapshot::prepare_delivery_attachments, cleanup_draft_attachments,
    generate_email_threading_headers, threading_headers,
};
use anyhow::Context;
use chrono::{DateTime, Utc};
use email_api_client_core::models::{EmailApiError, PreparedSendMessage, SendRequest, SentIds};
use email_core::ports::EmailMessageEnqueuer as _;
use email_links_core::ports::LinkReads;
use email_types::service::{
    address::ContactInfo,
    attachment::{AttachmentDraft, AttachmentToSend},
    label::system_labels,
    link::{Link, UserProvider},
    message::MessageToSend,
};
use rox_user_id::cowlike::CowLike as _;
use rox_user_id::user_id::RoxUserIdStr;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashSet};
use std::time::Instant;
use uuid::Uuid;
use {
    contacts_core::models::messages::ContactConnection, contacts_core::ports::ContactListIngress,
    contacts_core::ports::ContactsIngress,
};
use {
    email_core::events::EmailEventOrigin, email_core::events::EmailMacroEvent,
    email_core::events::MessageDeletedMetadata, email_core::events::MessageSentMetadata,
};
use {
    email_core::scheduled_delivery::ClaimedDelivery,
    email_core::scheduled_delivery::DELIVERY_LEASE_SECONDS,
    email_core::scheduled_delivery::DeliveryPause,
    email_core::scheduled_delivery::PREPARATION_RETRY_SECONDS,
    email_core::scheduled_delivery::PreparationError,
    email_core::scheduled_delivery::RECONCILIATION_DELAY_SECONDS,
    email_core::scheduled_delivery::ScheduledDeliveryRepo,
    email_core::scheduled_delivery::ScheduledMessageSender,
    email_core::scheduled_delivery::SubmissionError,
    email_core::scheduled_delivery::attachments::ApprovedAttachments,
    email_core::scheduled_delivery::attachments::AttachmentSnapshotMismatch,
};
use {
    email_core::scheduled_delivery::parent::PARENT_RETRY_SECONDS,
    email_core::scheduled_delivery::parent::ParentSchedule,
    email_core::scheduled_delivery::parent::waits_for_parent,
};
use {
    email_core::scheduled_delivery::state as delivery,
    email_core::scheduled_delivery::state::DeliveryClaim,
    email_core::scheduled_delivery::state::ProviderAcceptance,
};
use {
    email_core::send_attempt::PreparedSendContentUnavailable,
    email_core::send_attempt::SendSnapshot,
};
use {
    rox_event_broker_core::RoxEventBroker, rox_event_broker_core::RoxEventBrokerService,
    rox_event_broker_outbound::kafka_event_publisher::KafkaEventPublisher,
};

use email_core::scheduled_delivery::identity::process_sent_message;

mod content;

/// Concrete worker adapters, wired by the scheduled worker's composition root.
pub struct ScheduledDeliveryAdapter<C = crate::composition::ContactsProducer> {
    pub db: sqlx::PgPool,
    pub forwarded_attachments: email_core::forwarded_attachments::ForwardedAttachmentService<
        crate::outbound::forwarded_attachments::PgForwardedAttachmentRepo,
    >,
    pub email_api: GmailApi,
    pub attachment_bytes:
        std::sync::Arc<dyn email_core::attachment_access::AuthorizedAttachmentBytes>,
    pub s3_client: s3_client::S3,
    pub attachment_bucket: String,
    pub rox_event_broker: RoxEventBrokerService<
        KafkaEventPublisher,
        rox_event_broker_outbound::spawner::TrackedSpawner,
    >,
    pub read_receipts: email_core::read_receipts::ReadReceiptService<
        email_outbound::read_receipts_pg::ReadReceiptPgRepository,
    >,
    /// Wakes a reply again once it has waited for the message it answers.
    pub scheduled_queue: sqs_client::SQS,
    /// Outbound HTTP transport for Resend (`@rox.one` external delivery).
    pub resend_transport: ResendMailTransport,
    /// Local `@rox.one` directory and inbound projection store.
    pub rox_inbound_store: crate::composition::api::PgInboundStore,
    pub contacts_ingress: std::sync::Arc<C>,
}

/// How long a repeat of a Resend request is safe. Resend keeps an idempotency
/// key for 24 hours; the hour less covers the time one delivery takes.
const RESEND_KEY_LIFETIME: chrono::Duration = chrono::Duration::hours(23);

/// Context obtained only by winning an atomic database claim.
pub struct ScheduledClaim {
    link: Link,
    delivery: DeliveryClaim,
}

struct RoxSentAttachment {
    id: Uuid,
    filename: String,
    content_type: String,
    size_bytes: i64,
    content_id: Option<String>,
    object_key: String,
    sha256: String,
}

struct RoxSentMetadata {
    global_id: String,
    headers_jsonb: serde_json::Value,
    attachments: Vec<RoxSentAttachment>,
}

/// Provider result and attachment cleanup data retained until DB completion.
pub struct SentDelivery {
    message: MessageToSend,
    attachments: Option<Vec<AttachmentDraft>>,
    rox_sent: Option<RoxSentMetadata>,
}

impl<C> ScheduledDeliveryRepo for ScheduledDeliveryAdapter<C>
where
    C: ContactsIngress + ContactListIngress + 'static,
{
    type Claim = ScheduledClaim;
    type Sent = SentDelivery;

    #[tracing::instrument(skip(self), err)]
    async fn reconcile_deletion(&self, link_id: Uuid, message_id: Uuid) -> anyhow::Result<()> {
        let Some(link) = email_links_outbound::PgEmailLinks::new(self.db.clone())
            .link_by_id(link_id)
            .await?
        else {
            return Ok(());
        };
        if let Some(deleted) =
            email_core::scheduled_delivery::deletion::reconcile_deferred_deletion(
                &email_outbound::scheduled_delivery_pg::PgDeliveryStore(&self.db),
                link_id,
                message_id,
            )
            .await?
        {
            let _ = self.rox_event_broker.send_event(&EmailMacroEvent::message_deleted(MessageDeletedMetadata {
                link_id,
                owner: link.rox_id,
                message_id,
                provider_message_id: deleted.provider_id,
                thread_id: deleted.thread_id,
            })).inspect_err(|error| tracing::error!(error=?error, "failed to publish deferred email deletion"));
        }
        Ok(())
    }

    async fn try_claim(
        &self,
        link_id: Uuid,
        message_id: Uuid,
    ) -> anyhow::Result<Option<ClaimedDelivery<ScheduledClaim>>> {
        let Some(link) = email_links_outbound::PgEmailLinks::new(self.db.clone())
            .link_by_id(link_id)
            .await?
        else {
            return Ok(None);
        };
        if link.provider.uses_mailbox_framework() {
            // An unchanged schedule can come due during rollout without a
            // draft write. Route that one legacy row ahead of quiet drafts.
            // The mailbox coordinator still owns the lease and submission.
            sqlx::query!(
                r#"
                UPDATE email_mailbox_drafts d
                SET provider=l.provider
                FROM email_links l
                WHERE d.message_id=$1 AND d.link_id=$2 AND d.provider IS NULL
                    AND l.id=d.link_id AND l.provider IN ('IMAP','OUTLOOK')
                    AND d.state IN ('pending', 'running', 'synced')
                    AND EXISTS (
                        SELECT 1 FROM email_scheduled_messages s
                        WHERE s.message_id=d.message_id AND s.link_id=d.link_id
                            AND NOT s.sent AND s.send_time<=now()
                    )
                "#,
                message_id,
                link_id,
            )
            .execute(&self.db)
            .await?;
            return Ok(None);
        }
        Ok(
            delivery::claim_delivery(&email_outbound::scheduled_delivery_pg::PgDeliveryStore(&self.db), link_id, message_id, DELIVERY_LEASE_SECONDS)
                .await?
                .map(|delivery| {
                    let now = Utc::now();
                    let mode = delivery.mode(now);
                    tracing::info!(event = "email_send.claim_acquired", %link_id, %message_id,
                        claim_id = %delivery.token.0,
                        reconcile = delivery.requires_reconciliation,
                        answer_recorded = delivery.accepted.is_some(),
                        mode = ?mode,
                        send_lateness_ms = (now - delivery.schedule.send_time).num_milliseconds().max(0),
                        "email delivery claim acquired");
                    ClaimedDelivery {
                        mode,
                        claim: ScheduledClaim { link, delivery },
                    }
                }),
        )
    }

    async fn begin_send(&self, claim: &ScheduledClaim) -> anyhow::Result<bool> {
        delivery::begin_submission(
            &email_outbound::scheduled_delivery_pg::PgDeliveryStore(&self.db),
            &claim.delivery,
            DELIVERY_LEASE_SECONDS,
        )
        .await
    }

    async fn record_acceptance(
        &self,
        claim: &ScheduledClaim,
        sent: &SentDelivery,
    ) -> anyhow::Result<bool> {
        let Some(provider_id) = sent.message.provider_id.clone() else {
            return Ok(false);
        };
        let acceptance = ProviderAcceptance {
            provider_id,
            provider_thread_id: sent.message.provider_thread_id.clone(),
        };
        delivery::record_acceptance(
            &email_outbound::scheduled_delivery_pg::PgDeliveryStore(&self.db),
            &claim.delivery,
            &acceptance,
        )
        .await
    }

    async fn release(&self, claim: &ScheduledClaim) -> anyhow::Result<()> {
        delivery::release_preparation(
            &email_outbound::scheduled_delivery_pg::PgDeliveryStore(&self.db),
            &claim.delivery,
            PREPARATION_RETRY_SECONDS,
        )
        .await
    }

    async fn await_parent(&self, claim: &ScheduledClaim) -> anyhow::Result<()> {
        delivery::release_preparation(
            &email_outbound::scheduled_delivery_pg::PgDeliveryStore(&self.db),
            &claim.delivery,
            PARENT_RETRY_SECONDS,
        )
        .await?;
        // If this is lost, the recovery scan queues the reply once its short lease ends.
        let _ = email_outbound::sqs_enqueuer::SqsEmailEnqueuer(self.scheduled_queue.clone())
            .enqueue_scheduled_message(
                claim.link.id,
                claim.delivery.schedule.message_id,
                Some(PARENT_RETRY_SECONDS),
            )
            .await
            .inspect_err(
                |error| tracing::warn!(error=?error, "failed to queue a waiting reply's next attempt"),
            );
        Ok(())
    }

    async fn pause(&self, claim: &ScheduledClaim, reason: DeliveryPause) -> anyhow::Result<()> {
        delivery::pause_delivery(
            &email_outbound::scheduled_delivery_pg::PgDeliveryStore(&self.db),
            &claim.delivery,
            reason == DeliveryPause::Unconfirmed,
            RECONCILIATION_DELAY_SECONDS,
        )
        .await
    }

    #[tracing::instrument(skip_all, fields(
        link_id = %claim.link.id,
        message_id = %claim.delivery.schedule.message_id,
        claim_id = %claim.delivery.token.0,
    ), err)]
    async fn complete(&self, claim: &ScheduledClaim, sent: SentDelivery) -> anyhow::Result<()> {
        let started = Instant::now();
        let ctx = self;
        let link = &claim.link;
        let data = &claim.delivery.schedule;
        let scheduled_message = &claim.delivery.schedule;
        let mut message_to_send = sent.message;
        let db_attachments = sent.attachments;
        let mut tx = ctx
            .db
            .begin()
            .await
            .context("Failed to begin transaction")?;

        email_threads_outbound::provider_identity::lock_provider_thread(
            tx.as_mut(),
            link.id,
            message_to_send
                .provider_thread_id
                .as_deref()
                .context("provider accepted send without a thread ID")?,
        )
        .await?;
        if !delivery::complete_delivery(
            &mut email_outbound::scheduled_delivery_pg::PgDeliveryTx(tx.as_mut()),
            &claim.delivery,
        )
        .await?
        {
            tracing::info!(
                event = "email_send.completion_fenced",
                "stale claim cannot persist email completion"
            );
            return Ok(());
        }
        let mut result = process_sent_message(
            &mut email_outbound::scheduled_delivery_pg::PgDeliveryTx(tx.as_mut()),
            &mut message_to_send,
        )
        .await;
        if result.is_ok()
            && link.provider == UserProvider::Rox
            && let (Some(message_db_id), Some(thread_db_id)) =
                (message_to_send.db_id, message_to_send.thread_db_id)
        {
            result = persist_rox_completion(
                &mut tx,
                link.id,
                message_db_id,
                thread_db_id,
                sent.rox_sent,
            )
            .await;
        }

        match result {
            Ok(_) => {
                tx.commit().await.context("Failed to commit transaction")?;
                tracing::info!(
                    event = "email_send.database_committed",
                    duration_ms = started.elapsed().as_millis() as u64,
                    delivery_lateness_ms = (Utc::now() - data.send_time).num_milliseconds().max(0),
                    "email delivery completion committed"
                );

                // Gmail accepted the send and the DB updates are committed:
                // publish the message_sent event resolving the earlier
                // message_send_queued. The actor was persisted on the scheduled
                // row at enqueue time; rows from before actor tracking decode to
                // `None` (no attribution).
                let actor = scheduled_message
                    .actor_id
                    .as_deref()
                    .and_then(|raw| RoxUserIdStr::parse_from_str(raw).ok())
                    .map(|actor| actor.into_owned());
                if let (Some(message_db_id), Some(thread_db_id)) =
                    (message_to_send.db_id, message_to_send.thread_db_id)
                {
                    agent_attribution::context::scope(
                        scheduled_message.agent_correlation_id,
                        async {
                            let _ = ctx
                        .rox_event_broker
                        .send_event(&EmailMacroEvent::message_sent(MessageSentMetadata {
                            link_id: link.id,
                            owner: link.rox_id.clone(),
                            actor,
                            message_id: message_db_id,
                            thread_id: thread_db_id,
                            provider_message_id: message_to_send
                                .provider_id
                                .clone()
                                .unwrap_or_default(),
                            provider_thread_id: message_to_send
                                .provider_thread_id
                                .clone()
                                .unwrap_or_default(),
                            subject: Some(message_to_send.subject.clone()),
                            to_emails: message_to_send
                                .to
                                .iter()
                                .flatten()
                                .map(|c| c.email.clone())
                                .collect(),
                            cc_emails: message_to_send
                                .cc
                                .iter()
                                .flatten()
                                .map(|c| c.email.clone())
                                .collect(),
                            origin: EmailEventOrigin::UserAction,
                            sent_at: Utc::now(),
                        }))
                        .inspect_err(
                            |error| tracing::error!(error=?error, "failed to publish email event"),
                        );
                        },
                    )
                    .await;
                }

                record_sent_contacts(ctx.contacts_ingress.as_ref(), link, &message_to_send).await;

                // Cleanup attachments in the background after successful send
                if let (Some(draft_id), Some(attachments)) = (message_to_send.db_id, db_attachments)
                {
                    let db = ctx.db.clone();
                    let link_id = link.id;
                    tokio::spawn(async move {
                        cleanup_draft_attachments(db, link_id, draft_id, attachments).await;
                    });
                }
            }
            Err(e) => {
                if let Err(rollback_err) = tx.rollback().await {
                    tracing::error!(
                        error = ?rollback_err,
                        link_id = ?data.link_id,
                        message_id = ?data.message_id,
                        "Failed to rollback transaction after marking messages as sent failure"
                    );
                }
                return Err(e);
            }
        }

        Ok(())
    }
}

struct PreparedRoxSend {
    link_id: Uuid,
    message_db_id: Uuid,
    thread_db_id: Uuid,
    existing_provider_thread_id: Option<String>,
    message_id_header: String,
    parent_message_id: Option<String>,
    references: Option<Vec<String>>,
    from: ContactInfo,
    to: Vec<ContactInfo>,
    cc: Vec<ContactInfo>,
    bcc: Vec<ContactInfo>,
    subject: String,
    body_text: Option<String>,
    body_html: Option<String>,
    reply_to: Option<String>,
    raw_eml: Vec<u8>,
    attachments: Vec<AttachmentToSend>,
}

enum PreparedProviderSend {
    Gmail(PreparedSendMessage),
    Rox(PreparedRoxSend),
}

/// Fully prepared MIME and persistence data; contains no provider side effects.
pub struct PreparedDelivery {
    provider: PreparedProviderSend,
    delivery: SentDelivery,
}

/// What preparation found: a message ready to send, or a reply that waits for
/// the message it answers.
enum Preparation {
    Ready(Box<PreparedDelivery>),
    AwaitingParent,
}

/// How a reply joins the conversation it answers.
struct ReplyThreading {
    parent_message_id: Option<String>,
    references: Option<Vec<String>>,
    provider_thread_id: Option<String>,
}

impl<C> ScheduledMessageSender<ScheduledClaim, SentDelivery> for ScheduledDeliveryAdapter<C>
where
    C: ContactsIngress + ContactListIngress + 'static,
{
    type Prepared = PreparedDelivery;

    async fn prepare(&self, claim: &ScheduledClaim) -> Result<PreparedDelivery, PreparationError> {
        match self
            .prepare_delivery(claim)
            .await
            .map_err(classify_preparation_error)?
        {
            Preparation::Ready(prepared) => Ok(*prepared),
            Preparation::AwaitingParent => Err(PreparationError::AwaitingParent),
        }
    }

    async fn send_prepared(
        &self,
        _: &ScheduledClaim,
        mut prepared: PreparedDelivery,
    ) -> Result<SentDelivery, SubmissionError> {
        match prepared.provider {
            PreparedProviderSend::Gmail(provider) => {
                let ids = self
                    .email_api
                    .send_prepared(provider)
                    .await
                    .map_err(classify_submission_error)?;
                apply_sent_ids(&mut prepared.delivery.message, ids);
                Ok(prepared.delivery)
            }
            PreparedProviderSend::Rox(rox) => {
                let (ids, rox_sent) = self.send_prepared_rox(rox).await?;
                apply_sent_ids(&mut prepared.delivery.message, ids);
                prepared.delivery.rox_sent = Some(rox_sent);
                Ok(prepared.delivery)
            }
        }
    }

    async fn reconcile(&self, claim: &ScheduledClaim) -> anyhow::Result<Option<SentDelivery>> {
        let recorded = claim.delivery.accepted.as_ref().and_then(|accepted| {
            Some(SentIds {
                provider_message_id: accepted.provider_id.clone(),
                provider_thread_id: accepted.provider_thread_id.clone()?,
            })
        });
        let ids = match recorded {
            Some(ids) => {
                tracing::info!(
                    event = "email_send.reconciliation_source",
                    source = "recorded",
                    "provider answer recorded at acceptance adopted without a lookup"
                );
                ids
            }
            None => {
                if claim.link.provider == UserProvider::Rox {
                    return self.resubmit_rox(claim).await;
                }
                let Some(header) = claim.delivery.message_id_header.as_deref() else {
                    return Ok(None);
                };
                let Some(ids) = self
                    .email_api
                    .find_sent_message(claim.link.id, header)
                    .await?
                else {
                    return Ok(None);
                };
                ids
            }
        };
        let (mut message, sender) = email_messages_outbound::get::get_message_to_send(
            &self.db,
            claim.delivery.schedule.message_id,
            claim.link.id,
        )
        .await?;
        let rox_sent = if claim.link.provider == UserProvider::Rox {
            let bare_id = claim.delivery.message_id_header.clone().unwrap_or_else(|| {
                format!(
                    "rox-{}@{}",
                    claim.delivery.schedule.message_id,
                    rox_user_id::handle::ROX_MAIL_DOMAIN
                )
            });
            let (parent_message_id, references) =
                generate_email_threading_headers(&self.db, message.replying_to_id).await;
            let global_id = bracket_message_id(&bare_id);
            let headers_jsonb = build_rox_headers_jsonb(
                &global_id,
                &sender,
                message.to.as_deref().unwrap_or(&[]),
                message.cc.as_deref().unwrap_or(&[]),
                &message.subject,
                parent_message_id.as_deref(),
                references.as_deref(),
            );
            Some(RoxSentMetadata {
                global_id,
                headers_jsonb,
                attachments: Vec::new(),
            })
        } else {
            None
        };
        apply_sent_ids(&mut message, ids);
        // Reconciliation loads cleanup metadata only, never attachment bytes.
<<<<<<< HEAD
        // For Rox, reconcile does not copy draft attachments into `email_attachments`,
        // so skip draft attachment cleanup to avoid orphaning/losing attachment records.
        let attachments = if claim.link.provider == UserProvider::Rox {
            None
        } else {
            Some(
                email_db_client::attachments::draft::fetch_draft_attachments_by_draft_id(
                    &self.db,
                    claim.link.id,
                    claim.delivery.schedule.message_id,
                )
                .await?,
            )
        };
||||||| 969dd62ca1
        let attachments = email_db_client::attachments::draft::fetch_draft_attachments_by_draft_id(
            &self.db,
            claim.link.id,
            claim.delivery.schedule.message_id,
        )
        .await?;
=======
        let attachments = email_attachments_outbound::draft::fetch_draft_attachments_by_draft_id(
            &self.db,
            claim.link.id,
            claim.delivery.schedule.message_id,
        )
        .await?;
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
        Ok(Some(SentDelivery {
            message,
            attachments,
            rox_sent,
        }))
    }
}

impl<C> ScheduledDeliveryAdapter<C> {
    #[tracing::instrument(skip_all, fields(
        link_id = %claim.link.id, message_id = %claim.delivery.schedule.message_id,
        claim_id = %claim.delivery.token.0, phase = "load_content",
    ), err)]
    async fn prepare_delivery(&self, claim: &ScheduledClaim) -> anyhow::Result<Preparation> {
        let data = &claim.delivery.schedule;
        let (mut message, sender_contact) =
            content::load_delivery_content(&self.db, &claim.delivery)
                .await
                .context("failed to load scheduled message")?;
        if crate::outbound::rox_provisioning::is_rox_email_address(&sender_contact.email) {
            let sender_profile = data
                .actor_id
                .as_deref()
                .unwrap_or_else(|| claim.link.rox_id.as_ref());
            let fusion_uuid = if sender_profile == claim.link.rox_id.as_ref() {
                Uuid::parse_str(&claim.link.fusionauth_user_id).ok()
            } else {
                None
            };
            crate::outbound::rox_provisioning::verify_pg_outbound_sender_if_rox(
                &self.db,
                sender_profile,
                fusion_uuid,
                &sender_contact.email,
            )
            .await
            .map_err(|error| {
                tracing::warn!(
                    link_id = %claim.link.id,
                    message_id = %data.message_id,
                    %error,
                    "blocked scheduled send from unauthorized or suspended @rox.one sender"
                );
                anyhow::Error::new(EmailApiError::Forbidden)
            })?;
        }
        tracing::Span::current().record("phase", "reply_threading");
        let Some(ReplyThreading {
            parent_message_id,
            references,
            provider_thread_id,
        }) = self.reply_threading(claim, &message).await?
        else {
            return Ok(Preparation::AwaitingParent);
        };
        let approved = claim
            .delivery
            .approved_snapshot
            .as_ref()
            .map(|snapshot| serde_json::from_value::<SendSnapshot>(snapshot.clone()))
            .transpose()?
            .as_ref()
            .map(ApprovedAttachments::from)
            .unwrap_or(serde_json::from_value(
                claim.delivery.approved_attachments.clone(),
            )?);
        tracing::Span::current().record("phase", "attachments");
        let started = Instant::now();
        let actor = data
            .actor_id
            .as_deref()
            .and_then(|actor| RoxUserIdStr::parse_from_str(actor).ok());
        self.forwarded_attachments
            .for_delivery(actor.as_ref(), claim.link.id, data.message_id)
            .await?;
        let attachments = prepare_delivery_attachments(
            &self.db,
            &self.s3_client,
            self.attachment_bytes.as_ref(),
            data.actor_id
                .as_deref()
                .unwrap_or_else(|| claim.link.rox_id.as_ref()),
            &self.attachment_bucket,
            &mut message,
            Some(&approved),
        )
        .await?;
        tracing::info!(
            event = "email_send.attachments_prepared",
            duration_ms = started.elapsed().as_millis() as u64,
            "approved email attachments prepared"
        );
        // Only the provider copy carries the pixel; sync brings it back later.
        let mut outgoing = message.clone();
        outgoing.body_html = self
            .read_receipts
            .tracked_html(
                claim.link.id,
                data.message_id,
                outgoing.body_html.as_deref(),
            )
            .await;
        tracing::Span::current().record("phase", "mime_and_credentials");
        let started = Instant::now();
        let message_id_header = claim.delivery.message_id_header.clone().unwrap_or_else(|| {
            format!(
                "rox-{}@{}",
                data.message_id,
                rox_user_id::handle::ROX_MAIL_DOMAIN
            )
        });
        let request = SendRequest {
            message: outgoing,
            from: sender_contact,
            parent_message_id: parent_message_id.clone(),
            references: references.clone(),
            message_id: Some(message_id_header.clone()),
        };
        let provider = if claim.link.provider == UserProvider::Rox {
            let raw_eml = request.build_mime()?;
            let outgoing_msg = request.message;
            PreparedProviderSend::Rox(PreparedRoxSend {
                link_id: claim.link.id,
                message_db_id: data.message_id,
                thread_db_id: outgoing_msg.thread_db_id.unwrap_or(data.message_id),
                existing_provider_thread_id: provider_thread_id,
                message_id_header,
                parent_message_id,
                references,
                from: request.from,
                to: outgoing_msg.to.unwrap_or_default(),
                cc: outgoing_msg.cc.unwrap_or_default(),
                bcc: outgoing_msg.bcc.unwrap_or_default(),
                subject: outgoing_msg.subject,
                body_text: outgoing_msg.body_text,
                body_html: outgoing_msg.body_html,
                reply_to: extract_reply_to_header(outgoing_msg.headers_json.as_ref()),
                raw_eml,
                attachments: outgoing_msg.attachments.unwrap_or_default(),
            })
        } else {
            PreparedProviderSend::Gmail(
                self.email_api
                    .prepare_send(claim.link.id, &request, provider_thread_id.as_deref())
                    .await?,
            )
        };
        tracing::info!(
            event = "email_send.mime_prepared",
            duration_ms = started.elapsed().as_millis() as u64,
            "email MIME and provider credentials prepared"
        );
        // The opaque provider request owns MIME, so raw attachment buffers need
        // not be retained while the provider call is in flight.
        message.attachments = None;
        Ok(Preparation::Ready(Box::new(PreparedDelivery {
            provider,
            delivery: SentDelivery {
                message,
                attachments,
                rox_sent: None,
            },
        })))
    }

    /// Submits an unconfirmed `@rox.one` message again. Resend answers a repeat
    /// of a request it accepted with the first answer and sends nothing, and
    /// refuses the key for a request that differs; a mailbox at Rox drops a
    /// Message-ID it already has. Every failure leaves the send unconfirmed,
    /// because the first submission may have gone out.
    #[tracing::instrument(skip_all, fields(
        link_id = %claim.link.id, message_id = %claim.delivery.schedule.message_id,
        claim_id = %claim.delivery.token.0,
    ), err)]
    async fn resubmit_rox(&self, claim: &ScheduledClaim) -> anyhow::Result<Option<SentDelivery>> {
        if claim.delivery.message_id_header.is_none()
            || !may_resubmit(claim.delivery.submitted_at, Utc::now())
        {
            return Ok(None);
        }
        let prepared = match self.prepare(claim).await {
            Ok(prepared) => prepared,
            Err(PreparationError::AwaitingParent) => return Ok(None),
            Err(PreparationError::Retry(error) | PreparationError::Failed(error)) => {
                return Err(error);
            }
        };
        tracing::info!(
            event = "email_send.reconciliation_source",
            source = "resubmitted",
            "unconfirmed @rox.one send submitted again under its idempotency key"
        );
        match self.send_prepared(claim, prepared).await {
            Ok(sent) => Ok(Some(sent)),
            Err(SubmissionError::Rejected(error) | SubmissionError::Uncertain(error)) => Err(error),
        }
    }

    async fn send_prepared_rox(
        &self,
        rox: PreparedRoxSend,
    ) -> Result<(SentIds, RoxSentMetadata), SubmissionError> {
        let eml_key = format!("rox-eml/{}/{}.eml", rox.link_id, rox.message_db_id);
        self.s3_client
            .put(&self.attachment_bucket, &eml_key, &rox.raw_eml)
            .await
            .map_err(|error| {
                SubmissionError::Rejected(
                    EmailApiError::Transient {
                        message: format!("failed to persist Rox EML to S3: {error}"),
                    }
                    .into(),
                )
            })?;

        let mut sent_attachments = Vec::with_capacity(rox.attachments.len());
        let mut resend_attachments = Vec::with_capacity(rox.attachments.len());
        for (idx, attachment) in rox.attachments.iter().enumerate() {
            // A repeated submission writes the same objects again.
            let att_uuid = Uuid::new_v5(&rox.message_db_id, format!("attachment-{idx}").as_bytes());
            let object_key = format!("rox-att/{}/{}/{}", rox.link_id, rox.message_db_id, att_uuid);
            let sha256 = format!("{:x}", Sha256::digest(&attachment.data));
            let size_bytes = i64::try_from(attachment.data.len()).map_err(|_| {
                SubmissionError::Rejected(
                    EmailApiError::Permanent {
                        message: "attachment exceeds maximum supported size".to_owned(),
                    }
                    .into(),
                )
            })?;
            self.s3_client
                .put(&self.attachment_bucket, &object_key, &attachment.data)
                .await
                .map_err(|error| {
                    SubmissionError::Rejected(
                        EmailApiError::Transient {
                            message: format!("failed to persist Rox attachment to S3: {error}"),
                        }
                        .into(),
                    )
                })?;
            resend_attachments.push(ResendAttachment::from_bytes(
                attachment.file_name.clone(),
                attachment.content_type.clone(),
                attachment.content_id.clone(),
                &attachment.data,
            ));
            sent_attachments.push(RoxSentAttachment {
                id: att_uuid,
                filename: attachment.file_name.clone(),
                content_type: attachment.content_type.clone(),
                size_bytes,
                content_id: attachment.content_id.clone(),
                object_key,
                sha256,
            });
        }

        let mut internal_recipients = Vec::new();
        let mut seen_internal = HashSet::new();
        let mut external_to = Vec::new();
        let mut external_cc = Vec::new();
        let mut external_bcc = Vec::new();

        for (contacts, external_bucket) in [
            (&rox.to, &mut external_to),
            (&rox.cc, &mut external_cc),
            (&rox.bcc, &mut external_bcc),
        ] {
            for contact in contacts {
                let formatted = format_contact(contact);
                let active_internal = if let Ok(handle) = parse_rox_recipient_handle(&contact.email)
                {
                    match self
                        .rox_inbound_store
                        .lookup_by_handle(handle.as_str())
                        .await
                    {
                        Ok(Some(record)) if !record.blocked && record.inbound_ready => Some(record),
                        Ok(_) => None,
                        Err(_) => {
                            return Err(SubmissionError::Rejected(
                                EmailApiError::Transient {
                                    message: "failed to look up internal Rox recipient".to_owned(),
                                }
                                .into(),
                            ));
                        }
                    }
                } else {
                    None
                };
                if let Some(record) = active_internal {
                    if seen_internal.insert(record.handle.clone()) {
                        internal_recipients.push(record);
                    }
                } else {
                    external_bucket.push(formatted);
                }
            }
        }

        let has_external =
            !external_to.is_empty() || !external_cc.is_empty() || !external_bcc.is_empty();
        if !has_external && internal_recipients.is_empty() {
            return Err(SubmissionError::Rejected(
                EmailApiError::Permanent {
                    message: "email has no recipients".to_owned(),
                }
                .into(),
            ));
        }

        if has_external && !self.resend_transport.is_configured() {
            return Err(SubmissionError::Rejected(
                EmailApiError::Permanent {
                    message: "RESEND_API_KEY is not configured".to_owned(),
                }
                .into(),
            ));
        }

        let global_id = bracket_message_id(&rox.message_id_header);
        let mut resend_id: Option<String> = None;
        if has_external {
            let mut headers = BTreeMap::new();
            headers.insert("Message-ID".to_owned(), global_id.clone());
            if let Some(parent) = &rox.parent_message_id {
                headers.insert("In-Reply-To".to_owned(), bracket_message_id(parent));
            }
            if let Some(refs) = &rox.references
                && !refs.is_empty()
            {
                let formatted = refs
                    .iter()
                    .map(|r| bracket_message_id(r))
                    .collect::<Vec<_>>()
                    .join(" ");
                headers.insert("References".to_owned(), formatted);
            }
            let html = rox.body_html.clone().filter(|b| !b.is_empty());
            let mut text = rox.body_text.clone().filter(|b| !b.is_empty());
            if html.is_none() && text.is_none() {
                // Resend requires at least one non-empty body field.
                text = Some(" ".to_owned());
            }
            if !external_to.is_empty() || !external_cc.is_empty() {
                let (to, cc) = if external_to.is_empty() {
                    // Resend requires a non-empty `to` field even when `To` contained
                    // only internal `@rox.one` recipients and external recipients were in `Cc`.
                    (external_cc, Vec::new())
                } else {
                    (external_to, external_cc)
                };
                let payload = ResendEmailPayload {
                    from: format_contact(&rox.from),
                    to,
                    cc,
                    bcc: external_bcc,
                    reply_to: rox.reply_to.clone(),
                    subject: rox.subject.clone(),
                    html,
                    text,
                    headers,
                    attachments: resend_attachments,
                };
                let id = self
                    .resend_transport
                    .send(rox.message_db_id, &payload)
                    .await?;
                resend_id = Some(id);
            } else {
                // External recipients exist only in Bcc (e.g. Bcc-only or To was internal-only):
                // submit one Resend request per Bcc recipient to preserve Bcc privacy while
                // satisfying Resend's non-empty `to` requirement.
                for (idx, recipient) in external_bcc.into_iter().enumerate() {
                    let payload = ResendEmailPayload {
                        from: format_contact(&rox.from),
                        to: vec![recipient],
                        cc: Vec::new(),
                        bcc: Vec::new(),
                        reply_to: rox.reply_to.clone(),
                        subject: rox.subject.clone(),
                        html: html.clone(),
                        text: text.clone(),
                        headers: headers.clone(),
                        attachments: resend_attachments.clone(),
                    };
                    // The first request takes the key of a send with outside To or
                    // Cc: if a mailbox at Rox opened or closed since the first
                    // submission, Resend refuses the changed request instead of
                    // delivering the message again.
                    let key = match idx {
                        0 => format!("rox-send-{}", rox.message_db_id),
                        _ => format!("rox-send-{}-bcc-{idx}", rox.message_db_id),
                    };
                    let id = self
                        .resend_transport
                        .send_with_idempotency_key(&key, &payload)
                        .await
                        .map_err(|err| {
                            if resend_id.is_some() {
                                match err {
                                    SubmissionError::Rejected(e)
                                    | SubmissionError::Uncertain(e) => {
                                        SubmissionError::Uncertain(e)
                                    }
                                }
                            } else {
                                err
                            }
                        })?;
                    if resend_id.is_none() {
                        resend_id = Some(id);
                    }
                }
            }
        }

        let raw_mime_text = String::from_utf8_lossy(&rox.raw_eml).into_owned();
        if !internal_recipients.is_empty() {
            let internal_raw_mime = strip_bcc_headers_from_raw_mime(&raw_mime_text);
            let from_header = format_contact(&rox.from);
            let to_headers: Vec<String> = rox.to.iter().map(format_contact).collect();
            let in_reply_to = rox.parent_message_id.as_deref().map(bracket_message_id);
            let references: Vec<String> = rox
                .references
                .as_deref()
                .unwrap_or(&[])
                .iter()
                .map(|r| bracket_message_id(r))
                .collect();
            let now_unix = Utc::now().timestamp();

            for recipient in internal_recipients {
                let draft = InboundMessageDraft {
                    recipient_account_id: recipient.account_id,
                    recipient_address: recipient.address.clone(),
                    envelope_from: rox.from.email.to_ascii_lowercase(),
                    message_id: global_id.clone(),
                    in_reply_to: in_reply_to.clone(),
                    references: references.clone(),
                    subject: rox.subject.clone(),
                    text_body: rox.body_text.clone(),
                    html_body: rox.body_html.clone(),
                    raw_mime: Some(internal_raw_mime.clone()),
                    from_header: Some(from_header.clone()),
                    to_headers: to_headers.clone(),
                    attachments: Vec::new(),
                    received_at_unix: now_unix,
                };
                if let Err(error) = self.rox_inbound_store.deliver_idempotent(draft).await {
                    let wrapped = EmailApiError::Transient {
                        message: format!("failed internal Rox delivery: {error}"),
                    };
                    if resend_id.is_some() {
                        return Err(SubmissionError::Uncertain(wrapped.into()));
                    }
                    return Err(match error {
                        InboundEmailError::RecipientBlocked
                        | InboundEmailError::RecipientNotReady
                        | InboundEmailError::UnknownRecipient => {
                            SubmissionError::Rejected(wrapped.into())
                        }
                        _ => SubmissionError::Uncertain(wrapped.into()),
                    });
                }
            }
        }

        let provider_message_id = match resend_id {
            Some(id) => format!("resend:{id}"),
            None => format!("rox-sent:{}", rox.message_db_id),
        };
        let provider_thread_id = rox
            .existing_provider_thread_id
            .unwrap_or_else(|| format!("rox-thread:{}", rox.thread_db_id));
        let headers_jsonb = build_rox_headers_jsonb(
            &global_id,
            &rox.from,
            &rox.to,
            &rox.cc,
            &rox.subject,
            rox.parent_message_id.as_deref(),
            rox.references.as_deref(),
        );

        Ok((
            SentIds {
                provider_message_id,
                provider_thread_id,
            },
            RoxSentMetadata {
                global_id,
                headers_jsonb,
                attachments: sent_attachments,
            },
        ))
    }

    /// The reply's threading, or `None` while the message it answers is still
    /// being sent from this inbox. Gmail replaces the Message-ID a send
    /// carries, so a parent that was sent but has not synced back yet has its
    /// real one only at Gmail: one read by the id Gmail gave its send.
    async fn reply_threading(
        &self,
        claim: &ScheduledClaim,
        message: &MessageToSend,
    ) -> anyhow::Result<Option<ReplyThreading>> {
        let Some(parent_id) = message.replying_to_id else {
            return Ok(Some(ReplyThreading {
                parent_message_id: None,
                references: None,
                provider_thread_id: message.provider_thread_id.clone(),
            }));
        };
        let parent = email_messages_outbound::scheduled::delivery::reply_parent(
            &self.db,
            claim.link.id,
            parent_id,
        )
        .await?;
        let schedule = parent
            .as_ref()
            .and_then(|parent| parent.schedule.as_ref())
            .map(|schedule| ParentSchedule {
                send_time: schedule.send_time,
                sent: schedule.sent,
                delivery_status: schedule.delivery_status.clone(),
            });
        if waits_for_parent(
            schedule.as_ref(),
            claim.delivery.schedule.send_time,
            Utc::now(),
        ) {
            return Ok(None);
        }
        let (parent_provider_id, parent_thread_id) = parent
            .map(|parent| (parent.provider_id, parent.provider_thread_id))
            .unwrap_or_default();
        let provider_thread_id = message.provider_thread_id.clone().or(parent_thread_id);
        let (parent_message_id, references) =
            generate_email_threading_headers(&self.db, Some(parent_id)).await;
        if parent_message_id.is_some() || claim.link.provider == UserProvider::Rox {
            return Ok(Some(ReplyThreading {
                parent_message_id,
                references,
                provider_thread_id,
            }));
        }
        let Some(parent_provider_id) = parent_provider_id else {
            return Ok(Some(ReplyThreading {
                parent_message_id,
                references,
                provider_thread_id,
            }));
        };
        let fetched = match self
            .email_api
            .get_message(claim.link.id, &parent_provider_id)
            .await
        {
            Ok(fetched) => fetched,
            Err(EmailApiError::NotFound) => None,
            Err(error) => return Err(error.into()),
        };
        let header = |name: &str| {
            fetched
                .as_ref()
                .and_then(|fetched| fetched.message.headers_json.as_ref())
                .and_then(|headers| headers.as_array())
                .and_then(|headers| {
                    headers.iter().find(|header| {
                        header["name"]
                            .as_str()
                            .is_some_and(|header| header.eq_ignore_ascii_case(name))
                    })
                })
                .and_then(|header| header["value"].as_str())
                .map(str::to_owned)
        };
        tracing::info!(
            event = "email_send.parent_headers_fetched",
            found = fetched.is_some(),
            "reply took its parent's threading headers from the provider"
        );
        let (parent_message_id, references) = threading_headers(
            header("Message-ID").map(|id| id.trim_matches(['<', '>']).to_owned()),
            header("References"),
        );
        Ok(Some(ReplyThreading {
            parent_message_id,
            references,
            provider_thread_id,
        }))
    }
}

/// Whether Resend still keeps the idempotency key of a send submitted then.
fn may_resubmit(submitted_at: Option<DateTime<Utc>>, now: DateTime<Utc>) -> bool {
    submitted_at.is_some_and(|submitted| now - submitted < RESEND_KEY_LIFETIME)
}

fn classify_preparation_error(error: anyhow::Error) -> PreparationError {
    if error.is::<AttachmentSnapshotMismatch>()
        || error.is::<PreparedSendContentUnavailable>()
        || error.downcast_ref::<email_core::forwarded_attachments::ForwardedAttachmentError>().is_some_and(|error| matches!(error, email_core::forwarded_attachments::ForwardedAttachmentError::DraftNotFound | email_core::forwarded_attachments::ForwardedAttachmentError::AttachmentNotFound))
        || error.downcast_ref::<EmailApiError>().is_some_and(|error| {
            matches!(
                error,
                EmailApiError::AuthRequired
                    | EmailApiError::Forbidden
                    | EmailApiError::NotFound
                    | EmailApiError::Conflict
                    | EmailApiError::SendRejected { .. }
                    | EmailApiError::ContentTooLarge
                    | EmailApiError::Permanent { .. }
            )
        })
    {
        PreparationError::Failed(error)
    } else {
        PreparationError::Retry(error)
    }
}

fn classify_submission_error(error: EmailApiError) -> SubmissionError {
    // Transport failures, server failures, and malformed success responses
    // cannot establish that Gmail refused delivery.
    match error {
        EmailApiError::AuthRequired
        | EmailApiError::Forbidden
        | EmailApiError::NotFound
        | EmailApiError::Conflict
        | EmailApiError::SendRejected { .. }
        | EmailApiError::RateLimited { .. } => SubmissionError::Rejected(error.into()),
        _ => SubmissionError::Uncertain(error.into()),
    }
}

fn apply_sent_ids(message: &mut MessageToSend, sent_ids: SentIds) {
    message.provider_id = Some(sent_ids.provider_message_id);
    message.provider_thread_id = Some(sent_ids.provider_thread_id);
}

<<<<<<< HEAD
fn bracket_message_id(raw: &str) -> String {
    let bare = raw.trim().trim_matches(['<', '>']);
    format!("<{bare}>")
}

/// Removes RFC 5322 `Bcc:` headers (including folded continuation lines) from the header block
/// before persisting raw MIME for internal `@rox.one` recipients.
fn strip_bcc_headers_from_raw_mime(raw: &str) -> String {
    let (header_part, separator, body_part) = if let Some(idx) = raw.find("\r\n\r\n") {
        (&raw[..idx], "\r\n\r\n", &raw[idx + 4..])
    } else if let Some(idx) = raw.find("\n\n") {
        (&raw[..idx], "\n\n", &raw[idx + 2..])
    } else {
        (raw, "", "")
    };
    let line_ending = if separator == "\r\n\r\n" || header_part.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let mut kept_lines: Vec<&str> = Vec::new();
    let mut skipping_bcc = false;
    for line in header_part.split('\n') {
        let clean = line.strip_suffix('\r').unwrap_or(line);
        if skipping_bcc {
            if clean.starts_with(' ') || clean.starts_with('\t') {
                continue;
            }
            skipping_bcc = false;
        }
        if clean.len() >= 4 && clean[..4].eq_ignore_ascii_case("bcc:") {
            skipping_bcc = true;
            continue;
        }
        kept_lines.push(clean);
    }
    let mut out = kept_lines.join(line_ending);
    out.push_str(separator);
    out.push_str(body_part);
    out
}

fn format_contact(contact: &ContactInfo) -> String {
    let email = contact.email.trim();
    match contact
        .name
        .as_deref()
        .map(|n| n.replace(['\r', '\n'], " "))
        .map(|n| n.trim().to_owned())
        .filter(|n| !n.is_empty())
    {
        Some(name) => {
            let needs_quotes = name.chars().any(|c| {
                matches!(
                    c,
                    '"' | '\\' | ',' | ';' | '<' | '>' | '(' | ')' | ':' | '@' | '.'
                )
            });
            if needs_quotes {
                let escaped = name.replace('\\', "\\\\").replace('"', "\\\"");
                format!("\"{escaped}\" <{email}>")
            } else {
                format!("{name} <{email}>")
            }
        }
        None => email.to_owned(),
    }
}

fn extract_reply_to_header(headers_json: Option<&serde_json::Value>) -> Option<String> {
    headers_json?
        .as_array()?
        .iter()
        .find(|header| {
            header["name"]
                .as_str()
                .is_some_and(|name| name.eq_ignore_ascii_case("reply-to"))
        })
        .and_then(|header| header["value"].as_str())
        .map(|value| value.replace(['\r', '\n'], " "))
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

fn build_rox_headers_jsonb(
    global_id: &str,
    from: &ContactInfo,
    to: &[ContactInfo],
    cc: &[ContactInfo],
    subject: &str,
    parent_message_id: Option<&str>,
    references: Option<&[String]>,
) -> serde_json::Value {
    let mut headers = vec![
        serde_json::json!({ "name": "Message-ID", "value": global_id }),
        serde_json::json!({ "name": "From", "value": format_contact(from) }),
        serde_json::json!({ "name": "Subject", "value": subject }),
        serde_json::json!({ "name": "Date", "value": Utc::now().to_rfc2822() }),
    ];
    if !to.is_empty() {
        let to_val = to.iter().map(format_contact).collect::<Vec<_>>().join(", ");
        headers.push(serde_json::json!({ "name": "To", "value": to_val }));
    }
    if !cc.is_empty() {
        let cc_val = cc.iter().map(format_contact).collect::<Vec<_>>().join(", ");
        headers.push(serde_json::json!({ "name": "Cc", "value": cc_val }));
    }
    if let Some(parent) = parent_message_id {
        headers.push(
            serde_json::json!({ "name": "In-Reply-To", "value": bracket_message_id(parent) }),
        );
    }
    if let Some(refs) = references
        && !refs.is_empty()
    {
        let refs_val = refs
            .iter()
            .map(|r| bracket_message_id(r))
            .collect::<Vec<_>>()
            .join(" ");
        headers.push(serde_json::json!({ "name": "References", "value": refs_val }));
    }
    serde_json::Value::Array(headers)
}

async fn persist_rox_completion(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    link_id: Uuid,
    message_db_id: Uuid,
    thread_db_id: Uuid,
    rox_sent: Option<RoxSentMetadata>,
) -> anyhow::Result<()> {
    if let Some(meta) = rox_sent {
        let has_attachments = !meta.attachments.is_empty();
        sqlx::query!(
            r#"
            UPDATE email_messages
            SET global_id = $1,
                headers_jsonb = $2,
                sent_at = COALESCE(sent_at, NOW()),
                has_attachments = has_attachments OR $3,
                updated_at = NOW()
            WHERE id = $4 AND link_id = $5
            "#,
            meta.global_id,
            meta.headers_jsonb,
            has_attachments,
            message_db_id,
            link_id,
        )
        .execute(&mut **tx)
        .await?;

        for att in meta.attachments {
            let filename: String = att.filename.chars().take(512).collect();
            let mime_type: String = att.content_type.chars().take(255).collect();
            let content_id = att
                .content_id
                .as_deref()
                .map(|cid| cid.chars().take(255).collect::<String>());
            sqlx::query!(
                r#"
                INSERT INTO email_attachments (
                    id, message_id, provider_attachment_id, filename, mime_type, size_bytes, content_id
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7)
                ON CONFLICT (id) DO NOTHING
                "#,
                att.id,
                message_db_id,
                att.id.to_string(),
                filename,
                mime_type,
                att.size_bytes,
                content_id,
            )
            .execute(&mut **tx)
            .await?;

            sqlx::query!(
                r#"
                INSERT INTO email_attachment_blobs (attachment_id, object_key, sha256, size_bytes)
                VALUES ($1, $2, $3, $4)
                ON CONFLICT (attachment_id) DO UPDATE
                SET object_key = EXCLUDED.object_key,
                    sha256 = EXCLUDED.sha256,
                    size_bytes = EXCLUDED.size_bytes
                "#,
                att.id,
                att.object_key,
                att.sha256,
                att.size_bytes,
            )
            .execute(&mut **tx)
            .await?;
        }
    }

    let message_ids = vec![message_db_id];
    email_db_client::labels::insert::insert_message_labels_batch(
        &mut **tx,
        &message_ids,
        system_labels::SENT,
        link_id,
    )
    .await?;
    email_db_client::labels::delete::delete_message_labels_batch(
        &mut **tx,
        &message_ids,
        system_labels::DRAFT,
        link_id,
    )
    .await?;

    email_db_client::threads::update::recompute_thread_metadata(&mut *tx, thread_db_id, link_id)
        .await?;
    email_db_client::threads::update::sync_thread_attachment_flags(&mut *tx, thread_db_id).await?;
    Ok(())
||||||| 969dd62ca1
=======
async fn record_sent_contacts<I: ContactsIngress + ContactListIngress>(
    contacts_ingress: &I,
    link: &Link,
    message: &MessageToSend,
) {
    if cfg!(not(feature = "contacts_sync")) {
        return;
    }
    let recipients = email_core::mailbox::inbox_sync::sent_recipient_contacts(
        &link.rox_id,
        link.id,
        message
            .to
            .iter()
            .flatten()
            .chain(message.cc.iter().flatten())
            .chain(message.bcc.iter().flatten())
            .map(|contact| contact.email.as_str()),
    );
    if recipients.is_empty() {
        return;
    }
    let connections = recipients
        .iter()
        .map(|contact| ContactConnection::new(link.rox_id.clone(), contact.clone()))
        .collect();
    let count = recipients.len();
    let _ = contacts_ingress
        .enqueue_contact_connections(connections)
        .await
        .inspect_err(|error| {
            tracing::warn!(
                error = ?error,
                link_id = %link.id,
                count,
                "failed to enqueue sent-mail contact connections"
            );
        });
    let _ = contacts_ingress
        .record_inbox_contacts(inbox_source(link), recipients)
        .await
        .inspect_err(|error| {
            tracing::warn!(
                error = ?error,
                link_id = %link.id,
                "failed to record sent-mail inbox contacts"
            );
        });
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
}

#[cfg(test)]
mod test;
