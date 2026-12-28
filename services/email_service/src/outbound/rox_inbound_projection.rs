//! Projects `@rox.one` inbound deliveries (`rox_inbound_deliveries`) into
//! the unified Mail index (`email_links`, `email_threads`, `email_messages`,
//! `email_contacts`, `email_message_recipients`, `email_message_labels`,
//! `email_attachments`, `email_attachment_blobs`) and S3 object storage.

use std::collections::HashSet;

use chrono::{DateTime, Utc};
use email_core::events::{EmailMacroEvent, MessageReceivedMetadata};
use email_types::db::address::{EmailAddress, ParsedAddresses};
use email_types::service::label::system_labels;
use mailparse::{DispositionType, MailAddr, MailHeader, MailHeaderMap};
use rox_event_broker_core::RoxEventBroker;
use rox_event_broker_core::RoxEventBrokerService;
use rox_event_broker_outbound::kafka_event_publisher::KafkaEventPublisher;
use rox_event_broker_outbound::spawner::TrackedSpawner;
use rox_user_id::email::EmailStr;
use rox_user_id::handle::MailboxHandle;
use rox_user_id::user_id::RoxUserIdStr;
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use uuid::Uuid;

use crate::inbound_mail::{
    InboundMessageDraft, header_decoding_is_cheap, mime_is_cheap_to_parse, remove_nul,
};
use crate::outbound::mailbox_init::ensure_rox_mailbox_state;

#[cfg(test)]
mod test;

/// Broker type shared by the API server and pubsub workers.
pub type ProjectionEventBroker = RoxEventBrokerService<KafkaEventPublisher, TrackedSpawner>;

/// Outcome of projecting a `rox_inbound_deliveries` row into Mail tables.
pub struct ProjectedInbound {
    pub link_id: Uuid,
    pub thread_id: Uuid,
    pub message_id: Uuid,
}

/// Optional S3 and event-broker collaborators for full inbound projection.
#[derive(Clone, Default)]
pub struct InboundProjectionDeps {
    pub s3_client: Option<s3_client::S3>,
    pub attachment_bucket: Option<String>,
    pub rox_event_broker: Option<ProjectionEventBroker>,
}

struct DecodedMimeAttachment {
    filename: Option<String>,
    mime_type: String,
    content_id: Option<String>,
    bytes: Vec<u8>,
}

