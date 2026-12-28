//! The send outbox. A claim is committed as `sending` before the messenger is
//! called: a claim without an outcome becomes `unknown` and is never sent
//! again.

use super::*;
use chrono::{DateTime, Utc};
use events::{Author, NewMessage, delete_message_in, edit_message_in, insert_message_in};
use external_chat_core::ports::{MutationTarget, SendIntent, StoredSend};
use external_chat_outbound::signals::{MEDIA_READY, trace_context};
use messenger_bot_core::{
    bot::SentMessage,
    models::person_id,
    ports::{ClaimedSend, OutgoingContent, SendOutcome},
    signals::WORK,
};
use rox_user_id::user_id::RoxUserIdStr;

/// Intents not attempted for this long are not sent any more.
const EXPIRY_SECONDS: f64 = 600.0;
/// Sends of one account in flight before it waits for them.
const ACCOUNT_SENDS: i64 = 2;
/// Longer than any request to a messenger, uploads included.
const CLAIM_SECONDS: f64 = 300.0;

struct SendRow {
    id: Uuid,
    user_id: String,
    chat_id: Uuid,
    payload: serde_json::Value,
    state: String,
    message_id: Option<Uuid>,
    error_code: Option<String>,
    created_at: DateTime<Utc>,
}

fn state(value: &str) -> ExternalChatResult<DeliveryState> {
    DeliveryState::parse(value).ok_or_else(|| corrupt(format_args!("send state {value:?}")))
}

fn progress(row: SendRow) -> ExternalChatResult<SendProgress> {
    Ok(SendProgress {
        id: row.id,
        user_id: row.user_id,
        chat_id: row.chat_id,
        payload: decode(row.payload)?,
        state: state(&row.state)?,
        message_id: row.message_id,
        error_code: row.error_code,
        created_at: row.created_at,
    })
}

fn digest(bytes: Vec<u8>) -> ExternalChatResult<[u8; 32]> {
    bytes
        .try_into()
        .map_err(|_| corrupt("sha256 is not 32 bytes"))
}

/// The messenger's id of a stored message that is not deleted.
async fn source_in(
    tx: &mut Transaction<'_, Postgres>,
    chat: Uuid,
    message: Uuid,
) -> ExternalChatResult<Option<String>> {
    sqlx::query_scalar!(
        "SELECT source_id FROM external_chat_message WHERE id = $2 AND chat_id = $1 AND deleted_at IS NULL",
        chat,
        message
    )
    .fetch_optional(&mut **tx)
    .await
    .map_err(failure)
}

/// What to send; `None` when the file or the message it needs is gone.
async fn content_in(
    tx: &mut Transaction<'_, Postgres>,
    chat: Uuid,
    request: SendReply,
) -> ExternalChatResult<Option<OutgoingContent>> {
    // A message deleted meanwhile is no longer quoted; the text still goes.
    let reply_to = match request.reply_to {
        Some(message) => source_in(tx, chat, message).await?,
        None => None,
    };
    Ok(match request.message {
        ReplyContent::Text { text, .. } => Some(OutgoingContent::Text { text, reply_to }),
        ReplyContent::Media { upload_id, caption } => sqlx::query!(
            "SELECT mime, filename FROM external_chat_media_blob WHERE id = $1 AND chat_id = $2",
            upload_id,
            chat
        )
        .fetch_optional(&mut **tx)
        .await
        .map_err(failure)?
        .and_then(|blob| {
            Some(OutgoingContent::File {
                blob: upload_id,
                kind: MediaKind::of(&blob.mime)?,
                mime: blob.mime,
                filename: blob.filename,
                caption,
                reply_to,
            })
        }),
        ReplyContent::Mutation {
            message_id,
            operation,
            text,
        } => {
            let source = source_in(tx, chat, message_id).await?;
            source.and_then(|source_id| match operation {
                Mutation::Edit => Some(OutgoingContent::Edit {
                    source_id,
                    text: text.unwrap_or_default(),
                }),
                Mutation::Delete => Some(OutgoingContent::Delete { source_id }),
                Mutation::Reaction => None,
            })
        }
    })
}

