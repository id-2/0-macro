//! Attachment downloads. The bytes go to `external_chat_media_blob`, from
//! where DSS imports them like every external chat's.

use super::*;
use external_chat_outbound::{pg::fail_attachment_in, signals::MEDIA_READY};
use messenger_bot_core::ports::ClaimedDownload;
use sha2::{Digest as _, Sha256};

/// Attempts before an attachment is shown as unavailable.
const MAX_ATTEMPTS: i32 = 5;
/// Downloads of one account in flight, so that a slow server leaves room for
/// the others.
const ACCOUNT_DOWNLOADS: i64 = 2;

fn column(value: Option<u32>) -> Option<i32> {
    value
        .filter(|value| *value > 0)
        .and_then(|value| i32::try_from(value).ok())
}

impl PgBotRepository {
    pub(super) async fn lease_downloads(
        &self,
        providers: &[String],
        limit: i64,
    ) -> ExternalChatResult<Vec<ClaimedDownload>> {
        let rows = sqlx::query!(
            r#"WITH busy AS MATERIALIZED (SELECT bc.account_id FROM external_chat_attachment b
                JOIN messenger_bot_chat bc ON bc.chat_id = b.chat_id
                WHERE b.account_id IS NULL AND b.state = 'pending' AND b.claimed_until >= now()
                GROUP BY bc.account_id HAVING count(*) >= $3),
            picked AS MATERIALIZED (SELECT w.chat_id, w.person_id, w.source_id, w.ordinal FROM external_chat_attachment w
                JOIN messenger_bot_chat wc ON wc.chat_id = w.chat_id
                JOIN messenger_bot_account wa ON wa.id = wc.account_id
                WHERE w.account_id IS NULL AND w.state = 'pending' AND w.retry_at <= now()
                  AND (w.claimed_until IS NULL OR w.claimed_until < now())
                  AND wa.state = 'connected' AND wa.provider = ANY($1)
                  AND NOT EXISTS (SELECT 1 FROM busy WHERE busy.account_id = wa.id)
                ORDER BY w.retry_at LIMIT $2 FOR UPDATE OF w SKIP LOCKED)
            UPDATE external_chat_attachment t SET claimed_until = now() + interval '5 minutes'
            FROM picked p, messenger_bot_chat c JOIN messenger_bot_account a ON a.id = c.account_id
            WHERE t.chat_id = p.chat_id AND t.person_id = p.person_id AND t.source_id = p.source_id AND t.ordinal = p.ordinal
              AND c.chat_id = t.chat_id AND a.state = 'connected'
            RETURNING t.chat_id, t.person_id, t.source_id, t.ordinal, t.locator AS "locator!", t.mime AS "mime!",
                a.id AS account_id, a.provider, a.base_url, a.bot_id, a.token_ciphertext AS "token_ciphertext!",
                a.encryption_version AS "encryption_version!", a.kms_key_id AS "kms_key_id!", a.generation"#,
            providers,
            // A claim sees none of its own downloads, so it is kept small too.
            limit.min(ACCOUNT_DOWNLOADS),
            ACCOUNT_DOWNLOADS
        )
        .fetch_all(&self.pool)
        .await
        .map_err(failure)?;
        rows.into_iter()
            .map(|row| {
                Ok(ClaimedDownload {
                    attachment: AttachmentRef {
                        chat_id: row.chat_id,
                        person_id: row.person_id,
                        source_id: row.source_id,
                        ordinal: row.ordinal,
                    },
                    account: work_account(WorkRow {
                        account_id: row.account_id,
                        provider: row.provider,
                        base_url: row.base_url,
                        bot_id: row.bot_id,
                        token_ciphertext: row.token_ciphertext,
                        encryption_version: row.encryption_version,
                        kms_key_id: row.kms_key_id,
                        generation: row.generation,
                    })?,
                    locator: String::from_utf8(row.locator)
                        .map_err(|_| corrupt("a file reference is not text"))?,
                    mime: row.mime,
                })
            })
            .collect()
    }

    pub(super) async fn keep_download(
        &self,
        download: &ClaimedDownload,
        mime: &str,
        shape: MediaShape,
        bytes: &[u8],
    ) -> ExternalChatResult<()> {
        let attachment = &download.attachment;
        let digest: [u8; 32] = Sha256::digest(bytes).into();
        let mut tx = self.pool.begin().await.map_err(failure)?;
        lock_chat_in(&mut tx, attachment.chat_id).await?;
        // Deleted, failed or already stored attachments are never rewritten.
        let Some(blob) = sqlx::query_scalar!(
            r#"UPDATE external_chat_attachment SET state = 'downloaded', claimed_until = NULL, locator = NULL, attempts = 0,
                retry_at = now(), sha256 = $5, size = $6, width = COALESCE(width, $7), height = COALESCE(height, $8),
                duration_seconds = COALESCE(duration_seconds, $9), mime = $10
            WHERE chat_id = $1 AND person_id = $2 AND source_id = $3 AND ordinal = $4 AND state = 'pending'
            RETURNING blob_id"#,
            attachment.chat_id,
            attachment.person_id,
            attachment.source_id,
            attachment.ordinal,
            &digest[..],
            i64::try_from(bytes.len()).unwrap_or(i64::MAX),
            column(shape.width),
            column(shape.height),
            shape
                .duration_seconds
                .and_then(|value| i32::try_from(value).ok()),
            mime
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(failure)?
        else {
            return Ok(());
        };
        sqlx::query!(
            r#"INSERT INTO external_chat_media_blob (id, chat_id, user_id, mime, filename, sha256, bytes)
            SELECT a.blob_id, a.chat_id, e.user_id, a.mime, a.filename, a.sha256, $2
            FROM external_chat_attachment a JOIN external_chat e ON e.id = a.chat_id WHERE a.blob_id = $1
            ON CONFLICT (id) DO NOTHING"#,
            blob,
            bytes
        )
        .execute(&mut *tx)
        .await
        .map_err(failure)?;
        notify(&mut tx, MEDIA_READY, blob).await?;
        tx.commit().await.map_err(failure)
    }

    pub(super) async fn retry_download(
        &self,
        download: &ClaimedDownload,
        permanent: bool,
    ) -> ExternalChatResult<()> {
        let attachment = &download.attachment;
        let mut tx = self.pool.begin().await.map_err(failure)?;
        lock_chat_in(&mut tx, attachment.chat_id).await?;
        let attempts = sqlx::query_scalar!(
            r#"UPDATE external_chat_attachment SET attempts = attempts + 1, claimed_until = NULL,
                retry_at = now() + LEAST(interval '30 seconds' * power(2, attempts), interval '1 hour')
            WHERE chat_id = $1 AND person_id = $2 AND source_id = $3 AND ordinal = $4 AND state = 'pending'
            RETURNING attempts"#,
            attachment.chat_id,
            attachment.person_id,
            attachment.source_id,
            attachment.ordinal
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(failure)?;
        if attempts.is_some_and(|attempts| permanent || attempts >= MAX_ATTEMPTS) {
            fail_attachment_in(&mut tx, attachment).await?;
        }
        tx.commit().await.map_err(failure)
    }
}