/// Projects an accepted `@rox.one` delivery into the recipient's `ROX` inbox.
///
/// Safe to invoke on redeliveries: if the `ROX` link cannot be tied to an
/// `account_user_links` identity (for example, bare directory-only fixtures),
/// returns `Ok(None)` without failing delivery; if `rox-in:{stored_id}` is
/// already projected, returns its existing thread id without duplicating rows
/// or events.
pub async fn project_inbound_delivery(
    pool: &PgPool,
    deps: &InboundProjectionDeps,
    stored_id: Uuid,
    draft: &InboundMessageDraft,
    received_at: DateTime<Utc>,
) -> anyhow::Result<Option<ProjectedInbound>> {
    let Some((link_id, owner_rox_id)) =
        ensure_recipient_rox_link(pool, draft.recipient_account_id, &draft.recipient_address)
            .await?
    else {
        return Ok(None);
    };

    let provider_id = format!("rox-in:{stored_id}");
    if let Some(existing) = sqlx::query!(
        r#"
        SELECT id, thread_id
        FROM email_messages
        WHERE link_id = $1 AND provider_id = $2
        LIMIT 1
        "#,
        link_id,
        provider_id,
    )
    .fetch_optional(pool)
    .await?
    {
        return Ok(Some(ProjectedInbound {
            link_id,
            thread_id: existing.thread_id,
            message_id: existing.id,
        }));
    }

    let (parsed_from, parsed_to, parsed_cc, mime_attachments) =
        parse_addresses_and_attachments(draft);
    let from_email = parsed_from
        .as_ref()
        .map(|addr| addr.email_address.clone())
        .unwrap_or_else(|| draft.envelope_from.clone());
    let from_name = parsed_from.as_ref().and_then(|addr| addr.name.clone());

    let to_addresses = if parsed_to.is_empty() {
        vec![new_email_address(draft.recipient_address.clone(), None)]
    } else {
        parsed_to
    };
    let to_emails: Vec<String> = to_addresses
        .iter()
        .map(|addr| addr.email_address.clone())
        .collect();

    let upserted_contacts =
        email_contacts_outbound::upsert_message::parse_and_upsert_message_contacts(
            pool,
            link_id,
            ParsedAddresses {
                from: Some(new_email_address(from_email.clone(), from_name.clone())),
                to: to_addresses,
                cc: parsed_cc,
                bcc: Vec::new(),
            },
        )
        .await?;

    let message_db_id = rox_uuid::generate_uuid_v7();
    let mut uploaded_attachments = Vec::with_capacity(mime_attachments.len());
    if let (Some(s3), Some(bucket)) = (&deps.s3_client, &deps.attachment_bucket) {
        if let Some(raw_mime) = draft.raw_mime.as_deref() {
            let eml_key = format!("rox-eml/{link_id}/{message_db_id}.eml");
            s3.put(bucket, &eml_key, raw_mime.as_bytes()).await?;
        }
        for att in mime_attachments {
            let att_id = rox_uuid::generate_uuid_v7();
            let sha256 = format!("{:x}", Sha256::digest(&att.bytes));
            let size_bytes = i64::try_from(att.bytes.len())?;
            let object_key = format!("rox-att/{link_id}/{message_db_id}/{att_id}");
            s3.put(bucket, &object_key, &att.bytes).await?;
            uploaded_attachments.push((att_id, object_key, sha256, size_bytes, att));
        }
    }

    let mut tx = pool.begin().await?;

    let (thread_db_id, provider_thread_id, replying_to_id, is_new_thread) =
        resolve_or_create_thread(&mut tx, link_id, draft, received_at).await?;

    let headers_jsonb = build_headers_jsonb(
        draft,
        &from_email,
        from_name.as_deref(),
        &to_emails,
        received_at,
    );
    let snippet = draft
        .text_body
        .as_deref()
        .map(|body| body.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(300).collect::<String>());
    let body_html_sanitized = draft
        .html_body
        .as_deref()
        .map(email_utils::sanitize_email_html);
    let size_estimate = draft
        .raw_mime
        .as_ref()
        .map(|raw| i64::try_from(raw.len()).unwrap_or(i64::MAX))
        .or_else(|| {
            let text_len = draft.text_body.as_ref().map_or(0, String::len);
            let html_len = draft.html_body.as_ref().map_or(0, String::len);
            i64::try_from(text_len + html_len).ok()
        });
    let has_attachments = !uploaded_attachments.is_empty();

    let inserted_id = sqlx::query_scalar!(
        r#"
        INSERT INTO email_messages (
            id, provider_id, link_id, global_id, thread_id, provider_thread_id,
            replying_to_id, internal_date_ts, snippet, size_estimate, subject,
            from_name, from_contact_id, sent_at, has_attachments,
            is_read, is_starred, is_sent, is_draft,
            body_text, body_html_sanitized, headers_jsonb
        )
        VALUES (
            $1, $2, $3, $4, $5, $6,
            $7, $8, $9, $10, $11,
            $12, $13, $8, $14,
            false, false, false, false,
            $15, $16, $17
        )
        ON CONFLICT (link_id, provider_id) WHERE provider_id IS NOT NULL DO NOTHING
        RETURNING id
        "#,
        message_db_id,
        provider_id,
        link_id,
        draft.message_id,
        thread_db_id,
        provider_thread_id,
        replying_to_id,
        received_at,
        snippet,
        size_estimate,
        draft.subject,
        from_name,
        upserted_contacts.from_contact_id,
        has_attachments,
        draft.text_body,
        body_html_sanitized,
        headers_jsonb,
    )
    .fetch_optional(&mut *tx)
    .await?;

    let Some(message_db_id) = inserted_id else {
        tx.rollback().await?;
        let existing = sqlx::query!(
            r#"
            SELECT id, thread_id
            FROM email_messages
            WHERE link_id = $1 AND provider_id = $2
            LIMIT 1
            "#,
            link_id,
            provider_id,
        )
        .fetch_one(pool)
        .await?;
        return Ok(Some(ProjectedInbound {
            link_id,
            thread_id: existing.thread_id,
            message_id: existing.id,
        }));
    };

    email_contacts_outbound::upsert_message::upsert_message_recipients(
        &mut tx,
        message_db_id,
        &upserted_contacts,
    )
    .await?;

    let message_ids = vec![message_db_id];
    email_labels_core::state::insert_message_labels_batch(
        &mut email_labels_outbound::PgLabelState(&mut tx),
        &message_ids,
        system_labels::INBOX,
        link_id,
    )
    .await?;
    email_labels_core::state::insert_message_labels_batch(
        &mut email_labels_outbound::PgLabelState(&mut tx),
        &message_ids,
        system_labels::UNREAD,
        link_id,
    )
    .await?;

    let attachment_count = u32::try_from(uploaded_attachments.len()).unwrap_or(u32::MAX);
    for (att_id, object_key, sha256, size_bytes, att) in uploaded_attachments {
        let filename = att
            .filename
            .as_deref()
            .map(|name| name.chars().take(512).collect::<String>());
        let mime_type: String = att.mime_type.chars().take(255).collect();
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
            "#,
            att_id,
            message_db_id,
            att_id.to_string(),
            filename,
            mime_type,
            size_bytes,
            content_id,
        )
        .execute(&mut *tx)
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
            att_id,
            object_key,
            sha256,
            size_bytes,
        )
        .execute(&mut *tx)
        .await?;
    }

    email_threads_outbound::update::recompute_thread_metadata(&mut tx, thread_db_id, link_id)
        .await?;
    email_threads_outbound::update::sync_thread_attachment_flags(&mut tx, thread_db_id).await?;

    tx.commit().await?;

    if let Some(broker) = &deps.rox_event_broker
        && let Ok(owner) = RoxUserIdStr::try_from(owner_rox_id)
    {
        let _ = broker
            .send_event(&EmailMacroEvent::message_received(
                MessageReceivedMetadata {
                    link_id,
                    owner,
                    message_id: message_db_id,
                    provider_message_id: provider_id,
                    thread_id: thread_db_id,
                    provider_thread_id,
                    is_new_thread,
                    subject: Some(draft.subject.clone()),
                    from_email: Some(from_email),
                    from_name,
                    to_emails,
                    attachment_count,
                    is_spam_or_trash: false,
                    received_at: Some(received_at),
                    labels_gained: Vec::new(),
                },
            ))
            .inspect_err(|error| {
                tracing::error!(?error, %link_id, %message_db_id, "failed to publish inbound EmailMacroEvent");
            });
    }

    Ok(Some(ProjectedInbound {
        link_id,
        thread_id: thread_db_id,
        message_id: message_db_id,
    }))
}