impl PgBotRepository {
    pub(super) async fn load_target(
        &self,
        chat: &ChatRef,
        message: Uuid,
    ) -> ExternalChatResult<Option<MutationTarget>> {
        let row = sqlx::query!(
            r#"SELECT m.source_at, m.deleted_at, m.person_id, a.bot_id AS "bot_id?"
            FROM external_chat_message m
            LEFT JOIN messenger_bot_chat c ON c.chat_id = m.chat_id
            LEFT JOIN messenger_bot_account a ON a.id = c.account_id
            WHERE m.id = $2 AND m.chat_id = $1"#,
            chat.id,
            message
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(failure)?;
        Ok(row.map(|row| MutationTarget {
            source_at: row.source_at,
            sent_by: row
                .bot_id
                .filter(|bot| person_id(chat.id, bot) == row.person_id)
                .into_iter()
                .collect(),
            deleted: row.deleted_at.is_some(),
        }))
    }

    pub(super) async fn load_stored_send(
        &self,
        chat: Uuid,
        user: &RoxUserIdStr<'_>,
        key: Uuid,
    ) -> ExternalChatResult<Option<StoredSend>> {
        let row = sqlx::query!(
            r#"SELECT id, user_id, chat_id, payload, state, message_id, error_code, created_at, request_sha256
            FROM messenger_bot_send WHERE chat_id = $1 AND user_id = $2 AND idempotency_key = $3"#,
            chat,
            user.as_ref(),
            key
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(failure)?;
        let Some(row) = row else { return Ok(None) };
        Ok(Some(StoredSend {
            request_sha256: digest(row.request_sha256)?,
            progress: progress(SendRow {
                id: row.id,
                user_id: row.user_id,
                chat_id: row.chat_id,
                payload: row.payload,
                state: row.state,
                message_id: row.message_id,
                error_code: row.error_code,
                created_at: row.created_at,
            })?,
        }))
    }

    pub(super) async fn record_send(
        &self,
        intent: SendIntent<'_>,
    ) -> ExternalChatResult<SendProgress> {
        let SendIntent {
            user,
            account,
            chat,
            request,
            digest: request_digest,
        } = intent;
        let user = user.as_ref();
        let payload = serde_json::to_value(request).map_err(failure)?;
        let mut tx = self.pool.begin().await.map_err(failure)?;
        sqlx::query_scalar!(
            r#"SELECT id FROM messenger_bot_account WHERE id = $1 AND user_id = $2 AND generation = $3 AND state = 'connected'
            FOR SHARE"#,
            account.id,
            user,
            account.generation
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(failure)?
        .ok_or(ExternalChatError::Forbidden)?;
        // Serializes replays and the sequence.
        lock_chat_in(&mut tx, chat.id).await?;
        let replayed = sqlx::query!(
            r#"SELECT id, user_id, chat_id, payload, state, message_id, error_code, created_at, request_sha256
            FROM messenger_bot_send WHERE chat_id = $1 AND user_id = $2 AND idempotency_key = $3"#,
            chat.id,
            user,
            request.idempotency_key
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(failure)?;
        if let Some(row) = replayed {
            if digest(row.request_sha256)? != request_digest {
                return Err(ExternalChatError::Conflict.into());
            }
            return progress(SendRow {
                id: row.id,
                user_id: row.user_id,
                chat_id: row.chat_id,
                payload: row.payload,
                state: row.state,
                message_id: row.message_id,
                error_code: row.error_code,
                created_at: row.created_at,
            });
        }
        let sequence = sqlx::query_scalar!(
            r#"UPDATE external_chat e SET next_sequence = next_sequence + 1
            WHERE e.id = $1 AND e.state = 'active' AND e.user_id = $3
              AND EXISTS (SELECT 1 FROM messenger_bot_chat c
                WHERE c.chat_id = e.id AND c.account_id = $2 AND c.member AND c.can_post)
            RETURNING next_sequence"#,
            chat.id,
            account.id,
            user
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(failure)?
        .ok_or(ExternalChatError::Forbidden)?;
        let row = sqlx::query_as!(
            SendRow,
            r#"INSERT INTO messenger_bot_send (id, account_id, chat_id, user_id, idempotency_key, request_sha256, payload, generation,
                chat_sequence, traceparent)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
            RETURNING id, user_id, chat_id, payload, state, message_id, error_code, created_at"#,
            Uuid::now_v7(),
            account.id,
            chat.id,
            user,
            request.idempotency_key,
            &request_digest[..],
            payload,
            account.generation,
            sequence,
            trace_context::current()
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(failure)?;
        notify(&mut tx, WORK, chat.id).await?;
        chat_changed(&mut tx, chat.id).await?;
        tx.commit().await.map_err(failure)?;
        progress(row)
    }

    pub(super) async fn load_open_sends(
        &self,
        chat: Uuid,
        user: &RoxUserIdStr<'_>,
    ) -> ExternalChatResult<Vec<SendProgress>> {
        sqlx::query_as!(
            SendRow,
            r#"SELECT id, user_id, chat_id, payload, state, message_id, error_code, created_at FROM messenger_bot_send
            WHERE chat_id = $1 AND user_id = $2 AND state <> 'accepted' AND created_at > now() - interval '7 days'
            ORDER BY chat_sequence DESC LIMIT 50"#,
            chat,
            user.as_ref()
        )
        .fetch_all(&self.pool)
        .await
        .map_err(failure)?
        .into_iter()
        .map(progress)
        .collect()
    }

    pub(super) async fn load_sends(
        &self,
        chat: Uuid,
        user: &RoxUserIdStr<'_>,
        ids: &[Uuid],
    ) -> ExternalChatResult<Vec<SendProgress>> {
        sqlx::query_as!(
            SendRow,
            r#"SELECT id, user_id, chat_id, payload, state, message_id, error_code, created_at FROM messenger_bot_send
            WHERE chat_id = $1 AND user_id = $2 AND id IN (
                SELECT id FROM messenger_bot_send WHERE id = ANY($3)
                UNION SELECT id FROM messenger_bot_send WHERE message_id = ANY($3) AND user_id = $2)
            ORDER BY created_at LIMIT 100"#,
            chat,
            user.as_ref(),
            ids
        )
        .fetch_all(&self.pool)
        .await
        .map_err(failure)?
        .into_iter()
        .map(progress)
        .collect()
    }

    pub(super) async fn load_deliveries(
        &self,
        chat: Uuid,
        viewer: &str,
        messages: &[Uuid],
    ) -> ExternalChatResult<Vec<(Uuid, DeliveryState)>> {
        sqlx::query!(
            r#"SELECT DISTINCT ON (message_id) message_id AS "message_id!", state FROM messenger_bot_send
            WHERE message_id = ANY($3) AND user_id = $2 AND chat_id = $1
            ORDER BY message_id, created_at DESC"#,
            chat,
            viewer,
            messages
        )
        .fetch_all(&self.pool)
        .await
        .map_err(failure)?
        .into_iter()
        .map(|row| Ok((row.message_id, state(&row.state)?)))
        .collect()
    }

    pub(super) async fn lease_sends(
        &self,
        providers: &[String],
        limit: i64,
    ) -> ExternalChatResult<Vec<ClaimedSend>> {
        let mut tx = self.pool.begin().await.map_err(failure)?;
        let mut changed = sqlx::query_scalar!(
            r#"UPDATE messenger_bot_send SET state = 'failed', error_code = 'send_expired', updated_at = now()
            WHERE id IN (SELECT id FROM messenger_bot_send
                WHERE state = 'pending' AND created_at <= now() - make_interval(secs => $1) FOR UPDATE SKIP LOCKED)
            RETURNING chat_id"#,
            EXPIRY_SECONDS
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(failure)?;
        changed.extend(
            sqlx::query_scalar!(
                r#"UPDATE messenger_bot_send SET state = 'unknown', claimed_until = NULL, updated_at = now()
                WHERE id IN (SELECT id FROM messenger_bot_send
                    WHERE state = 'sending' AND claimed_until < now() FOR UPDATE SKIP LOCKED)
                RETURNING chat_id"#
            )
            .fetch_all(&mut *tx)
            .await
            .map_err(failure)?,
        );
        // Only the first open send of a chat: messages arrive in the order
        // they were sent, whichever replica sends them.
        let rows = sqlx::query!(
            r#"WITH busy AS MATERIALIZED (SELECT account_id FROM messenger_bot_send
                WHERE state = 'sending' GROUP BY account_id HAVING count(*) >= $4),
            picked AS MATERIALIZED (SELECT w.id FROM messenger_bot_send w
                JOIN messenger_bot_account wa ON wa.id = w.account_id
                JOIN messenger_bot_chat wc ON wc.account_id = w.account_id AND wc.chat_id = w.chat_id
                WHERE w.state = 'pending' AND w.retry_at <= now()
                  AND wa.state = 'connected' AND wa.generation = w.generation AND wa.provider = ANY($1)
                  AND NOT EXISTS (SELECT 1 FROM messenger_bot_send earlier WHERE earlier.chat_id = w.chat_id
                    AND earlier.state IN ('pending', 'sending') AND earlier.chat_sequence < w.chat_sequence)
                  AND NOT EXISTS (SELECT 1 FROM busy WHERE busy.account_id = w.account_id)
                ORDER BY w.retry_at LIMIT $2 FOR UPDATE OF w SKIP LOCKED)
            UPDATE messenger_bot_send s SET state = 'sending', claimed_until = now() + make_interval(secs => $3), updated_at = now()
            FROM picked, messenger_bot_account a, messenger_bot_chat c
            WHERE s.id = picked.id
              AND a.id = s.account_id AND a.state = 'connected' AND c.account_id = a.id AND c.chat_id = s.chat_id
            RETURNING s.id, s.chat_id, s.payload, s.traceparent, c.remote_id, a.id AS account_id, a.provider, a.base_url, a.bot_id,
                a.token_ciphertext AS "token_ciphertext!", a.encryption_version AS "encryption_version!",
                a.kms_key_id AS "kms_key_id!", a.generation"#,
            providers,
            // A claim sees none of its own sends, so it is kept small too.
            limit.min(ACCOUNT_SENDS),
            CLAIM_SECONDS,
            ACCOUNT_SENDS
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(failure)?;
        let mut claimed = Vec::with_capacity(rows.len());
        for row in rows {
            let Some(content) = content_in(&mut tx, row.chat_id, decode(row.payload)?).await?
            else {
                sqlx::query!(
                    r#"UPDATE messenger_bot_send SET state = 'failed', error_code = 'target_unavailable', claimed_until = NULL,
                        updated_at = now() WHERE id = $1"#,
                    row.id
                )
                .execute(&mut *tx)
                .await
                .map_err(failure)?;
                changed.push(row.chat_id);
                continue;
            };
            claimed.push(ClaimedSend {
                id: row.id,
                chat_id: row.chat_id,
                remote_chat: row.remote_id,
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
                content,
                traceparent: row.traceparent,
            });
        }
        changed.sort();
        changed.dedup();
        for chat in changed {
            chat_changed(&mut tx, chat).await?;
        }
        tx.commit().await.map_err(failure)?;
        Ok(claimed)
    }

    pub(super) async fn load_staged(&self, blob: Uuid) -> ExternalChatResult<Option<Vec<u8>>> {
        sqlx::query_scalar!(
            "SELECT bytes FROM external_chat_media_blob WHERE id = $1",
            blob
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(failure)
    }

    pub(super) async fn record_outcome(
        &self,
        send: &ClaimedSend,
        outcome: &SendOutcome,
    ) -> ExternalChatResult<()> {
        let mut tx = self.pool.begin().await.map_err(failure)?;
        // The account before the chat, as every other writer.
        let gone = match outcome {
            SendOutcome::NotSent { .. } => gone_in(&mut tx, send).await?,
            _ => None,
        };
        lock_chat_in(&mut tx, send.chat_id).await?;
        // `unknown`: the claim ended while the messenger was still answering.
        let Some(user) = sqlx::query_scalar!(
            "SELECT user_id FROM messenger_bot_send WHERE id = $1 AND state IN ('sending', 'unknown') FOR UPDATE",
            send.id
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(failure)?
        else {
            return Ok(());
        };
        let (state, message, code, wait) = match outcome {
            SendOutcome::Accepted(sent) => (
                DeliveryState::Accepted,
                accept_in(&mut tx, send, &user, sent.as_ref()).await?,
                None,
                0.0,
            ),
            SendOutcome::NotSent { after } => match gone {
                None => (DeliveryState::Pending, None, None, after.as_secs_f64()),
                Some(code) => (DeliveryState::Failed, None, Some(code), 0.0),
            },
            SendOutcome::Unknown => (DeliveryState::Unknown, None, None, 0.0),
            SendOutcome::Rejected { code } => (DeliveryState::Failed, None, Some(*code), 0.0),
        };
        sqlx::query!(
            r#"UPDATE messenger_bot_send SET state = $2, message_id = $3, error_code = $4, claimed_until = NULL,
                retry_at = now() + make_interval(secs => $5), updated_at = now() WHERE id = $1"#,
            send.id,
            state.as_str(),
            message,
            code,
            wait
        )
        .execute(&mut *tx)
        .await
        .map_err(failure)?;
        // The chat's next send may go now.
        notify(&mut tx, WORK, send.chat_id).await?;
        chat_changed(&mut tx, send.chat_id).await?;
        tx.commit().await.map_err(failure)
    }
}

/// Why a send that was given back can't wait for another turn: the token it was
/// claimed with is gone, or its chat was detached. Locks the account, so that
/// neither happens before the send is stored.
async fn gone_in(
    tx: &mut Transaction<'_, Postgres>,
    send: &ClaimedSend,
) -> ExternalChatResult<Option<&'static str>> {
    let connected = sqlx::query_scalar!(
        "SELECT id FROM messenger_bot_account WHERE id = $1 AND generation = $2 AND state = 'connected' FOR SHARE",
        send.account.id,
        send.account.generation
    )
    .fetch_optional(&mut **tx)
    .await
    .map_err(failure)?;
    if connected.is_none() {
        return Ok(Some("account_disconnected"));
    }
    let attached = sqlx::query_scalar!(
        "SELECT chat_id FROM messenger_bot_chat WHERE account_id = $1 AND chat_id = $2",
        send.account.id,
        send.chat_id
    )
    .fetch_optional(&mut **tx)
    .await
    .map_err(failure)?;
    Ok(attached.is_none().then_some("chat_detached"))
}

/// Show an accepted send in the chat. Returns the chat's message.
async fn accept_in(
    tx: &mut Transaction<'_, Postgres>,
    send: &ClaimedSend,
    user: &str,
    sent: Option<&SentMessage>,
) -> ExternalChatResult<Option<Uuid>> {
    let (text, reply_to, upload) = match &send.content {
        OutgoingContent::Edit { source_id, text } => {
            return edit_message_in(tx, send.chat_id, source_id, text, Utc::now()).await;
        }
        OutgoingContent::Delete { source_id } => {
            return delete_message_in(tx, send.chat_id, source_id, Utc::now()).await;
        }
        OutgoingContent::Text { text, reply_to } => (text.as_str(), reply_to, None),
        OutgoingContent::File {
            caption,
            reply_to,
            blob,
            ..
        } => (
            caption.as_deref().unwrap_or_default(),
            reply_to,
            Some(*blob),
        ),
    };
    let Some(sent) = sent else {
        return Err(corrupt("an accepted message has no id"));
    };
    let stored = insert_message_in(
        tx,
        &NewMessage {
            chat: send.chat_id,
            author: Author {
                remote: &send.account.bot_id,
                name: None,
                user: Some(user),
            },
            source_id: &sent.source_id,
            origin: "macro",
            sent_at: sent.sent_at,
            text,
            reply_to: reply_to.as_deref(),
            forwarded: false,
        },
    )
    .await?;
    let Some(message) = stored else {
        // The bot's own event was read first.
        return sqlx::query_scalar!(
            r#"UPDATE external_chat_message SET origin = 'macro' WHERE chat_id = $1 AND person_id = $2 AND source_id = $3
            RETURNING id"#,
            send.chat_id,
            person_id(send.chat_id, &send.account.bot_id),
            sent.source_id
        )
        .fetch_optional(&mut **tx)
        .await
        .map_err(failure);
    };
    if let Some(upload) = upload {
        // The staged upload is imported as the attachment's static file.
        sqlx::query!(
            r#"INSERT INTO external_chat_attachment (chat_id, person_id, source_id, ordinal, blob_id, sha256, state, mime, filename,
                size, width, height, duration_seconds)
            SELECT m.chat_id, m.person_id, m.source_id, 0, b.id, b.sha256, 'downloaded', b.mime, b.filename, octet_length(b.bytes),
                b.width, b.height, b.duration_seconds
            FROM external_chat_message m, external_chat_media_blob b WHERE m.id = $1 AND b.id = $2"#,
            message,
            upload
        )
        .execute(&mut **tx)
        .await
        .map_err(failure)?;
        notify(tx, MEDIA_READY, upload).await?;
    }
    Ok(Some(message))
}
