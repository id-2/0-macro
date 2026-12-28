//! Bot tokens sealed with `rox_kms`.

use async_trait::async_trait;
use external_chat_core::{
    models::{ExternalChatError, ExternalChatProvider},
    ports::ExternalChatResult,
};
use messenger_bot_core::ports::TokenCipher;
use rox_kms::{
    ContextKey, DirectCipher, EncryptionContext, Kms, KmsKeyId, Plaintext, Purpose, SchemeVersion,
    SealedDirect, SecretString,
};
use uuid::Uuid;

#[cfg(test)]
mod test;

const BOT_TOKEN: Purpose = Purpose::new("messenger-bot-token");
const VERSION: SchemeVersion = SchemeVersion::new(1);
const ACCOUNT_ID: ContextKey = ContextKey::new("account-id");
const PROVIDER: ContextKey = ContextKey::new("provider");

/// Direct `kms:Encrypt`: a token is far below its 4 KB limit. The context
/// binds the account and the messenger, so KMS refuses a token moved to
/// another row.
pub struct KmsTokenCipher<K>(DirectCipher<K>);

impl<K> KmsTokenCipher<K> {
    /// Encrypts under `key`; decrypts with the key each row recorded.
    pub fn new(kms: K, key: KmsKeyId) -> Self {
        Self(DirectCipher::writer(kms, key))
    }

    /// Decrypts only: while no messenger is on, no bot is connected.
    pub fn reader(kms: K) -> Self {
        Self(DirectCipher::reader(kms))
    }
}

fn context(account: Uuid, provider: ExternalChatProvider) -> ExternalChatResult<EncryptionContext> {
    EncryptionContext::new(
        BOT_TOKEN,
        VERSION,
        &[
            (ACCOUNT_ID, &account.to_string()),
            (PROVIDER, provider.as_ref()),
        ],
    )
    .map_err(|error| rootcause::Report::new(error).context(ExternalChatError::Internal))
}

#[async_trait]
impl<K: Kms + 'static> TokenCipher for KmsTokenCipher<K> {
    async fn seal(
        &self,
        account: Uuid,
        provider: ExternalChatProvider,
        secret: SecretString,
    ) -> ExternalChatResult<SealedDirect> {
        self.0
            .seal(&context(account, provider)?, &Plaintext::from(secret))
            .await
            .map_err(|error| rootcause::Report::new(error).context(ExternalChatError::Unavailable))
    }

    async fn open(
        &self,
        account: Uuid,
        provider: ExternalChatProvider,
        sealed: &SealedDirect,
    ) -> ExternalChatResult<SecretString> {
        self.0
            .open(&context(account, provider)?, sealed)
            .await
            .map_err(|error| rootcause::Report::new(error).context(ExternalChatError::Unavailable))?
            .into_secret_string()
            .map_err(|_| {
                rootcause::report!("a bot token is not text").context(ExternalChatError::Internal)
            })
    }
}