async fn ensure_recipient_rox_link(
    pool: &PgPool,
    account_id: Uuid,
    recipient_address: &str,
) -> anyhow::Result<Option<(Uuid, String)>> {
    let linked_identities: Vec<String> = sqlx::query_scalar!(
        r#"
        SELECT user_profile_id
        FROM account_user_links
        WHERE account_id = $1
        ORDER BY is_primary DESC, created_at ASC
        "#,
        account_id,
    )
    .fetch_all(pool)
    .await?;

    if let Some(existing) = sqlx::query!(
        r#"
        SELECT id, rox_id, fusionauth_user_id
        FROM email_links
        WHERE lower(email_address) = lower($1)
          AND provider = 'ROX'
          AND deleting_at IS NULL
        LIMIT 1
        "#,
        recipient_address,
    )
    .fetch_optional(pool)
    .await?
    {
        if !linked_identities.is_empty()
            && !linked_identities.iter().any(|id| id == &existing.rox_id)
        {
            anyhow::bail!("Rox email_link ownership mismatch for account {account_id}");
        }
        let mut tx = pool.begin().await?;
        let local = recipient_address
            .split_once('@')
            .map(|(l, _)| l)
            .unwrap_or_default();
        if let Ok(handle) = MailboxHandle::parse_normalized(local) {
            ensure_rox_mailbox_state(
                tx.as_mut(),
                existing.id,
                &handle,
                &existing.rox_id,
                &existing.fusionauth_user_id,
            )
            .await?;
        }
        tx.commit().await?;
        return Ok(Some((existing.id, existing.rox_id)));
    }

    let Some(identity) = sqlx::query!(
        r#"
        SELECT user_profile_id, rox_user_id
        FROM account_user_links
        WHERE account_id = $1
        ORDER BY is_primary DESC, created_at ASC
        LIMIT 1
        "#,
        account_id,
    )
    .fetch_optional(pool)
    .await?
    else {
        return Ok(None);
    };

    let rox_id_raw = identity.user_profile_id;
    let Ok(rox_id) = RoxUserIdStr::try_from(rox_id_raw.clone()) else {
        return Ok(None);
    };
    let fusionauth_user_id = identity
        .rox_user_id
        .map(|id| id.to_string())
        .unwrap_or_else(|| rox_id_raw.clone());

    let local = recipient_address
        .split_once('@')
        .map(|(l, _)| l)
        .unwrap_or_default();
    let handle = MailboxHandle::parse_normalized(local)
        .map_err(|_| anyhow::anyhow!("invalid Rox recipient handle"))?;
    let canonical_address = handle.email_address();

    let mut tx = pool.begin().await?;
    sqlx::query!(
        "SELECT 1 AS locked FROM pg_advisory_xact_lock(hashtextextended($1, 0))",
        format!("rox-mailbox:{canonical_address}")
    )
    .fetch_one(&mut *tx)
    .await?;

    if let Some(raced) = sqlx::query!(
        r#"
        SELECT id, rox_id, fusionauth_user_id
        FROM email_links
        WHERE lower(email_address) = lower($1)
          AND provider = 'ROX'
          AND deleting_at IS NULL
        LIMIT 1
        "#,
        canonical_address,
    )
    .fetch_optional(&mut *tx)
    .await?
    {
        ensure_rox_mailbox_state(
            tx.as_mut(),
            raced.id,
            &handle,
            &raced.rox_id,
            &raced.fusionauth_user_id,
        )
        .await?;
        tx.commit().await?;
        return Ok(Some((raced.id, raced.rox_id)));
    }

    let has_active_primary = sqlx::query_scalar!(
        r#"
        SELECT EXISTS (
            SELECT 1
            FROM email_links
            WHERE rox_id = $1
              AND is_primary
              AND deleting_at IS NULL
        ) AS "exists!"
        "#,
        rox_id.as_ref(),
    )
    .fetch_one(&mut *tx)
    .await?;

    let link = email_types::email::service::link::Link {
        id: rox_uuid::generate_uuid_v7(),
        rox_id,
        fusionauth_user_id: fusionauth_user_id.clone(),
        email_address: EmailStr::try_from(canonical_address)?,
        provider: email_types::email::service::link::UserProvider::Rox,
        is_sync_active: false,
        is_primary: !has_active_primary,
        needs_reauth: false,
        last_sync_error_at: None,
        created_at: Default::default(),
        updated_at: Default::default(),
    };
    let link = email_links_outbound::upsert_link(tx.as_mut(), link).await?;
    ensure_rox_mailbox_state(
        tx.as_mut(),
        link.id,
        &handle,
        link.rox_id.as_ref(),
        &fusionauth_user_id,
    )
    .await?;
    tx.commit().await?;
    Ok(Some((link.id, link.rox_id.as_ref().to_owned())))
}

