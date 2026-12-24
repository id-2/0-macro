//! Historical archive adapters. No provider gateway or live projection effects.
use super::mime::{self, MimeLimits, MimeSource};
use chrono::{DateTime, Utc};
use email_core::events::{EmailMacroEvent, MessageDeletedMetadata};
use email_core::mail_import::{
    ImportError, ImportObject, ImportParser, ImportRemovals, ImportStorage, ParsedImport,
    models::ImportEntry, rollback::RemovedMessage,
};
use rox_event_broker_core::RoxEventBroker;
use rox_user_id::user_id::RoxUserIdStr;
use uuid::Uuid;

/// Search and live lists copy a message once its owner opens it, so they must
/// hear about every one a rollback deletes.
pub struct ImportRemovalEvents<B>(pub B);
impl<B: RoxEventBroker + Send + Sync + 'static> ImportRemovals for ImportRemovalEvents<B> {
    fn removed(
        &self,
        owner: &RoxUserIdStr<'static>,
        target_link_id: Uuid,
        messages: &[RemovedMessage],
    ) {
        for message in messages {
            crate::pubsub::util::publish_email_event(
                &self.0,
                &EmailMacroEvent::message_deleted(MessageDeletedMetadata {
                    link_id: target_link_id,
                    owner: owner.clone(),
                    message_id: message.message_id,
                    provider_message_id: message.provider_message_id.clone(),
                    thread_id: message.thread_id,
                }),
            );
        }
    }
}

pub struct ImportMimeParser;
impl ImportParser for ImportMimeParser {
    fn parse(
        &self,
        target: Uuid,
        job_id: Uuid,
        entry: &ImportEntry,
        fallback: DateTime<Utc>,
        bytes: &[u8],
    ) -> Result<ParsedImport, ImportError> {
        // Bound the header block and reject arbitrary non-message files before
        // decoding bodies. The shared parser separately bounds parts/depth.
        let headers_end = bytes
            .windows(4)
            .position(|bytes| bytes == b"\r\n\r\n")
            .into_iter()
            .chain(bytes.windows(2).position(|bytes| bytes == b"\n\n"))
            .min();
        if headers_end.is_none_or(|end| end == 0 || end > 256 * 1024) {
            return Err(ImportError::Invalid(
                "a bounded RFC 5322 header block is required",
            ));
        }
        // mailparse builds the multipart tree before our shared traversal can
        // count nodes. Bound possible delimiter lines first, so a small-part
        // payload cannot allocate an unbounded tree. This conservative import
        // limit also rejects bodies containing over 1024 delimiter-like lines.
        if bytes
            .split(|byte| *byte == b'\n')
            .filter(|line| line.starts_with(b"--"))
            .take(1025)
            .count()
            > 1024
        {
            return Err(ImportError::Invalid("too many MIME boundary lines"));
        }
        let identity = format!("import:{job_id}:{}", entry.key);
        let mut parsed = mime::parse(
            target,
            &MimeSource {
                id: &identity,
                thread_id: &identity,
                received_at: entry.received_at.unwrap_or(fallback),
                is_read: entry.is_read,
                is_starred: entry.is_starred,
                // Historical source states do not create active drafts or sent work.
                is_sent: false,
                is_draft: false,
            },
            bytes,
            true,
            Some(MimeLimits {
                max_parts: 1024,
                max_decoded_attachment_bytes: 64 * 1024 * 1024,
            }),
        )
        .map_err(|_| ImportError::Invalid("message MIME is invalid or exceeds parsing limits"))?;
        // EML has no IMAP INTERNALDATE sidecar by default. Retain its Date
        // header as the historical received/sort date; the frozen manifest's
        // fallback is used only when that header is absent or invalid.
        if entry.received_at.is_none() {
            parsed.content.message.internal_date_ts = parsed.content.message.sent_at;
        }
        if parsed.content.message.to.len()
            + parsed.content.message.cc.len()
            + parsed.content.message.bcc.len()
            > 1000
        {
            return Err(ImportError::Invalid("too many message recipients"));
        }
        // Calendar MIME stays in the exact original. No invitation extraction,
        // provider commands, contacts/CRM population or agent events are called.
        Ok(ParsedImport {
            message: parsed.content.message,
            attachments: parsed.attachment_bytes,
        })
    }
}

pub struct S3ImportStorage {
    pub s3: s3_client::S3,
    pub bucket: String,
}
impl ImportStorage for S3ImportStorage {
    async fn put(&self, object: &ImportObject) -> Result<(), ImportError> {
        self.s3
            .put(&self.bucket, &object.reference.key, &object.bytes)
            .await
            .map_err(|_| ImportError::Infrastructure)
    }
}
