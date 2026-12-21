//! IMAP metadata adapted to the shared provider-neutral MIME parser.
use super::models;
use crate::outbound::mime::{self, MimeSource};
use email_api_client_core::models::{EmailApiError, MessageWithCalendarParts};
use uuid::Uuid;

pub(super) fn parse(
    link: Uuid,
    source: &models::Message,
    bytes: &[u8],
) -> Result<MessageWithCalendarParts, EmailApiError> {
    let flags = |value: &str| {
        source
            .flags
            .iter()
            .any(|flag| flag.eq_ignore_ascii_case(value))
    };
    mime::parse(
        link,
        &MimeSource {
            id: source.id.as_str(),
            thread_id: source.thread_id.as_str(),
            received_at: source.received_at,
            is_read: flags("\\Seen"),
            is_starred: flags("\\Flagged"),
            is_sent: source.is_sent,
            is_draft: flags("\\Draft"),
        },
        bytes,
        false,
        None,
    )
    .map(|parsed| parsed.content)
}

#[cfg(test)]
use chrono::Utc;
#[cfg(test)]
mod test;
