//! People's emails and documents, for reads an approved request opened.
use agent_object_access_core::{
    contents::{ObjectContents, ObjectMetadata},
    models::{ObjectKind, ObjectRef},
    ports::AccessError,
};
use async_trait::async_trait;
use email_utils::{body_parsed::compute_body_parsed, body_replyless::compute_body_replyless};
use rox_user_id::user_id::RoxUserIdStr;
use sqlx::PgPool;
use uuid::Uuid;

use crate::database_error;

/// Current text of Markdown documents, which live in collaborative storage.
pub trait LiveMarkdown: Send + Sync + 'static {
    /// The document as Markdown, recent edits included.
    fn markdown(
        &self,
        document_id: &str,
    ) -> impl Future<Output = Result<String, AccessError>> + Send;
}

/// Emails and documents in RoxDB, with Markdown from `live`.
pub struct PgObjectContents<L> {
    /// Where they are stored.
    pub pool: PgPool,
    /// Where Markdown is current.
    pub live: L,
}

/// Object ids are text the agent sent; one that is no UUID names no message.
fn message_id(object: &ObjectRef) -> Option<Uuid> {
    Uuid::parse_str(&object.id).ok()
}

impl<L: LiveMarkdown> PgObjectContents<L> {
    async fn document_text(
        &self,
        owner: &RoxUserIdStr<'_>,
        document_id: &str,
    ) -> Result<Option<String>, AccessError> {
        // A task is stored as a document but is another kind of object.
        let found = sqlx::query!(
            r#"
            SELECT document."fileType" AS file_type,
                   (
                       SELECT extracted.content FROM "DocumentText" extracted
                       WHERE extracted."documentId" = document.id
                       LIMIT 1
                   ) AS "extracted?"
            FROM "Document" document
            WHERE document.id = $1 AND document.owner = $2 AND document."deletedAt" IS NULL
              AND NOT EXISTS (
                  SELECT 1 FROM document_sub_type
                  WHERE document_sub_type.document_id = document.id
                    AND document_sub_type.sub_type = 'task'
              )
            "#,
            document_id,
            owner.as_ref(),
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(database_error)?;
        let Some(found) = found else {
            return Ok(None);
        };
        match found.file_type.as_deref() {
            Some("md") => self.live.markdown(document_id).await.map(Some),
            Some("pdf" | "docx") => found.extracted.ok_or(AccessError::NoText).map(Some),
            _ => Err(AccessError::NoText),
        }
    }

    async fn message_text(
        &self,
        owner: &RoxUserIdStr<'_>,
        message: Uuid,
    ) -> Result<Option<String>, AccessError> {
        let found = sqlx::query!(
            r#"
            SELECT message.subject, message.body_text, message.body_html_sanitized
            FROM email_messages message
            JOIN email_links link ON link.id = message.link_id
            WHERE message.id = $1 AND link.rox_id = $2
            "#,
            message,
            owner.as_ref(),
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(database_error)?;
        let Some(found) = found else {
            return Ok(None);
        };
        // Quoted replies are other messages, which this one does not open.
        let reply = compute_body_replyless(
            found.subject.as_deref(),
            found.body_html_sanitized.as_deref(),
            found.body_text.as_deref(),
        );
        compute_body_parsed(found.body_html_sanitized.is_some(), &reply)
            .ok_or(AccessError::NoText)
            .map(Some)
    }
}

#[async_trait]
impl<L: LiveMarkdown> ObjectContents for PgObjectContents<L> {
    #[tracing::instrument(name = "agent_object_access.metadata", skip_all, err, fields(object_kind = object.kind.as_str()))]
    async fn metadata(
        &self,
        owner: &RoxUserIdStr<'_>,
        object: &ObjectRef,
    ) -> Result<Option<ObjectMetadata>, AccessError> {
        match object.kind {
            ObjectKind::Document => sqlx::query_scalar!(
                r#"
                SELECT document."updatedAt" AS "updated_at!"
                FROM "Document" document
                WHERE document.id = $1 AND document.owner = $2 AND document."deletedAt" IS NULL
                  AND NOT EXISTS (
                      SELECT 1 FROM document_sub_type
                      WHERE document_sub_type.document_id = document.id
                        AND document_sub_type.sub_type = 'task'
                  )
                "#,
                object.id,
                owner.as_ref(),
            )
            .fetch_optional(&self.pool)
            .await
            .map(|found| {
                found.map(|updated_at| ObjectMetadata {
                    updated_at: Some(updated_at.and_utc()),
                    ..ObjectMetadata::default()
                })
            }),
            ObjectKind::EmailMessage => {
                let Some(message) = message_id(object) else {
                    return Ok(None);
                };
                sqlx::query!(
                    r#"
                    SELECT message.internal_date_ts AS date,
                           message.has_attachments,
                           ARRAY(
                               SELECT label.name::text
                               FROM email_message_labels labelled
                               JOIN email_labels label ON label.id = labelled.label_id
                               WHERE labelled.message_id = message.id
                               ORDER BY label.name
                           ) AS "labels!"
                    FROM email_messages message
                    JOIN email_links link ON link.id = message.link_id
                    WHERE message.id = $1 AND link.rox_id = $2
                    "#,
                    message,
                    owner.as_ref(),
                )
                .fetch_optional(&self.pool)
                .await
                .map(|found| {
                    found.map(|message| ObjectMetadata {
                        date: message.date,
                        labels: Some(message.labels),
                        has_attachments: Some(message.has_attachments),
                        ..ObjectMetadata::default()
                    })
                })
            }
        }
        .map_err(database_error)
    }

    #[tracing::instrument(name = "agent_object_access.text", skip_all, fields(object_kind = object.kind.as_str()))]
    async fn text(
        &self,
        owner: &RoxUserIdStr<'_>,
        object: &ObjectRef,
    ) -> Result<Option<String>, AccessError> {
        match (object.kind, message_id(object)) {
            (ObjectKind::Document, _) => self.document_text(owner, &object.id).await,
            (ObjectKind::EmailMessage, Some(message)) => self.message_text(owner, message).await,
            (ObjectKind::EmailMessage, None) => Ok(None),
        }
    }

    /// An attachment has text once it was saved as a document whose text was
    /// extracted.
    #[tracing::instrument(name = "agent_object_access.attachment_text", skip_all)]
    async fn attachment_text(
        &self,
        owner: &RoxUserIdStr<'_>,
        message: &ObjectRef,
        attachment: &str,
    ) -> Result<Option<String>, AccessError> {
        let (Some(message), Ok(attachment)) = (message_id(message), Uuid::parse_str(attachment))
        else {
            return Ok(None);
        };
        let found = sqlx::query!(
            r#"
            SELECT (
                SELECT saved.document_id FROM document_email saved
                JOIN "Document" document ON document.id = saved.document_id
                WHERE saved.email_attachment_id = attachment.id
                  AND document.owner = link.rox_id
                  AND document."deletedAt" IS NULL
                ORDER BY saved.document_id
                LIMIT 1
            ) AS "document_id?"
            FROM email_attachments attachment
            JOIN email_messages message ON message.id = attachment.message_id
            JOIN email_links link ON link.id = message.link_id
            WHERE attachment.id = $1 AND message.id = $2 AND link.rox_id = $3
            "#,
            attachment,
            message,
            owner.as_ref(),
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(database_error)?;
        match found.map(|found| found.document_id) {
            None => Ok(None),
            Some(None) => Err(AccessError::NoText),
            Some(Some(document)) => self
                .document_text(owner, &document)
                .await?
                .ok_or(AccessError::NoText)
                .map(Some),
        }
    }
}
