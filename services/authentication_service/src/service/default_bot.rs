//! The personal bot a new account starts with.

use std::sync::Arc;

use bots_core::ports::{DefaultBotRecords, DefaultBots};
use rox_user_id::{cowlike::CowLike, user_id::RoxUserIdStr};
use shared_types::user::Language;
use user_language_core::{models::UserLanguageError, ports::UserLanguageService};

#[cfg(test)]
mod test;

/// Give a new user their default bot. A failure is logged and goes no
/// further: the account is already created, and opening their chats asks for
/// the bot again.
pub(crate) async fn give_default_bot(default_bots: &dyn DefaultBots, user_id: String) {
    let user_id = match RoxUserIdStr::try_from(user_id) {
        Ok(user_id) => user_id,
        Err(error) => {
            tracing::error!(?error, "unable to parse user id for the default bot");
            return;
        }
    };

    match default_bots.ensure_default_bot(user_id).await {
        Ok(status) => tracing::info!(state = ?status.state, "gave a new user their default bot"),
        Err(error) => tracing::error!(?error, "failed to give a new user their default bot"),
    }
}

/// Users' languages, whose first choice also names their default bot: it is
/// created at sign-up, before any language is known.
pub(crate) struct LanguageNamesDefaultBot<Languages, Bots> {
    languages: Languages,
    bots: Arc<Bots>,
}

impl<Languages, Bots> LanguageNamesDefaultBot<Languages, Bots> {
    pub(crate) fn new(languages: Languages, bots: Arc<Bots>) -> Self {
        Self { languages, bots }
    }
}

impl<Languages: UserLanguageService, Bots: DefaultBotRecords> UserLanguageService
    for LanguageNamesDefaultBot<Languages, Bots>
{
    async fn get_language(
        &self,
        user_id: &RoxUserIdStr<'_>,
    ) -> Result<Option<Language>, UserLanguageError> {
        self.languages.get_language(user_id).await
    }

    async fn set_language(
        &self,
        user_id: &RoxUserIdStr<'_>,
        language: Option<Language>,
    ) -> Result<(), UserLanguageError> {
        // A bot is created with an English name unless its owner's team reads
        // Russian, the only other language it is named in.
        let names_bot = language == Some(Language::Russian)
            && self.languages.get_language(user_id).await?.is_none();
        self.languages.set_language(user_id, language).await?;
        if names_bot {
            // The language is saved. The owner can still rename their bot.
            let _ = self
                .bots
                .name_default_bot(user_id.clone().into_owned(), Language::Russian.as_str())
                .await
                .inspect_err(|error| tracing::error!(?error, "failed to name a default bot"));
        }
        Ok(())
    }
}
