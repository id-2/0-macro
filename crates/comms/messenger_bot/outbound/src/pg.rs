//! Postgres adapter over `messenger_bot_*` and the generic `external_chat*`
//! tables.

use external_chat_core::{models::*, ports::ExternalChatResult};
use external_chat_outbound::{
    pg::{ChatRow, chat_ref, corrupt, decode, failure, helper_failure, lock_chat_in, notify},
    signals::Change,
};
use messenger_bot_core::ports::WorkAccount;
use rox_kms::{KmsCiphertext, KmsKeyArn, SchemeVersion, SealedDirect};
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

mod accounts;
mod chats;
mod downloads;
mod events;
mod ports;
mod sends;
#[cfg(test)]
mod test;

/// Repository over RoxDB.
#[derive(Clone)]
pub struct PgBotRepository {
    pool: PgPool,
}

impl PgBotRepository {
    /// Wrap the shared pool.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

fn provider(value: &str) -> ExternalChatResult<ExternalChatProvider> {
    value
        .parse()
        .map_err(|_| corrupt(format_args!("provider {value:?}")))
}

fn kind(value: &str) -> ExternalChatResult<ExternalChatKind> {
    value
        .parse()
        .map_err(|_| corrupt(format_args!("kind {value:?}")))
}

/// The columns of a [`WorkAccount`].
struct WorkRow {
    account_id: Uuid,
    provider: String,
    base_url: String,
    bot_id: String,
    token_ciphertext: Vec<u8>,
    encryption_version: i16,
    kms_key_id: String,
    generation: i64,
}

fn work_account(row: WorkRow) -> ExternalChatResult<WorkAccount> {
    Ok(WorkAccount {
        id: row.account_id,
        provider: provider(&row.provider)?,
        base_url: row.base_url,
        bot_id: row.bot_id,
        token: SealedDirect {
            ciphertext: KmsCiphertext::from_stored(row.token_ciphertext),
            kms_key_id: KmsKeyArn::new(row.kms_key_id).map_err(failure)?,
            version: SchemeVersion::new(row.encryption_version),
        },
        generation: row.generation,
    })
}

async fn chat_changed(tx: &mut Transaction<'_, Postgres>, chat_id: Uuid) -> ExternalChatResult<()> {
    external_chat_outbound::pg::notify_change(tx, Change::Chat { chat_id }).await
}

async fn chats_changed(
    tx: &mut Transaction<'_, Postgres>,
    account_id: Uuid,
) -> ExternalChatResult<()> {
    external_chat_outbound::pg::notify_change(tx, Change::Chats { account_id }).await
}

/// Longest prefix of at most `limit` bytes.
fn clip(text: &str, limit: usize) -> &str {
    &text[..text.floor_char_boundary(limit)]
}