async fn resolve_or_create_thread(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    link_id: Uuid,
    draft: &InboundMessageDraft,
    received_at: DateTime<Utc>,
) -> anyhow::Result<(Uuid, String, Option<Uuid>, bool)> {
    let mut candidate_global_ids = Vec::new();
    let mut seen = HashSet::new();
    for raw in draft
        .in_reply_to
        .iter()
        .chain(draft.references.iter().rev())
    {
        let trimmed = raw.trim();
        let bare = trimmed.trim_matches(['<', '>']);
        let bracketed = format!("<{bare}>");
        for candidate in [trimmed.to_owned(), bracketed, bare.to_owned()] {
            if !candidate.is_empty() && seen.insert(candidate.clone()) {
                candidate_global_ids.push(candidate);
            }
        }
    }

    let parent_match = if candidate_global_ids.is_empty() {
        None
    } else {
        sqlx::query!(
            r#"
            SELECT m.id, m.thread_id, t.provider_id AS thread_provider_id
            FROM email_messages m
            JOIN email_threads t ON t.id = m.thread_id
            WHERE m.link_id = $1
              AND m.global_id = ANY($2)
            ORDER BY m.created_at ASC, m.id ASC
            LIMIT 1
            "#,
            link_id,
            &candidate_global_ids,
        )
        .fetch_optional(&mut **tx)
        .await?
    };

    if let Some(parent) = parent_match {
        let provider_thread_id = match parent.thread_provider_id {
            Some(pid) if !pid.is_empty() => pid,
            _ => {
                let pid = format!("rox-thread:{}", parent.thread_id);
                sqlx::query!(
                    "UPDATE email_threads SET provider_id = $1, updated_at = NOW() WHERE id = $2 AND link_id = $3",
                    pid,
                    parent.thread_id,
                    link_id,
                )
                .execute(&mut **tx)
                .await?;
                pid
            }
        };
        let replying_to_id = match draft.in_reply_to.as_deref() {
            Some(reply_id) => {
                let bare = reply_id.trim().trim_matches(['<', '>']);
                let reply_candidates = vec![
                    reply_id.trim().to_owned(),
                    format!("<{bare}>"),
                    bare.to_owned(),
                ];
                sqlx::query_scalar!(
                    r#"
                    SELECT id
                    FROM email_messages
                    WHERE link_id = $1 AND global_id = ANY($2)
                    LIMIT 1
                    "#,
                    link_id,
                    &reply_candidates,
                )
                .fetch_optional(&mut **tx)
                .await?
            }
            None => None,
        };
        return Ok((parent.thread_id, provider_thread_id, replying_to_id, false));
    }

    let thread_id = rox_uuid::generate_uuid_v7();
    let provider_thread_id = format!("rox-thread:{thread_id}");
    sqlx::query!(
        r#"
        INSERT INTO email_threads (
            id, provider_id, link_id, inbox_visible, is_read,
            latest_inbound_message_ts, latest_non_spam_message_ts, has_received_mail
        )
        VALUES ($1, $2, $3, true, false, $4, $4, true)
        "#,
        thread_id,
        provider_thread_id,
        link_id,
        received_at,
    )
    .execute(&mut **tx)
    .await?;

    Ok((thread_id, provider_thread_id, None, true))
}

