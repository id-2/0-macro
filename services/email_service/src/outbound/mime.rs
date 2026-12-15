//! Normalize RFC 5322 mail without provider-specific HTTP payload assumptions.

use chrono::{DateTime, TimeZone, Utc};
use email_api_client_core::models::{CalendarPart, EmailApiError, MessageWithCalendarParts};
use email_types::service::{address::ContactInfo, attachment::Attachment, message::Message};
use mailparse::{MailAddr, MailHeaderMap, ParsedMail};
use uuid::Uuid;

/// Provider-neutral message facts; no credentials, gateway or sync work.
pub(crate) struct MimeSource<'a> {
    pub id: &'a str,
    pub thread_id: &'a str,
    pub received_at: DateTime<Utc>,
    pub is_read: bool,
    pub is_starred: bool,
    pub is_sent: bool,
    pub is_draft: bool,
}

pub(crate) struct ParsedMime {
    pub content: MessageWithCalendarParts,
    pub attachment_bytes: Vec<(String, Vec<u8>)>,
}

/// Additional bounds for archive uploads. Existing provider sync retains its
/// depth limit without adopting the archive endpoint's upload policy.
#[derive(Clone, Copy)]
pub(crate) struct MimeLimits {
    pub max_parts: usize,
    pub max_decoded_attachment_bytes: usize,
}

