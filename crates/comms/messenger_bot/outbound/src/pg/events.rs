//! Leasing accounts and storing what their bots saw. One transaction stores a
//! batch with the cursor after it, under the account's row lock and lease, so
//! an event is neither lost nor applied by a replica that lost the lease.

use super::*;
use chrono::{DateTime, Utc};
use messenger_bot_core::{
    bot::{AddedChat, Batch, BotEvent, BotMessage, RemoteFile, UNKNOWN_MIME},
    models::{external_remote_id, person_id},
    ports::{ClaimedPoll, PollEnd},
};
use std::{collections::HashMap, time::Duration};

/// Chats kept per account that nobody added.
const CHAT_LIST_LIMIT: i64 = 1000;
/// Messenger clocks round to seconds and drift: a message stamped this long
/// before the chat was added is still part of it.
const ADOPTION_SKEW: chrono::Duration = chrono::Duration::seconds(10);
/// Longest text stored, the limit of `external_chat_message.revision_content`.
const BODY_LIMIT: usize = 65_536;
/// Longest id of a chat or a message, the limit of their columns.
const ID_LIMIT: usize = 256;
/// Longest file locator, the limit of `external_chat_attachment.locator`.
const LOCATOR_LIMIT: usize = 8192;
/// A chat that did not change is not written again for this long.
const SEEN_EVERY: chrono::Duration = chrono::Duration::minutes(10);
/// Attachments per message, the limit of `external_chat_attachment.ordinal`.
const FILES_LIMIT: usize = 10;

/// The event as its columns can hold it; `None` when they cannot. One event a
/// messenger made up differently must not hold up everything after it.
fn storable(event: &BotEvent) -> Option<BotEvent> {
    fn id(id: &str) -> bool {
        (1..=ID_LIMIT).contains(&id.len()) && !id.contains('\0')
    }
    // Postgres stores every character but this one.
    fn clean(text: &mut String) {
        if text.contains('\0') {
            text.retain(|character| character != '\0');
        }
    }
    let mut event = event.clone();
    let fits = match &mut event {
        BotEvent::Chat {
            id: chat, title, ..
        } => {
            clean(title);
            id(chat)
        }
        BotEvent::Left { chat } => id(chat),
        BotEvent::Moved { from, to } => id(from) && id(to),
        BotEvent::Message(message) => {
            clean(&mut message.text);
            message.sender.name.iter_mut().for_each(clean);
            message.reply_to = message.reply_to.take().filter(|reply| id(reply));
            for file in &mut message.files {
                clean(&mut file.mime);
                clean(&mut file.filename);
            }
            id(&message.chat) && id(&message.source_id)
        }
        BotEvent::Edited {
            chat,
            source_id,
            text,
            ..
        } => {
            clean(text);
            id(chat) && id(source_id)
        }
        BotEvent::Deleted {
            chat, source_id, ..
        } => id(chat) && id(source_id),
    };
    fits.then_some(event)
}

/// An added chat a batch can write to.
struct Added {
    chat: Uuid,
    adopted_at: DateTime<Utc>,
}

/// Who wrote a message to store.
pub(super) struct Author<'a> {
    /// Id at the messenger.
    pub remote: &'a str,
    /// Name there.
    pub name: Option<&'a str>,
    /// The Macro user who writes as this bot.
    pub user: Option<&'a str>,
}

/// A message to store.
pub(super) struct NewMessage<'a> {
    pub chat: Uuid,
    pub author: Author<'a>,
    pub source_id: &'a str,
    pub origin: &'static str,
    pub sent_at: DateTime<Utc>,
    pub text: &'a str,
    pub reply_to: Option<&'a str>,
    pub forwarded: bool,
}