fn parse_addresses_and_attachments(
    draft: &InboundMessageDraft,
) -> (
    Option<EmailAddress>,
    Vec<EmailAddress>,
    Vec<EmailAddress>,
    Vec<DecodedMimeAttachment>,
) {
    let mut from = draft
        .from_header
        .as_deref()
        .and_then(|val| parse_address_list(val).into_iter().next());
    let mut to: Vec<EmailAddress> = draft
        .to_headers
        .iter()
        .flat_map(|val| parse_address_list(val))
        .collect();
    let mut cc = Vec::new();
    let mut attachments = Vec::new();

    if let Some(raw_mime) = draft.raw_mime.as_deref()
        && mime_is_cheap_to_parse(raw_mime)
        && let Ok(mail) = mailparse::parse_mail(raw_mime.as_bytes())
    {
        if from.is_none()
            && let Some(val) = mail.headers.get_first_header("From")
        {
            from = parse_address_header(val).into_iter().next();
        }
        if to.is_empty()
            && let Some(val) = mail.headers.get_first_header("To")
        {
            to = parse_address_header(val);
        }
        if let Some(val) = mail.headers.get_first_header("Cc") {
            cc = parse_address_header(val);
        }

        let mut stack = vec![(&mail, 0_u8)];
        while let Some((part, depth)) = stack.pop() {
            if depth > 16 {
                continue;
            }
            let disposition = part.get_content_disposition();
            let filename = disposition
                .params
                .get("filename")
                .or_else(|| part.ctype.params.get("name"))
                .cloned()
                .map(remove_nul);
            let content_id = part.headers.get_first_value("Content-ID").map(|value| {
                remove_nul(value)
                    .trim()
                    .trim_start_matches('<')
                    .trim_end_matches('>')
                    .to_owned()
            });
            let is_text = matches!(part.ctype.mimetype.as_str(), "text/plain" | "text/html");
            let is_attachment = !part.ctype.mimetype.starts_with("multipart/")
                && (filename.is_some()
                    || disposition.disposition == DispositionType::Attachment
                    || (!is_text && content_id.is_some())
                    || part.ctype.mimetype.eq_ignore_ascii_case("message/rfc822"));
            if is_attachment {
                if let Ok(bytes) = part.get_body_raw() {
                    attachments.push(DecodedMimeAttachment {
                        filename,
                        mime_type: remove_nul(part.ctype.mimetype.clone()),
                        content_id,
                        bytes,
                    });
                }
                if part.ctype.mimetype.eq_ignore_ascii_case("message/rfc822") {
                    continue;
                }
            }
            for child in part.subparts.iter().rev() {
                stack.push((child, depth + 1));
            }
        }
    }

    (from, to, cc, attachments)
}

