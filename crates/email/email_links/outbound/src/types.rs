//! Row shapes of `email_links`.

use chrono::{DateTime, Utc};
use doppleganger::Doppleganger;
use email_types::service::link::UserProvider;
use rox_user_id::{email::EmailStr, error::ParseErr, user_id::RoxUserIdStr};
use sqlx::{Type, types::Uuid};

#[derive(Type, Debug, Clone, Copy, Doppleganger)]
#[sqlx(type_name = "email_user_provider_enum", rename_all = "UPPERCASE")]
#[dg(backward = email_types::email::service::link::UserProvider)]
pub(crate) enum DbUserProvider {
    /// Gmail.
    Gmail,
    /// Microsoft Outlook and Microsoft 365.
    Outlook,
    /// The account's first-party Rox mailbox.
    Rox,
    /// An inbox connected through IMAP and SMTP.
    Imap,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub(crate) struct DbLink {
    pub(crate) id: Uuid,
    pub(crate) rox_id: String,
    pub(crate) fusionauth_user_id: String,
    pub(crate) email_address: String,
    pub(crate) provider: DbUserProvider,
    pub(crate) is_sync_active: bool,
    pub(crate) is_primary: bool,
    pub(crate) needs_reauth: bool,
    pub(crate) last_sync_error_at: Option<DateTime<Utc>>,
    pub(crate) created_at: DateTime<Utc>,
    pub(crate) updated_at: DateTime<Utc>,
}

impl From<email_types::email::service::link::Link> for DbLink {
    fn from(service_link: email_types::email::service::link::Link) -> Self {
        Self {
            id: service_link.id,
            rox_id: service_link.rox_id.to_string(),
            fusionauth_user_id: service_link.fusionauth_user_id,
            email_address: service_link
                .email_address
                .0
                .lowercase()
                .as_ref()
                .to_string(),
            provider: match service_link.provider {
                email_types::service::link::UserProvider::Gmail => DbUserProvider::Gmail,
                email_types::service::link::UserProvider::Outlook => DbUserProvider::Outlook,
                email_types::service::link::UserProvider::Rox => DbUserProvider::Rox,
                email_types::service::link::UserProvider::Imap => DbUserProvider::Imap,
            },
            is_sync_active: service_link.is_sync_active,
            is_primary: service_link.is_primary,
            needs_reauth: service_link.needs_reauth,
            last_sync_error_at: service_link.last_sync_error_at,
            created_at: service_link.created_at,
            updated_at: service_link.updated_at,
        }
    }
}

impl TryFrom<DbLink> for email_types::email::service::link::Link {
    type Error = ParseErr;

    fn try_from(value: DbLink) -> Result<Self, Self::Error> {
        let DbLink {
            id,
            rox_id,
            fusionauth_user_id,
            email_address,
            provider,
            is_sync_active,
            is_primary,
            needs_reauth,
            last_sync_error_at,
            created_at,
            updated_at,
        } = value;
        Ok(email_types::email::service::link::Link {
            id,
            rox_id: RoxUserIdStr::try_from(rox_id)?,
            fusionauth_user_id,
            email_address: EmailStr::try_from(email_address)?,
            provider: match provider {
                DbUserProvider::Gmail => UserProvider::Gmail,
                DbUserProvider::Outlook => UserProvider::Outlook,
                DbUserProvider::Rox => UserProvider::Rox,
                DbUserProvider::Imap => UserProvider::Imap,
            },
            is_sync_active,
            is_primary,
            needs_reauth,
            last_sync_error_at,
            created_at,
            updated_at,
        })
    }
}
