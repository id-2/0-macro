//! The personal bot a new account starts with.

use bots_core::ports::DefaultBots;
use rox_user_id::user_id::RoxUserIdStr;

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