/// Store a message once; `None` when it is already there. The caller holds
/// the chat's lock.
pub(super) async fn insert_message_in(
    tx: &mut Transaction<'_, Postgres>,
    message: &NewMessage<'_>,
) -> ExternalChatResult<Option<Uuid>> {
    let person = person_id(message.chat, message.author.remote);
    sqlx::query!(
        r#"INSERT INTO external_chat_person (id, chat_id, user_id, display_name) VALUES ($1, $2, $3, $4)
        ON CONFLICT (id) DO UPDATE SET display_name = COALESCE(excluded.display_name, external_chat_person.display_name),
            user_id = COALESCE(excluded.user_id, external_chat_person.user_id)"#,
        person,
        message.chat,
        message.author.user,
        message.author.name.map(|name| clip(name, 512))
    )
    .execute(&mut **tx)
    .await
    .map_err(failure)?;
    let stored = sqlx::query_scalar!(
        r#"INSERT INTO external_chat_message (id, chat_id, person_id, source_id, origin, source_at, body, forwarded, message_id,
            reply_to, effect_revision)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $1,
            (SELECT m.id FROM external_chat_message m WHERE m.chat_id = $2 AND m.source_id = $9 LIMIT 1), 1)
        ON CONFLICT (chat_id, person_id, source_id) DO NOTHING RETURNING id"#,
        Uuid::now_v7(),
        message.chat,
        person,
        message.source_id,
        message.origin,
        message.sent_at,
        clip(message.text, BODY_LIMIT),
        message.forwarded,
        message.reply_to
    )
    .fetch_optional(&mut **tx)
    .await
    .map_err(failure)?;
    if let Some(id) = stored {
        published(tx, message.chat, id).await?;
    }
    Ok(stored)
}

/// Queue the message's notification and refresh open pages.
async fn published(
    tx: &mut Transaction<'_, Postgres>,
    chat: Uuid,
    message: Uuid,
) -> ExternalChatResult<()> {
    notify(tx, external_chat_outbound::signals::CHAT_EFFECTS, message).await?;
    chat_changed(tx, chat).await
}

/// Replace a message's text, unless a later edit or a deletion is stored.
pub(super) async fn edit_message_in(
    tx: &mut Transaction<'_, Postgres>,
    chat: Uuid,
    source_id: &str,
    text: &str,
    at: DateTime<Utc>,
) -> ExternalChatResult<Option<Uuid>> {
    let edited = sqlx::query_scalar!(
        r#"UPDATE external_chat_message SET body = $3, revision_content = $3, content_revision = $4, revised_at = $5,
            effect_revision = effect_revision + 1, notification_retry_at = now()
        WHERE chat_id = $1 AND source_id = $2 AND deleted_at IS NULL AND content_revision <= $4 AND body <> $3
        RETURNING id"#,
        chat,
        source_id,
        clip(text, BODY_LIMIT),
        at.timestamp_millis(),
        at
    )
    .fetch_optional(&mut **tx)
    .await
    .map_err(failure)?;
    if let Some(id) = edited {
        published(tx, chat, id).await?;
    }
    Ok(edited)
}

/// Delete a message's text and files.
pub(super) async fn delete_message_in(
    tx: &mut Transaction<'_, Postgres>,
    chat: Uuid,
    source_id: &str,
    at: DateTime<Utc>,
) -> ExternalChatResult<Option<Uuid>> {
    let deleted = sqlx::query_scalar!(
        r#"UPDATE external_chat_message SET body = '', revision_content = NULL, deleted_at = $3,
            effect_revision = effect_revision + 1, notification_retry_at = now()
        WHERE chat_id = $1 AND source_id = $2 AND deleted_at IS NULL RETURNING id"#,
        chat,
        source_id,
        at
    )
    .fetch_optional(&mut **tx)
    .await
    .map_err(failure)?;
    if let Some(id) = deleted {
        sqlx::query!(
            r#"UPDATE external_chat_attachment a SET state = 'deleted', file_id = NULL, locator = NULL, claimed_until = NULL
            FROM external_chat_message m
            WHERE m.id = $1 AND a.chat_id = m.chat_id AND a.person_id = m.person_id AND a.source_id = m.source_id"#,
            id
        )
        .execute(&mut **tx)
        .await
        .map_err(failure)?;
        published(tx, chat, id).await?;
    }
    Ok(deleted)
}

/// A pixel size or length as its column stores it.
fn column(value: Option<u32>) -> Option<i32> {
    value
        .filter(|value| *value > 0)
        .and_then(|value| i32::try_from(value).ok())
}