pub(crate) fn parse(
    link: Uuid,
    source: &MimeSource<'_>,
    bytes: &[u8],
    retain_attachment_bytes: bool,
    limits: Option<MimeLimits>,
) -> Result<ParsedMime, EmailApiError> {
    let mail = mailparse::parse_mail(bytes).map_err(|_| invalid_mime())?;
    let mut text = None;
    let mut html = None;
    let mut attachments = Vec::new();
    let mut calendar_parts = Vec::new();
    let mut attachment_bytes = Vec::new();
    let mut decoded_size = 0_usize;
    let mut part_count = 0_usize;
    let mut stack = vec![(&mail, "0".to_owned(), 0_u8)];
    while let Some((part, path, depth)) = stack.pop() {
        part_count += 1;
        if depth > 32 || limits.is_some_and(|limits| part_count > limits.max_parts) {
            return Err(invalid_mime());
        }
        let disposition = part.get_content_disposition();
        let filename = disposition
            .params
            .get("filename")
            .or_else(|| part.ctype.params.get("name"))
            .cloned();
        let content_id = part.headers.get_first_value("Content-ID").map(|value| {
            value
                .trim()
                .trim_start_matches('<')
                .trim_end_matches('>')
                .to_owned()
        });
        let is_text = matches!(part.ctype.mimetype.as_str(), "text/plain" | "text/html");
        let is_attachment = !part.ctype.mimetype.starts_with("multipart/")
            && (filename.is_some()
                || disposition.disposition == mailparse::DispositionType::Attachment
                || (!is_text && content_id.is_some())
                || part.ctype.mimetype.eq_ignore_ascii_case("message/rfc822"));
        if part.ctype.mimetype.eq_ignore_ascii_case("text/calendar") {
            calendar_parts.push(CalendarPart {
                part_id: Some(path.clone()),
                filename: filename.clone(),
                mime_type: part.ctype.mimetype.clone(),
                inline_data: Some(part.get_body_raw().map_err(|_| invalid_mime())?),
                provider_attachment_id: None,
            });
        }
        if is_attachment {
            let decoded = part.get_body_raw().map_err(|_| invalid_mime())?;
            decoded_size = decoded_size
                .checked_add(decoded.len())
                .ok_or_else(invalid_mime)?;
            if limits.is_some_and(|limits| decoded_size > limits.max_decoded_attachment_bytes) {
                return Err(invalid_mime());
            }
            let size = i64::try_from(decoded.len()).map_err(|_| invalid_mime())?;
            if retain_attachment_bytes {
                attachment_bytes.push((path.clone(), decoded));
            }
            attachments.push(Attachment {
                db_id: rox_uuid::generate_uuid_v7(),
                provider_id: Some(path.clone()),
                data_url: None,
                reference_url: None,
                filename,
                mime_type: Some(part.ctype.mimetype.clone()),
                size_bytes: Some(size),
                content_id,
                sfs_id: None,
            });
            // An attached message's text and invitations belong to that message.
            if part.ctype.mimetype.eq_ignore_ascii_case("message/rfc822") {
                continue;
            }
        } else if part.ctype.mimetype.eq_ignore_ascii_case("text/plain") && text.is_none() {
            text = Some(part.get_body().map_err(|_| invalid_mime())?);
        } else if part.ctype.mimetype.eq_ignore_ascii_case("text/html") && html.is_none() {
            html = Some(email_utils::sanitize_email_html(
                &part.get_body().map_err(|_| invalid_mime())?,
            ));
        }
        for (index, child) in part.subparts.iter().enumerate().rev() {
            stack.push((
                child,
                if path == "0" {
                    (index + 1).to_string()
                } else {
                    format!("{path}.{}", index + 1)
                },
                depth + 1,
            ));
        }
    }
    let header = |name| mail.headers.get_first_value(name);
    let sent_at = header("Date")
        .and_then(|date| mailparse::dateparse(&date).ok())
        .and_then(|seconds| Utc.timestamp_opt(seconds, 0).single());
    let now = Utc::now();
    let headers = mail
        .headers
        .iter()
        .map(|header| serde_json::json!({"name":header.get_key(),"value":header.get_value()}))
        .collect::<Vec<_>>();
    Ok(ParsedMime {
        content: MessageWithCalendarParts {
            message: Message {
                db_id: rox_uuid::generate_uuid_v7(),
                provider_id: Some(source.id.to_owned()),
                thread_db_id: rox_uuid::generate_uuid_v7(),
                provider_thread_id: Some(source.thread_id.to_owned()),
                replying_to_id: None,
                global_id: header("Message-ID"),
                link_id: link,
                subject: header("Subject"),
                snippet: text.as_ref().map(|body| body.chars().take(300).collect()),
                provider_history_id: None,
                internal_date_ts: Some(source.received_at),
                sent_at: sent_at.or(Some(source.received_at)),
                size_estimate: Some(i64::try_from(bytes.len()).map_err(|_| invalid_mime())?),
                is_read: source.is_read,
                is_starred: source.is_starred,
                is_sent: source.is_sent,
                is_draft: source.is_draft,
                scheduled_send_time: None,
                has_attachments: !attachments.is_empty(),
                from: addresses(&mail, "From").into_iter().next(),
                to: addresses(&mail, "To"),
                cc: addresses(&mail, "Cc"),
                bcc: addresses(&mail, "Bcc"),
                labels: Vec::new(),
                body_text: text,
                body_html_sanitized: html,
                body_rox: None,
                attachments,
                attachments_draft: Vec::new(),
                attachments_forwarded: Vec::new(),
                headers_json: Some(serde_json::Value::Array(headers)),
                created_at: now,
                updated_at: now,
            },
            calendar_parts,
        },
        attachment_bytes,
    })
}

fn addresses(mail: &ParsedMail<'_>, name: &str) -> Vec<ContactInfo> {
    let Some(value) = mail.headers.get_first_value(name) else {
        return Vec::new();
    };
    let Ok(parsed) = mailparse::addrparse(&value) else {
        return Vec::new();
    };
    parsed
        .iter()
        .flat_map(|address| match address {
            MailAddr::Single(address) => vec![address],
            MailAddr::Group(group) => group.addrs.iter().collect(),
        })
        .map(|address| ContactInfo {
            email: address.addr.clone(),
            name: address.display_name.clone(),
            photo_url: None,
        })
        .collect()
}

fn invalid_mime() -> EmailApiError {
    EmailApiError::Permanent {
        message: "Message MIME is invalid or exceeds parsing limits".into(),
    }
}
