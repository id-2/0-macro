//! Connecting and disconnecting a bot.

use super::*;
use messenger_bot_core::{
    models::{BotAccount, BotState},
    ports::NewAccount,
};
use rox_user_id::user_id::RoxUserIdStr;

struct AccountRow {
    id: Uuid,
    user_id: String,
    provider: String,
    base_url: String,
    bot_id: String,
    bot_name: String,
    bot_username: Option<String>,
    reads_all_messages: Option<bool>,
    state: String,
    generation: i64,
    connected_at: chrono::DateTime<chrono::Utc>,
    last_synced_at: Option<chrono::DateTime<chrono::Utc>>,
    last_error: Option<String>,
}

fn account(row: AccountRow) -> ExternalChatResult<BotAccount> {
    Ok(BotAccount {
        id: row.id,
        user_id: row.user_id,
        provider: provider(&row.provider)?,
        server: row.base_url,
        bot_id: row.bot_id,
        name: row.bot_name,
        username: row.bot_username,
        reads_all_messages: row.reads_all_messages,
        state: row
            .state
            .parse::<BotState>()
            .map_err(|_| corrupt(format_args!("bot state {:?}", row.state)))?,
        generation: row.generation,
        connected_at: row.connected_at,
        last_synced_at: row.last_synced_at,
        last_error: row.last_error,
    })
}

/// Fail the sends and downloads that need the account's token, once it is
/// gone. A send already dispatched is still settled by its worker.
pub(super) async fn abandon_work_in(
    tx: &mut Transaction<'_, Postgres>,
    account: Uuid,
    code: &str,
) -> ExternalChatResult<()> {
    let chats = sqlx::query_scalar!(
        "SELECT chat_id AS \"chat_id!\" FROM messenger_bot_chat WHERE account_id = $1 AND chat_id IS NOT NULL ORDER BY chat_id",
        account
    )
    .fetch_all(&mut **tx)
    .await
    .map_err(failure)?;
    sqlx::query!(
        r#"UPDATE messenger_bot_send SET state = 'failed', error_code = $2, updated_at = now()
        WHERE account_id = $1 AND state = 'pending'"#,
        account,
        code
    )
    .execute(&mut **tx)
    .await
    .map_err(failure)?;
    sqlx::query!(
        r#"UPDATE external_chat_attachment SET state = 'failed', locator = NULL, claimed_until = NULL
        WHERE account_id IS NULL AND state = 'pending' AND chat_id = ANY($1)"#,
        &chats
    )
    .execute(&mut **tx)
    .await
    .map_err(failure)?;
    for chat in chats {
        chat_changed(tx, chat).await?;
    }
    chats_changed(tx, account).await
}

impl PgBotRepository {
    pub(super) async fn load_accounts(
        &self,
        user: &RoxUserIdStr<'_>,
        only: Option<ExternalChatProvider>,
    ) -> ExternalChatResult<Vec<BotAccount>> {
        sqlx::query_as!(
            AccountRow,
            r#"SELECT DISTINCT ON (provider) id, user_id, provider, base_url, bot_id, bot_name, bot_username,
                reads_all_messages, state, generation, connected_at, last_synced_at, last_error
            FROM messenger_bot_account WHERE user_id = $1 AND ($2::text IS NULL OR provider = $2)
            ORDER BY provider, (state = 'connected') DESC, updated_at DESC"#,
            user.as_ref(),
            only.as_ref().map(AsRef::as_ref)
        )
        .fetch_all(&self.pool)
        .await
        .map_err(failure)?
        .into_iter()
        .map(account)
        .collect()
    }