async fn reserve_file_in(
    tx: &mut Transaction<'_, Postgres>,
    message: Uuid,
    ordinal: i16,
    file: &RemoteFile,
) -> ExternalChatResult<()> {
    let importable = file.mime == UNKNOWN_MIME || MediaKind::of(&file.mime).is_some();
    let usable = importable
        && file.size <= MEDIA_LIMIT_BYTES as u64
        && (1..=LOCATOR_LIMIT).contains(&file.locator.len());
    let filename = match clip(file.filename.trim(), 512) {
        "" => "file",
        filename => filename,
    };
    // The hash is known once the file is downloaded.
    sqlx::query!(
        r#"INSERT INTO external_chat_attachment (chat_id, person_id, source_id, ordinal, blob_id, sha256, state, locator, mime,
            filename, size, width, height, duration_seconds, presentation)
        SELECT m.chat_id, m.person_id, m.source_id, $2, $3, decode(repeat('00', 32), 'hex'), $4, $5, $6, $7, $8, $9, $10, $11, $12
        FROM external_chat_message m WHERE m.id = $1"#,
        message,
        ordinal,
        Uuid::now_v7(),
        if usable { "pending" } else { "failed" },
        usable.then_some(file.locator.as_bytes()),
        clip(&file.mime, 128),
        filename,
        i64::try_from(file.size).unwrap_or(i64::MAX),
        column(file.shape.width),
        column(file.shape.height),
        file.shape
            .duration_seconds
            .and_then(|value| i32::try_from(value).ok()),
        file.presentation.map(MediaPresentation::as_str)
    )
    .execute(&mut **tx)
    .await
    .map_err(failure)?;
    Ok(())
}

/// Store one batch's events for one account.
struct Storing<'a, 'c> {
    tx: &'a mut Transaction<'c, Postgres>,
    account: Uuid,
    owner: String,
    bot_id: &'a str,
    /// Added chats by the messenger's id; filled as events name chats.
    added: HashMap<String, Option<Added>>,
    list_changed: bool,
    /// The batch named chats that were not in the list.
    list_grew: bool,
}

impl Storing<'_, '_> {
    /// The added chat behind `remote`, its row locked.
    async fn added(&mut self, remote: &str) -> ExternalChatResult<Option<(Uuid, DateTime<Utc>)>> {
        if !self.added.contains_key(remote) {
            let row = sqlx::query!(
                r#"SELECT e.id, e.adopted_at FROM messenger_bot_chat c JOIN external_chat e ON e.id = c.chat_id
                WHERE c.account_id = $1 AND c.remote_id = $2 AND e.state = 'active' FOR UPDATE OF e"#,
                self.account,
                remote
            )
            .fetch_optional(&mut **self.tx)
            .await
            .map_err(failure)?;
            self.added.insert(
                remote.to_owned(),
                row.map(|row| Added {
                    chat: row.id,
                    adopted_at: row.adopted_at,
                }),
            );
        }
        Ok(self
            .added
            .get(remote)
            .and_then(Option::as_ref)
            .map(|added| (added.chat, added.adopted_at)))
    }

    async fn apply(&mut self, event: &BotEvent) -> ExternalChatResult<()> {
        match event {
            BotEvent::Chat {
                id,
                kind,
                title,
                can_post,
                at,
            } => self.see(id, *kind, title, *can_post, *at).await,
            BotEvent::Left { chat } => {
                let left = sqlx::query!(
                    "UPDATE messenger_bot_chat SET member = false WHERE account_id = $1 AND remote_id = $2 AND member RETURNING chat_id",
                    self.account,
                    chat
                )
                .fetch_optional(&mut **self.tx)
                .await
                .map_err(failure)?;
                if let Some(left) = left {
                    self.list_changed = true;
                    if let Some(chat) = left.chat_id {
                        chat_changed(self.tx, chat).await?;
                    }
                }
                Ok(())
            }
            BotEvent::Moved { from, to } => self.rename_id(from, to).await,
            BotEvent::Message(message) => self.message(message).await,
            BotEvent::Edited {
                chat,
                source_id,
                text,
                at,
            } => {
                if let Some((chat, _)) = self.added(chat).await? {
                    edit_message_in(self.tx, chat, source_id, text, *at).await?;
                }
                Ok(())
            }
            BotEvent::Deleted {
                chat,
                source_id,
                at,
            } => {
                if let Some((chat, _)) = self.added(chat).await? {
                    delete_message_in(self.tx, chat, source_id, *at).await?;
                }
                Ok(())
            }
        }
    }

