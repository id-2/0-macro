//! Bots' browser logins sealed in a `rox_kms` envelope: a fresh KMS data key
//! per write, bound to the bot and the site. A login is larger than KMS
//! encrypts directly.

use async_trait::async_trait;
use bot_id::BotId;
use bots_core::browser_access::{
    models::{LoginSecret, SealedLogin, Site},
    ports::LoginCipher,
};
use rootcause::Report;
use rox_kms::{
    AeadCiphertext, ContextKey, EncryptionContext, EnvelopeCipher, Kms, KmsCiphertext, KmsKeyArn,
    KmsKeyId, Nonce, Plaintext, Purpose, SchemeVersion, SealedEnvelope,
};

#[cfg(test)]
mod test;

const BOT_BROWSER_LOGIN: Purpose = Purpose::new("bot-browser-login");
const VERSION: SchemeVersion = SchemeVersion::new(1);
const BOT_ID: ContextKey = ContextKey::new("bot-id");
const SITE: ContextKey = ContextKey::new("site");

/// [`LoginCipher`] over KMS.
pub struct KmsLoginCipher<K> {
    cipher: EnvelopeCipher<K>,
}

impl<K> KmsLoginCipher<K> {
    /// Generates data keys under `key` and unwraps with the key each row
    /// recorded. Requires `kms:GenerateDataKey` and `kms:Decrypt`.
    pub fn writer(kms: K, key: KmsKeyId) -> Self {
        Self {
            cipher: EnvelopeCipher::writer(kms, key),
        }
    }
}

fn failed(error: impl std::error::Error + Send + Sync + 'static) -> Report {
    rootcause::report!(error).into_dynamic()
}

fn context(bot: BotId, site: &Site) -> Result<EncryptionContext, Report> {
    EncryptionContext::new(
        BOT_BROWSER_LOGIN,
        VERSION,
        &[(BOT_ID, &bot.to_string()), (SITE, site.as_str())],
    )
    .map_err(failed)
}

#[async_trait]
impl<K: Kms + 'static> LoginCipher for KmsLoginCipher<K> {
    async fn seal(
        &self,
        bot: BotId,
        site: &Site,
        login: &LoginSecret,
    ) -> Result<SealedLogin, Report> {
        let plaintext = Plaintext::new(login.expose().to_vec());
        let sealed = self
            .cipher
            .seal(&context(bot, site)?, &plaintext)
            .await
            .map_err(failed)?;
        Ok(SealedLogin {
            encryption_version: sealed.version.get(),
            ciphertext: sealed.ciphertext.as_bytes().to_vec(),
            encrypted_data_key: sealed.encrypted_data_key.as_bytes().to_vec(),
            nonce: sealed.nonce.as_bytes().to_vec(),
            kms_key_id: sealed.kms_key_id.into(),
        })
    }

    async fn open(
        &self,
        bot: BotId,
        site: &Site,
        sealed: &SealedLogin,
    ) -> Result<LoginSecret, Report> {
        let envelope = SealedEnvelope {
            version: SchemeVersion::new(sealed.encryption_version),
            ciphertext: AeadCiphertext::from_stored(sealed.ciphertext.clone()),
            encrypted_data_key: KmsCiphertext::from_stored(sealed.encrypted_data_key.clone()),
            nonce: Nonce::from_stored(&sealed.nonce).map_err(failed)?,
            kms_key_id: KmsKeyArn::new(sealed.kms_key_id.clone()).map_err(failed)?,
        };
        let plaintext = self
            .cipher
            .open(&context(bot, site)?, &envelope)
            .await
            .map_err(failed)?;
        Ok(LoginSecret::new(plaintext.expose().to_vec()))
    }
}

/// The [`LoginCipher`] of a service without a key: it seals nothing, so no
/// login is ever stored, and the bot signs in again in every browser.
pub struct NoLoginKey;

fn no_key() -> Report {
    rootcause::report!("no key for bots' browser logins is configured").into_dynamic()
}

#[async_trait]
impl LoginCipher for NoLoginKey {
    async fn seal(&self, _: BotId, _: &Site, _: &LoginSecret) -> Result<SealedLogin, Report> {
        Err(no_key())
    }

    async fn open(&self, _: BotId, _: &Site, _: &SealedLogin) -> Result<LoginSecret, Report> {
        Err(no_key())
    }
}