    pub(super) async fn load_owner(&self, account: Uuid) -> ExternalChatResult<Option<String>> {
        sqlx::query_scalar!(
            "SELECT user_id FROM messenger_bot_account WHERE id = $1",
            account
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(failure)
    }

    pub(super) async fn known_or_new_id(
        &self,
        user: &RoxUserIdStr<'_>,
        provider: ExternalChatProvider,
        base_url: &str,
        bot_id: &str,
    ) -> ExternalChatResult<Uuid> {
        Ok(sqlx::query_scalar!(
            "SELECT id FROM messenger_bot_account WHERE user_id = $1 AND provider = $2 AND base_url = $3 AND bot_id = $4",
            user.as_ref(),
            provider.as_ref(),
            base_url,
            bot_id
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(failure)?
        .unwrap_or_else(Uuid::now_v7))
    }

    pub(super) async fn store_account(
        &self,
        new: NewAccount<'_>,
    ) -> ExternalChatResult<BotAccount> {
        let mut tx = self.pool.begin().await.map_err(failure)?;
        // The token was sealed for `new.id`: a row that appeared under another
        // id meanwhile must not take it.
        let row = sqlx::query_as!(
            AccountRow,
            r#"INSERT INTO messenger_bot_account AS a (id, user_id, provider, base_url, bot_id, bot_name, bot_username,
                reads_all_messages, state, generation, token_ciphertext, encryption_version, kms_key_id)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, 'connected', 1, $9, $10, $11)
            ON CONFLICT (user_id, provider, base_url, bot_id) DO UPDATE SET bot_name = excluded.bot_name,
                bot_username = excluded.bot_username, reads_all_messages = excluded.reads_all_messages, state = 'connected',
                generation = a.generation + 1, token_ciphertext = excluded.token_ciphertext,
                encryption_version = excluded.encryption_version, kms_key_id = excluded.kms_key_id, connected_at = now(),
                updated_at = now(), next_poll_at = now(), lease_token = NULL, poll_failures = 0, last_error = NULL
            WHERE a.id = excluded.id
            RETURNING id, user_id, provider, base_url, bot_id, bot_name, bot_username, reads_all_messages, state, generation,
                connected_at, last_synced_at, last_error"#,
            new.id,
            new.user.as_ref(),
            new.provider.as_ref(),
            new.base_url,
            new.bot_id,
            clip(new.name, 512),
            new.username.map(|username| clip(username, 256)),
            new.reads_all_messages,
            new.token.ciphertext.as_bytes(),
            new.token.version.get(),
            new.token.kms_key_id.as_str()
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(|error| match error.as_database_error() {
            Some(database) if database.is_unique_violation() => {
                rootcause::Report::new(error).context(ExternalChatError::Conflict)
            }
            _ => failure(error),
        })?
        .ok_or(ExternalChatError::Conflict)?;
        // Sends recorded for the earlier generation belong to the earlier token.
        sqlx::query!(
            r#"UPDATE messenger_bot_send SET state = 'failed', error_code = 'reconnected', updated_at = now()
            WHERE account_id = $1 AND state = 'pending'"#,
            row.id
        )
        .execute(&mut *tx)
        .await
        .map_err(failure)?;
        chats_changed(&mut tx, row.id).await?;
        tx.commit().await.map_err(failure)?;
        account(row)
    }

    pub(super) async fn forget_account(
        &self,
        user: &RoxUserIdStr<'_>,
        provider: ExternalChatProvider,
        generation: i64,
    ) -> ExternalChatResult<bool> {
        let mut tx = self.pool.begin().await.map_err(failure)?;
        let Some(id) = sqlx::query_scalar!(
            r#"UPDATE messenger_bot_account SET state = 'disconnected', generation = generation + 1, token_ciphertext = NULL,
                encryption_version = NULL, kms_key_id = NULL, lease_token = NULL, last_error = NULL,
                updated_at = now()
            WHERE user_id = $1 AND provider = $2 AND generation = $3 AND state IN ('connected', 'signed_out')
            RETURNING id"#,
            user.as_ref(),
            provider.as_ref(),
            generation
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(failure)?
        else {
            return Ok(false);
        };
        abandon_work_in(&mut tx, id, "account_disconnected").await?;
        sqlx::query!(
            "DELETE FROM messenger_bot_chat WHERE account_id = $1 AND chat_id IS NULL",
            id
        )
        .execute(&mut *tx)
        .await
        .map_err(failure)?;
        tx.commit().await.map_err(failure)?;
        Ok(true)
    }
}