    async fn see(
        &mut self,
        remote: &str,
        kind: ExternalChatKind,
        title: &str,
        can_post: Option<bool>,
        at: DateTime<Utc>,
    ) -> ExternalChatResult<()> {
        let title = clip(title, 1024);
        let before = sqlx::query!(
            "SELECT kind, title, member, can_post, last_activity_at FROM messenger_bot_chat WHERE account_id = $1 AND remote_id = $2",
            self.account,
            remote
        )
        .fetch_optional(&mut **self.tx)
        .await
        .map_err(failure)?;
        if before.as_ref().is_some_and(|before| {
            before.kind == kind.as_ref()
                && before.title == title
                && before.member
                && can_post.is_none_or(|can_post| can_post == before.can_post)
                && at - before.last_activity_at < SEEN_EVERY
        }) {
            return Ok(());
        }
        let now = sqlx::query!(
            r#"INSERT INTO messenger_bot_chat AS c (account_id, remote_id, kind, title, member, can_post, last_activity_at)
            VALUES ($1, $2, $3, $4, true, COALESCE($5, true), $6)
            ON CONFLICT (account_id, remote_id) DO UPDATE SET kind = excluded.kind, title = excluded.title, member = true,
                can_post = COALESCE($5, c.can_post), last_activity_at = GREATEST(c.last_activity_at, excluded.last_activity_at)
            RETURNING can_post, chat_id"#,
            self.account,
            remote,
            kind.as_ref(),
            title,
            can_post,
            at
        )
        .fetch_one(&mut **self.tx)
        .await
        .map_err(failure)?;
        let Some(before) = before else {
            self.list_changed = true;
            self.list_grew = true;
            return Ok(());
        };
        if before.title == title && before.member && before.can_post == now.can_post {
            return Ok(());
        }
        self.list_changed = true;
        if let Some(chat) = now.chat_id {
            sqlx::query!(
                "UPDATE external_chat SET name = $2 WHERE id = $1",
                chat,
                title
            )
            .execute(&mut **self.tx)
            .await
            .map_err(failure)?;
            chat_changed(self.tx, chat).await?;
        }
        Ok(())
    }