fn parse_address_list(raw: &str) -> Vec<EmailAddress> {
    let line = raw.replace(['\r', '\n'], " ");
    if !header_decoding_is_cheap(&line) {
        return Vec::new();
    }
    let header = format!("Value: {line}");
    mailparse::parse_header(header.as_bytes())
        .map(|(header, _)| parse_address_header(&header))
        .unwrap_or_default()
}

/// Splits the addresses before decoding their names: an encoded name may hold
/// a comma.
fn parse_address_header(header: &MailHeader<'_>) -> Vec<EmailAddress> {
    let Ok(parsed) = mailparse::addrparse_header(header) else {
        return Vec::new();
    };
    parsed
        .iter()
        .flat_map(|addr| match addr {
            MailAddr::Single(single) => vec![single],
            MailAddr::Group(group) => group.addrs.iter().collect(),
        })
        .map(|single| {
            new_email_address(
                single.addr.to_ascii_lowercase(),
                single.display_name.clone().map(remove_nul),
            )
        })
        .collect()
}

fn new_email_address(email_address: String, name: Option<String>) -> EmailAddress {
    EmailAddress {
        id: rox_uuid::generate_uuid_v7(),
        email_address,
        name,
        created_at: Utc::now(),
    }
}

fn build_headers_jsonb(
    draft: &InboundMessageDraft,
    from_email: &str,
    from_name: Option<&str>,
    to_emails: &[String],
    received_at: DateTime<Utc>,
) -> serde_json::Value {
    let from_value = match from_name.map(str::trim).filter(|n| !n.is_empty()) {
        Some(name) => format!("{name} <{from_email}>"),
        None => format!("<{from_email}>"),
    };
    let mut headers = vec![
        serde_json::json!({ "name": "Message-ID", "value": draft.message_id }),
        serde_json::json!({ "name": "From", "value": from_value }),
        serde_json::json!({ "name": "Subject", "value": draft.subject }),
        serde_json::json!({ "name": "Date", "value": received_at.to_rfc2822() }),
    ];
    if !to_emails.is_empty() {
        headers.push(serde_json::json!({ "name": "To", "value": to_emails.join(", ") }));
    }
    if let Some(in_reply_to) = &draft.in_reply_to {
        headers.push(serde_json::json!({ "name": "In-Reply-To", "value": in_reply_to }));
    }
    if !draft.references.is_empty() {
        headers
            .push(serde_json::json!({ "name": "References", "value": draft.references.join(" ") }));
    }
    serde_json::Value::Array(headers)
}
