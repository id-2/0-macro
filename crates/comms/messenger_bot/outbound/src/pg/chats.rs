//! The chats of a bot: listing, adding and detaching them.

use super::*;
use entity_kind::EntityType;
use external_chat_core::ports::SendingFacts;
use messenger_bot_core::models::{BotAccount, BotChat, external_remote_id, parse_remote_id};
use model_owner::Owner;
use rox_user_id::user_id::RoxUserIdStr;
use std::collections::HashMap;

impl PgBotRepository {
    pub(super) async fn load_chats(&self, account: Uuid) -> ExternalChatResult<Vec<BotChat>> {
        sqlx::query!(
            r#"SELECT remote_id, kind, title, member, can_post, last_activity_at, chat_id
            FROM messenger_bot_chat WHERE account_id = $1 ORDER BY last_activity_at DESC, remote_id"#,
            account
        )
        .fetch_all(&self.pool)
        .await
        .map_err(failure)?
        .into_iter()
        .map(|row| {
            Ok(BotChat {
                remote_id: external_remote_id(account, &row.remote_id),
                kind: kind(&row.kind)?,
                name: row.title,
                member: row.member,
                can_post: row.can_post,
                last_activity_at: row.last_activity_at,
                chat_id: row.chat_id,
            })
        })
        .collect()
    }

    pub(super) async fn load_sending_facts(
        &self,
        account: Uuid,
        chats: &[ChatRef],
    ) -> ExternalChatResult<Vec<SendingFacts>> {
        let ids: Vec<Uuid> = chats.iter().map(|chat| chat.id).collect();
        let rows: HashMap<Uuid, (bool, bool)> = sqlx::query!(
            r#"SELECT chat_id AS "chat_id!", member, can_post FROM messenger_bot_chat
            WHERE account_id = $1 AND chat_id = ANY($2)"#,
            account,
            &ids
        )
        .fetch_all(&self.pool)
        .await
        .map_err(failure)?
        .into_iter()
        .map(|row| (row.chat_id, (row.member, row.can_post)))
        .collect();
        Ok(ids
            .iter()
            .map(|id| {
                let facts = rows.get(id).copied();
                let (remote_member, can_post) = facts.unwrap_or_default();
                SendingFacts {
                    observing: facts.is_some(),
                    remote_member,
                    can_post,
                }
            })
            .collect())
    }

    pub(super) async fn load_person_names(
        &self,
        chat: Uuid,
        persons: &[Uuid],
    ) -> ExternalChatResult<Vec<(Uuid, String)>> {
        Ok(sqlx::query!(
            r#"SELECT id, display_name AS "display_name!" FROM external_chat_person
            WHERE id = ANY($2) AND chat_id = $1 AND display_name IS NOT NULL"#,
            chat,
            persons
        )
        .fetch_all(&self.pool)
        .await
        .map_err(failure)?
        .into_iter()
        .map(|row| (row.id, row.display_name))
        .collect())
    }