    /// Names of chats nobody added are kept for the add list only.
    async fn trim_list(&mut self) -> ExternalChatResult<()> {
        sqlx::query!(
            r#"DELETE FROM messenger_bot_chat WHERE account_id = $1 AND chat_id IS NULL AND remote_id IN (
                SELECT remote_id FROM messenger_bot_chat WHERE account_id = $1 AND chat_id IS NULL
                ORDER BY last_activity_at DESC OFFSET $2)"#,
            self.account,
            CHAT_LIST_LIMIT
        )
        .execute(&mut **self.tx)
        .await
        .map_err(failure)?;
        Ok(())
    }

    async fn rename_id(&mut self, from: &str, to: &str) -> ExternalChatResult<()> {
        // The new id may have been seen first, before anyone could add it.
        sqlx::query!(
            "DELETE FROM messenger_bot_chat WHERE account_id = $1 AND remote_id = $2 AND chat_id IS NULL",
            self.account,
            to
        )
        .execute(&mut **self.tx)
        .await
        .map_err(failure)?;
        let moved = sqlx::query!(
            r#"UPDATE messenger_bot_chat SET remote_id = $3 WHERE account_id = $1 AND remote_id = $2
              AND NOT EXISTS (SELECT 1 FROM messenger_bot_chat WHERE account_id = $1 AND remote_id = $3)
            RETURNING chat_id"#,
            self.account,
            from,
            to
        )
        .fetch_optional(&mut **self.tx)
        .await
        .map_err(failure)?;
        self.added.remove(from);
        self.added.remove(to);
        let Some(moved) = moved else { return Ok(()) };
        self.list_changed = true;
        if let Some(chat) = moved.chat_id {
            sqlx::query!(
                "UPDATE external_chat SET remote_id = $2 WHERE id = $1",
                chat,
                external_remote_id(self.account, to)
            )
            .execute(&mut **self.tx)
            .await
            .map_err(failure)?;
            chat_changed(self.tx, chat).await?;
        }
        Ok(())
    }

    async fn message(&mut self, message: &BotMessage) -> ExternalChatResult<()> {
        let Some((chat, adopted_at)) = self.added(&message.chat).await? else {
            return Ok(());
        };
        if message.sent_at < adopted_at - ADOPTION_SKEW {
            return Ok(());
        }
        let own = message.sender.id == self.bot_id;
        let stored = insert_message_in(
            self.tx,
            &NewMessage {
                chat,
                author: Author {
                    remote: &message.sender.id,
                    name: message.sender.name.as_deref(),
                    user: own.then_some(self.owner.as_str()),
                },
                source_id: &message.source_id,
                origin: "remote",
                sent_at: message.sent_at,
                text: &message.text,
                reply_to: message.reply_to.as_deref(),
                forwarded: message.forwarded,
            },
        )
        .await?;
        let Some(id) = stored else { return Ok(()) };
        for (ordinal, file) in (0i16..).zip(message.files.iter().take(FILES_LIMIT)) {
            reserve_file_in(self.tx, id, ordinal, file).await?;
        }
        if !message.files.is_empty() {
            notify(self.tx, messenger_bot_core::signals::WORK, chat).await?;
        }
        Ok(())
    }
}

