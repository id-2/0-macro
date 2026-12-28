//! The same connection limit applies across all external mailbox providers.
//! First-party `@rox.one` ([`super::models::UserProvider::Rox`]) mailboxes are
//! provisioned for every account and do not consume an external inbox slot.
pub const FREE_INBOX_LIMIT: i64 = 2;

/// Whether a mailbox link of `provider` counts toward [`FREE_INBOX_LIMIT`].
pub const fn counts_toward_inbox_limit(provider: super::models::UserProvider) -> bool {
    match provider {
        super::models::UserProvider::Rox => false,
        super::models::UserProvider::Gmail
        | super::models::UserProvider::Outlook
        | super::models::UserProvider::Imap => true,
    }
}

/// Counts how many mailbox providers in `providers` consume external free-plan slots.
pub fn count_countable_inboxes<I>(providers: I) -> i64
where
    I: IntoIterator<Item = super::models::UserProvider>,
{
    providers
        .into_iter()
        .filter(|&provider| counts_toward_inbox_limit(provider))
        .count() as i64
}

/// Counts raw provider tags toward [`FREE_INBOX_LIMIT`], excluding `ROX` and
/// failing closed on unknown provider strings.
pub fn count_countable_provider_tags<'a, I>(providers: I) -> i64
where
    I: IntoIterator<Item = &'a str>,
{
    providers
        .into_iter()
        .filter(|raw| match raw.parse::<super::models::UserProvider>() {
            Ok(provider) => counts_toward_inbox_limit(provider),
            Err(_) => true,
        })
        .count() as i64
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InboxConnectionFacts {
    pub professional: bool,
    pub accessible_inboxes: i64,
    /// Existing access, verified by the server, does not consume another slot.
    pub reconnecting: bool,
}

impl InboxConnectionFacts {
    pub fn permits_connection(self) -> bool {
        self.reconnecting || self.professional || self.accessible_inboxes < FREE_INBOX_LIMIT
    }
}

/// Admission checks use verified inbox access, including provider, for reconnects.
pub struct InboxConnectionService<R>(pub R);

impl<R: super::ports::EmailUserRepo> InboxConnectionService<R> {
    pub async fn permits_connection(
        &self,
        actor: rox_user_id::user_id::RoxUserIdStr<'static>,
        professional: bool,
        provider: super::models::UserProvider,
        reconnect: Option<uuid::Uuid>,
    ) -> Result<bool, super::models::EmailErr> {
        if professional {
            return Ok(true);
        }
        let inboxes = self.0.user_accessible_inboxes(actor).await?;
        Ok(InboxConnectionFacts {
            professional,
            accessible_inboxes: count_countable_inboxes(inboxes.iter().map(|link| link.provider)),
            reconnecting: inboxes
                .iter()
                .any(|link| Some(link.id) == reconnect && link.provider == provider),
        }
        .permits_connection())
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::{
        models::{EmailErr, EmailFilter, EmailInboxDetails, Link, LinkLabel, UserProvider},
        ports::EmailUserRepo,
    };
    use chrono::Utc;
    use rox_user_id::{email::EmailStr, user_id::RoxUserIdStr};
    use uuid::Uuid;

    #[derive(Clone)]
    struct StubUserRepo(Vec<Link>);

    impl EmailUserRepo for StubUserRepo {
        async fn user_sender_filters(&self, _link_id: Uuid) -> Result<Vec<EmailFilter>, EmailErr> {
            Ok(Vec::new())
        }

        async fn user_accessible_inboxes(
            &self,
            _rox_id: RoxUserIdStr<'static>,
        ) -> Result<Vec<Link>, EmailErr> {
            Ok(self.0.clone())
        }

        async fn user_usable_inboxes(
            &self,
            rox_id: RoxUserIdStr<'static>,
        ) -> Result<Vec<Link>, EmailErr> {
            self.user_accessible_inboxes(rox_id).await
        }

        async fn user_labels_for_link(&self, _link_id: Uuid) -> Result<Vec<LinkLabel>, EmailErr> {
            Ok(Vec::new())
        }

        async fn user_inbox_details(
            &self,
            _rox_id: RoxUserIdStr<'static>,
        ) -> Result<Vec<EmailInboxDetails>, EmailErr> {
            Ok(Vec::new())
        }
    }

    fn actor() -> RoxUserIdStr<'static> {
        RoxUserIdStr::try_from("macro|user@example.com".to_owned()).unwrap()
    }

    fn sample_link(provider: UserProvider, address: &str) -> Link {
        let now = Utc::now();
        Link {
            id: Uuid::now_v7(),
            rox_id: actor(),
            fusionauth_user_id: Uuid::now_v7().to_string(),
            email_address: EmailStr::try_from(address.to_owned()).unwrap(),
            provider,
            is_sync_active: provider != UserProvider::Rox,
            is_primary: provider == UserProvider::Rox,
            created_at: now,
            updated_at: now,
        }
    }

    #[test]
    fn mixed_provider_limits_do_not_block_reconnect_or_incremental_consent() {
        let mut facts = InboxConnectionFacts {
            professional: false,
            accessible_inboxes: 2,
            reconnecting: false,
        };
        assert!(!facts.permits_connection());
        facts.reconnecting = true;
        assert!(facts.permits_connection());
        facts.reconnecting = false;
        facts.professional = true;
        assert!(facts.permits_connection());
        facts.professional = false;
        facts.accessible_inboxes = 1;
        assert!(facts.permits_connection());
    }

    #[test]
    fn native_rox_provider_is_excluded_from_external_inbox_counts() {
        assert!(!counts_toward_inbox_limit(UserProvider::Rox));
        assert!(counts_toward_inbox_limit(UserProvider::Gmail));
        assert!(counts_toward_inbox_limit(UserProvider::Outlook));
        assert!(counts_toward_inbox_limit(UserProvider::Imap));

        assert_eq!(count_countable_inboxes([UserProvider::Rox]), 0);
        assert_eq!(
            count_countable_inboxes([UserProvider::Rox, UserProvider::Gmail]),
            1
        );
        assert_eq!(
            count_countable_inboxes([
                UserProvider::Rox,
                UserProvider::Gmail,
                UserProvider::Outlook,
            ]),
            2
        );
        assert_eq!(count_countable_provider_tags(["ROX"]), 0);
        assert_eq!(count_countable_provider_tags(["ROX", "GMAIL"]), 1);
        assert_eq!(
            count_countable_provider_tags(["ROX", "GMAIL", "OUTLOOK"]),
            2
        );
        assert_eq!(count_countable_provider_tags(["ROX", "UNKNOWN"]), 1);
    }

    #[tokio::test]
    async fn native_rox_inbox_alone_allows_first_external_link_on_free_tier() {
        let rox = sample_link(UserProvider::Rox, "user@rox.one");
        let service = InboxConnectionService(StubUserRepo(vec![rox]));

        assert!(
            service
                .permits_connection(actor(), false, UserProvider::Gmail, None)
                .await
                .unwrap()
        );
        assert!(
            service
                .permits_connection(actor(), false, UserProvider::Outlook, None)
                .await
                .unwrap()
        );
    }

    #[tokio::test]
    async fn native_rox_inbox_plus_free_external_quota_blocks_next_external_link() {
        let rox = sample_link(UserProvider::Rox, "user@rox.one");
        let first_external = sample_link(UserProvider::Gmail, "first@example.com");
        let second_external = sample_link(UserProvider::Outlook, "second@example.com");

        let with_one_external =
            InboxConnectionService(StubUserRepo(vec![rox.clone(), first_external.clone()]));
        assert!(
            with_one_external
                .permits_connection(actor(), false, UserProvider::Outlook, None)
                .await
                .unwrap()
        );

        let at_external_quota = InboxConnectionService(StubUserRepo(vec![
            rox,
            first_external.clone(),
            second_external,
        ]));
        assert!(
            !at_external_quota
                .permits_connection(actor(), false, UserProvider::Gmail, None)
                .await
                .unwrap()
        );
        assert!(
            !at_external_quota
                .permits_connection(actor(), false, UserProvider::Outlook, None)
                .await
                .unwrap()
        );
        assert!(
            at_external_quota
                .permits_connection(actor(), false, UserProvider::Gmail, Some(first_external.id))
                .await
                .unwrap()
        );
    }

    #[tokio::test]
    async fn paid_multi_inbox_users_remain_unrestricted_past_free_quota() {
        let inboxes = vec![
            sample_link(UserProvider::Rox, "user@rox.one"),
            sample_link(UserProvider::Gmail, "first@example.com"),
            sample_link(UserProvider::Outlook, "second@example.com"),
            sample_link(UserProvider::Imap, "third@example.com"),
        ];
        let service = InboxConnectionService(StubUserRepo(inboxes));

        assert!(
            service
                .permits_connection(actor(), true, UserProvider::Gmail, None)
                .await
                .unwrap()
        );
        assert!(
            service
                .permits_connection(actor(), true, UserProvider::Outlook, None)
                .await
                .unwrap()
        );
    }
}
