//! Connecting a person's bot, disconnecting it and listing its chats.

use crate::{
    bot::{BotError, BotMessenger, ConnectFields, Messengers},
    models::{BotAccount, BotChat, BotsView},
    ports::{BotRepository, NewAccount, TokenCipher},
};
use external_chat_core::{
    models::{ExternalChatError, ExternalChatProvider, SendAuthority},
    ports::ExternalChatResult,
};
use rox_user_id::user_id::RoxUserIdStr;
use std::sync::Arc;
use uuid::Uuid;

/// Use cases of the caller's own bots.
#[derive(Clone)]
pub struct BotService {
    messengers: Messengers,
    repository: Arc<dyn BotRepository>,
    cipher: Arc<dyn TokenCipher>,
}

/// Only a person at the app hands over or withdraws a bot.
fn human(authority: SendAuthority) -> ExternalChatResult<()> {
    if authority == SendAuthority::Human {
        Ok(())
    } else {
        Err(ExternalChatError::Forbidden.into())
    }
}

/// What the owner is told when the messenger does not accept the bot.
fn refused(error: rootcause::Report<BotError>) -> rootcause::Report<ExternalChatError> {
    let context = match error.current_context() {
        BotError::Invalid(reason) => ExternalChatError::Invalid(reason),
        BotError::Unreachable | BotError::Unclear => ExternalChatError::Unavailable,
        BotError::RateLimited { .. } => ExternalChatError::RateLimited,
        other @ (BotError::Unauthorized | BotError::InUse | BotError::Rejected { .. }) => {
            ExternalChatError::Refused(other.code())
        }
    };
    error.context(context)
}

impl BotService {
    /// Wire adapters at the composition root.
    pub fn new(
        messengers: Messengers,
        repository: Arc<dyn BotRepository>,
        cipher: Arc<dyn TokenCipher>,
    ) -> Self {
        Self {
            messengers,
            repository,
            cipher,
        }
    }

    fn messenger(&self, provider: ExternalChatProvider) -> ExternalChatResult<&dyn BotMessenger> {
        self.messengers
            .get(provider)
            .ok_or_else(|| ExternalChatError::NotFound.into())
    }

    /// The messengers that are on and the caller's bots.
    pub async fn bots(&self, user: &RoxUserIdStr<'_>) -> ExternalChatResult<BotsView> {
        Ok(BotsView {
            messengers: self.messengers.descriptors(),
            accounts: self.repository.accounts(user).await?,
        })
    }

    /// Check a bot with its messenger and connect it. The entered token is
    /// sealed at once and never returned.
    #[tracing::instrument(
        name = "messenger_bot.connect",
        skip_all,
        err,
        fields(provider = provider.as_ref(), account_id)
    )]
    pub async fn connect(
        &self,
        user: &RoxUserIdStr<'_>,
        provider: ExternalChatProvider,
        fields: &ConnectFields,
        authority: SendAuthority,
    ) -> ExternalChatResult<BotAccount> {
        human(authority)?;
        let bot = self
            .messenger(provider)?
            .identify(fields)
            .await
            .map_err(refused)?;
        let id = self
            .repository
            .account_id(user, provider, &bot.base_url, &bot.id)
            .await?;
        tracing::Span::current().record("account_id", tracing::field::display(id));
        let token = self.cipher.seal(id, provider, bot.secret).await?;
        self.repository
            .connect(NewAccount {
                id,
                user,
                provider,
                base_url: &bot.base_url,
                bot_id: &bot.id,
                name: &bot.name,
                username: bot.username.as_deref(),
                reads_all_messages: bot.reads_all_messages,
                token,
            })
            .await
    }

    /// Forget the token and stop reading. The token stays valid at the
    /// messenger until its owner revokes it there. Works for a messenger that
    /// was turned off since.
    #[tracing::instrument(
        name = "messenger_bot.disconnect",
        skip_all,
        err,
        fields(provider = provider.as_ref(), generation, changed)
    )]
    pub async fn disconnect(
        &self,
        user: &RoxUserIdStr<'_>,
        provider: ExternalChatProvider,
        generation: i64,
        authority: SendAuthority,
    ) -> ExternalChatResult<()> {
        human(authority)?;
        let changed = self
            .repository
            .disconnect(user, provider, generation)
            .await?;
        tracing::Span::current().record("changed", changed);
        Ok(())
    }

    /// The chats the caller's connected bot is in.
    pub async fn chats(
        &self,
        user: &RoxUserIdStr<'_>,
        provider: ExternalChatProvider,
    ) -> ExternalChatResult<Vec<BotChat>> {
        let account = connected(self.repository.as_ref(), user, provider).await?;
        self.repository.chats(account.id).await
    }

    /// Owner of an account, whom its chat list changes reach.
    pub async fn account_owner(&self, account: Uuid) -> ExternalChatResult<Option<String>> {
        self.repository.account_owner(account).await
    }
}

/// The person's connected bot at a messenger.
pub(crate) async fn connected(
    repository: &dyn BotRepository,
    user: &RoxUserIdStr<'_>,
    provider: ExternalChatProvider,
) -> ExternalChatResult<BotAccount> {
    repository
        .account(user, provider)
        .await?
        .filter(|account| account.state == crate::models::BotState::Connected)
        .ok_or_else(|| ExternalChatError::Disconnected.into())
}