impl PgBotRepository {
    pub(super) async fn lease_accounts(
        &self,
        providers: &[String],
        limit: i64,
        lease: Duration,
    ) -> ExternalChatResult<Vec<ClaimedPoll>> {
        let token = Uuid::now_v7();
        // A leased account is due again when its lease ends, so a replica that
        // died is taken over then.
        let rows = sqlx::query!(
            r#"WITH due AS MATERIALIZED (SELECT id FROM messenger_bot_account
                WHERE state = 'connected' AND next_poll_at <= now() AND provider = ANY($1)
                ORDER BY next_poll_at LIMIT $2 FOR UPDATE SKIP LOCKED)
            UPDATE messenger_bot_account a SET lease_token = $3, next_poll_at = now() + make_interval(secs => $4)
            FROM due WHERE a.id = due.id
            RETURNING a.id, a.provider, a.base_url, a.bot_id, a.token_ciphertext AS "token_ciphertext!",
                a.encryption_version AS "encryption_version!", a.kms_key_id AS "kms_key_id!", a.generation, a.poll_cursor,
                ARRAY(SELECT c.remote_id FROM messenger_bot_chat c JOIN external_chat e ON e.id = c.chat_id
                    WHERE c.account_id = a.id AND c.member ORDER BY c.remote_id) AS "added!",
                ARRAY(SELECT e.adopted_at FROM messenger_bot_chat c JOIN external_chat e ON e.id = c.chat_id
                    WHERE c.account_id = a.id AND c.member ORDER BY c.remote_id) AS "added_at!""#,
            providers,
            limit,
            token,
            lease.as_secs_f64()
        )
        .fetch_all(&self.pool)
        .await
        .map_err(failure)?;
        rows.into_iter()
            .map(|row| {
                Ok(ClaimedPoll {
                    account: work_account(WorkRow {
                        account_id: row.id,
                        provider: row.provider,
                        base_url: row.base_url,
                        bot_id: row.bot_id,
                        token_ciphertext: row.token_ciphertext,
                        encryption_version: row.encryption_version,
                        kms_key_id: row.kms_key_id,
                        generation: row.generation,
                    })?,
                    lease: token,
                    cursor: row.poll_cursor,
                    added: row
                        .added
                        .into_iter()
                        .zip(row.added_at)
                        .map(|(id, since)| AddedChat { id, since })
                        .collect(),
                })
            })
            .collect()
    }

    pub(super) async fn store_events(
        &self,
        poll: &ClaimedPoll,
        batch: &Batch,
    ) -> ExternalChatResult<()> {
        let account = poll.account.id;
        let mut tx = self.pool.begin().await.map_err(failure)?;
        let before = sqlx::query!(
            r#"SELECT user_id, last_synced_at, last_error FROM messenger_bot_account
            WHERE id = $1 AND lease_token = $2 AND generation = $3 AND state = 'connected' FOR NO KEY UPDATE"#,
            account,
            poll.lease,
            poll.account.generation
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(failure)?
        .ok_or(ExternalChatError::Fenced)?;
        let recovered = before.last_synced_at.is_none() || before.last_error.is_some();
        let mut storing = Storing {
            tx: &mut tx,
            account,
            owner: before.user_id,
            bot_id: &poll.account.bot_id,
            added: HashMap::new(),
            list_changed: recovered,
            list_grew: false,
        };
        for event in &batch.events {
            match storable(event) {
                Some(event) => storing.apply(&event).await?,
                None => tracing::warn!(
                    code = "event_not_storable",
                    "Skipped an event of a messenger bot"
                ),
            }
        }
        if storing.list_grew {
            storing.trim_list().await?;
        }
        let list_changed = storing.list_changed;
        sqlx::query!(
            r#"UPDATE messenger_bot_account SET poll_cursor = COALESCE($2, poll_cursor), last_synced_at = now(), last_error = NULL,
                poll_failures = 0 WHERE id = $1"#,
            account,
            batch.next_cursor
        )
        .execute(&mut *tx)
        .await
        .map_err(failure)?;
        if list_changed {
            chats_changed(&mut tx, account).await?;
        }
        tx.commit().await.map_err(failure)
    }

    pub(super) async fn release_account(
        &self,
        poll: &ClaimedPoll,
        end: PollEnd,
    ) -> ExternalChatResult<()> {
        let account = poll.account.id;
        let mut tx = self.pool.begin().await.map_err(failure)?;
        match end {
            PollEnd::Continue => {
                sqlx::query!(
                    "UPDATE messenger_bot_account SET lease_token = NULL, next_poll_at = now() WHERE id = $1 AND lease_token = $2",
                    account,
                    poll.lease
                )
                .execute(&mut *tx)
                .await
                .map_err(failure)?;
            }
            PollEnd::Retry { code, at_least } => {
                let before = sqlx::query_scalar!(
                    "SELECT last_error FROM messenger_bot_account WHERE id = $1 AND lease_token = $2 FOR NO KEY UPDATE",
                    account,
                    poll.lease
                )
                .fetch_optional(&mut *tx)
                .await
                .map_err(failure)?;
                let Some(before) = before else { return Ok(()) };
                sqlx::query!(
                    r#"UPDATE messenger_bot_account SET lease_token = NULL, last_error = $2, poll_failures = poll_failures + 1,
                        next_poll_at = now() + GREATEST(make_interval(secs => $3),
                            LEAST(interval '5 seconds' * power(2, LEAST(poll_failures, 10)), interval '10 minutes'))
                    WHERE id = $1"#,
                    account,
                    code,
                    at_least.as_secs_f64()
                )
                .execute(&mut *tx)
                .await
                .map_err(failure)?;
                if before.as_deref() != Some(code) {
                    chats_changed(&mut tx, account).await?;
                }
            }
            PollEnd::SignedOut => {
                let ended = sqlx::query!(
                    r#"UPDATE messenger_bot_account SET state = 'signed_out', generation = generation + 1, token_ciphertext = NULL,
                        encryption_version = NULL, kms_key_id = NULL, lease_token = NULL, last_error = 'token_refused',
                        updated_at = now()
                    WHERE id = $1 AND lease_token = $2 AND state = 'connected'"#,
                    account,
                    poll.lease
                )
                .execute(&mut *tx)
                .await
                .map_err(failure)?
                .rows_affected();
                if ended == 0 {
                    return Ok(());
                }
                accounts::abandon_work_in(&mut tx, account, "token_refused").await?;
            }
        }
        tx.commit().await.map_err(failure)
    }
}
