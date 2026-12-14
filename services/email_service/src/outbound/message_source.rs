//! Provider downloads of a message's original RFC 822 source.
use super::email_api::GmailApi;
use email_api_client_core::{
    models::{EmailApiError, MailboxAccess, ProviderId},
    ports::{
        MailboxContentReader, MailboxTokenSource, ProviderRateLimiter, ScopedMailboxRepository,
    },
    service::mailbox::MailboxApiService,
};
use email_types::service::link::UserProvider;
use {
    email_core::draft_attachments::AttachmentError, email_core::message_source::MessageSourceBytes,
    email_core::message_source::MessageSourceRecord,
};

pub struct ProviderMessageSource<R, T, L> {
    pub s3: s3_client::S3,
    pub bucket: String,
    pub gmail: GmailApi,
    pub imap: super::email_api::imap::ImapMailboxGateway,
    pub outlook: MailboxApiService<R, T, L>,
}
impl<R, T, L> MessageSourceBytes for ProviderMessageSource<R, T, L>
where
    R: MailboxContentReader + ScopedMailboxRepository,
    T: MailboxTokenSource,
    L: ProviderRateLimiter,
{
    async fn bytes(&self, record: &MessageSourceRecord) -> Result<Vec<u8>, AttachmentError> {
        if let Some(blob) = &record.blob {
            let bytes = self
                .s3
                .get(&self.bucket, &blob.key)
                .await
                .map_err(|_| AttachmentError::Infrastructure)?;
            return verified_source(bytes, blob);
        }
        match record.link.provider {
            UserProvider::Gmail => self
                .gmail
                .get_raw_message(record.link.id, &record.message_provider_id)
                .await
                .map_err(provider_error),
            UserProvider::Imap => self
                .imap
                .mime(record.mailbox, &record.message_provider_id)
                .await
                .map_err(provider_error),
            UserProvider::Outlook => {
                let message = ProviderId::new(record.message_provider_id.clone())
                    .map_err(|_| AttachmentError::NotFound)?;
                self.outlook
                    .mime(
                        MailboxAccess {
                            link_id: record.mailbox.link_id,
                            sync_generation: record.mailbox.sync_generation,
                            grant_generation: record.mailbox.grant_generation,
                        },
                        &message,
                    )
                    .await
                    .map_err(provider_error)
            }
            UserProvider::Rox => {
                let key = format!("rox-eml/{}/{}.eml", record.link.id, record.message_id);
                self.s3.get(&self.bucket, &key).await.map_err(|error| {
                    let is_missing = error.chain().any(|cause| {
                        cause
                            .downcast_ref::<aws_sdk_s3::operation::get_object::GetObjectError>()
                            .is_some_and(|e| e.is_no_such_key())
                    });
                    if is_missing {
                        AttachmentError::NotFound
                    } else {
                        AttachmentError::Infrastructure
                    }
                })
            }
        }
    }
}

fn verified_source(
    bytes: Vec<u8>,
    blob: &email_core::message_source::StoredMessageSource,
) -> Result<Vec<u8>, AttachmentError> {
    use sha2::{Digest, Sha256};

    if i64::try_from(bytes.len()).ok() != Some(blob.size)
        || format!("{:x}", Sha256::digest(&bytes)) != blob.sha256
    {
        return Err(AttachmentError::Infrastructure);
    }
    Ok(bytes)
}
fn provider_error(error: EmailApiError) -> AttachmentError {
    match error {
        EmailApiError::NotFound => AttachmentError::NotFound,
        EmailApiError::AuthRequired => AttachmentError::Reauthorization,
        EmailApiError::Forbidden => AttachmentError::Forbidden,
        EmailApiError::RateLimited { retry_after, .. } => {
            AttachmentError::RateLimited { retry_after }
        }
        EmailApiError::ContentTooLarge => AttachmentError::ContentTooLarge,
        EmailApiError::Conflict
        | EmailApiError::OutdatedCursor
        | EmailApiError::Transient { .. }
        | EmailApiError::CredentialsUnavailable { .. }
        | EmailApiError::Permanent { .. }
        | EmailApiError::SendRejected { .. } => AttachmentError::Infrastructure,
    }
}

#[cfg(test)]
mod test;