    pub(super) async fn add_chat(
        &self,
        user: &RoxUserIdStr<'_>,
        account: &BotAccount,
        request: &AddChat,
    ) -> ExternalChatResult<ChatRef> {
        let user = user.as_ref();
        let (_, remote) = parse_remote_id(&request.remote_id)
            .ok_or(ExternalChatError::CannotAdd(CannotAdd::NotInChatList))?;
        let mut tx = self.pool.begin().await.map_err(failure)?;
        // Held against a batch being stored: a message is either before this
        // chat is added, or sees it added. Also serializes adding it twice.
        sqlx::query_scalar!(
            r#"SELECT id FROM messenger_bot_account WHERE id = $1 AND user_id = $2 AND generation = $3 AND state = 'connected'
            FOR NO KEY UPDATE"#,
            account.id,
            user,
            account.generation
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(failure)?
        .ok_or(ExternalChatError::Disconnected)?;
        let row = sqlx::query!(
            "SELECT kind, title, member, chat_id FROM messenger_bot_chat WHERE account_id = $1 AND remote_id = $2",
            account.id,
            remote
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(failure)?
        .ok_or(ExternalChatError::CannotAdd(CannotAdd::NotInChatList))?;
        if kind(&row.kind)? != request.kind {
            return Err(ExternalChatError::Invalid("the chat kind does not match its id").into());
        }
        if !row.member {
            return Err(ExternalChatError::CannotAdd(CannotAdd::NotInGroup).into());
        }
        if let Some(chat) = row.chat_id {
            let existing = sqlx::query_as!(
                ChatRow,
                "SELECT id, provider, remote_id, kind, user_id, state, adopted_at FROM external_chat WHERE id = $1",
                chat
            )
            .fetch_one(&mut *tx)
            .await
            .map_err(failure)?;
            return chat_ref(existing);
        }
        let id = Uuid::now_v7();
        let permission = Uuid::now_v7().to_string();
        share_permission_db_utils::insert_private_permission(&mut *tx, &permission)
            .await
            .map_err(failure)?;
        // A bot has no earlier messages to import.
        let chat = sqlx::query_as!(
            ChatRow,
            r#"INSERT INTO external_chat (id, provider, remote_id, kind, name, user_id, state, share_permission_id, backfill_state)
            VALUES ($1, $2, $3, $4, $5, $6, 'active', $7, NULL)
            RETURNING id, provider, remote_id, kind, user_id, state, adopted_at"#,
            id,
            account.provider.as_ref(),
            request.remote_id,
            row.kind,
            row.title,
            user,
            permission
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(failure)?;
        let owner = Owner::from_principal_str(user).map_err(failure)?;
        entity_registry_db_utils::insert_entity(
            &mut tx,
            entity_registry_db_utils::NewEntityRecord::try_new(
                id,
                EntityType::ExternalChat,
                owner.clone(),
            )
            .map_err(failure)?,
        )
        .await
        .map_err(helper_failure)?;
        entity_access_db_utils::upsert_owner_grant(&mut tx, &id, EntityType::ExternalChat, &owner)
            .await
            .map_err(failure)?;
        sqlx::query!(
            "UPDATE messenger_bot_chat SET chat_id = $3 WHERE account_id = $1 AND remote_id = $2",
            account.id,
            remote,
            id
        )
        .execute(&mut *tx)
        .await
        .map_err(failure)?;
        chats_changed(&mut tx, account.id).await?;
        tx.commit().await.map_err(failure)?;
        chat_ref(chat)
    }

    pub(super) async fn detach_chat(&self, chat: &ChatRef) -> ExternalChatResult<()> {
        let mut tx = self.pool.begin().await.map_err(failure)?;
        // The account first, as every other writer; a bot that is gone has
        // no row to wait for.
        let account = sqlx::query_scalar!(
            r#"SELECT a.id FROM messenger_bot_account a JOIN messenger_bot_chat c ON c.account_id = a.id
            WHERE c.chat_id = $1 FOR NO KEY UPDATE OF a"#,
            chat.id
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(failure)?;
        sqlx::query!(
            "UPDATE external_chat SET state = 'detached' WHERE id = $1",
            chat.id
        )
        .execute(&mut *tx)
        .await
        .map_err(failure)?;
        sqlx::query!(
            "UPDATE messenger_bot_chat SET chat_id = NULL WHERE chat_id = $1",
            chat.id
        )
        .execute(&mut *tx)
        .await
        .map_err(failure)?;
        sqlx::query!(
            r#"UPDATE messenger_bot_send SET state = 'failed', error_code = 'chat_detached', updated_at = now()
            WHERE chat_id = $1 AND state = 'pending'"#,
            chat.id
        )
        .execute(&mut *tx)
        .await
        .map_err(failure)?;
        sqlx::query!(
            r#"UPDATE external_chat_attachment SET state = 'failed', locator = NULL, claimed_until = NULL
            WHERE chat_id = $1 AND state = 'pending'"#,
            chat.id
        )
        .execute(&mut *tx)
        .await
        .map_err(failure)?;
        if let Some(account) = account {
            chats_changed(&mut tx, account).await?;
        }
        chat_changed(&mut tx, chat.id).await?;
        tx.commit().await.map_err(failure)
    }
}
