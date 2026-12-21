use super::*;
use email_core::models::UserProvider;
use email_types::gmail::{SendAsAlias, SendAsVerificationStatus};
use rox_user_id::user_id::RoxUserIdStr;

fn link() -> Link {
    Link {
        id: Uuid::from_u128(1),
        rox_id: RoxUserIdStr::try_from_email("base@example.com").unwrap(),
        fusionauth_user_id: "grant".to_owned(),
        email_address: EmailStr::try_from("base@example.com".to_owned()).unwrap(),
        provider: UserProvider::Gmail,
        is_sync_active: true,
        is_primary: true,
        created_at: Default::default(),
        updated_at: Default::default(),
    }
}

fn alias(address: &str, status: Option<SendAsVerificationStatus>) -> SendAsAlias {
    SendAsAlias {
        send_as_email: address.to_owned(),
        verification_status: status,
        display_name: Some("Sender".to_owned()),
        signature: None,
        is_primary: None,
        is_default: None,
    }
}

#[test]
fn malformed_addresses_do_not_discard_healthy_aliases_or_change_verification() {
    let addresses = sender_addresses(
        &link(),
        vec![
            alias("invalid", Some(SendAsVerificationStatus::Accepted)),
            alias("base@example.com", None),
            alias(
                "resident@example.com",
                Some(SendAsVerificationStatus::Accepted),
            ),
            alias(
                "pending@example.com",
                Some(SendAsVerificationStatus::Pending),
            ),
            alias(
                "unknown@example.com",
                Some(SendAsVerificationStatus::Unknown),
            ),
            alias("also-invalid", None),
        ],
    );
    assert_eq!(
        addresses
            .iter()
            .map(|sender| sender.email_address.0.as_ref())
            .collect::<Vec<_>>(),
        vec![
            "base@example.com",
            "resident@example.com",
            "pending@example.com",
            "unknown@example.com"
        ]
    );
    assert_eq!(
        addresses
            .iter()
            .map(|sender| sender.verified)
            .collect::<Vec<_>>(),
        vec![true, true, false, false]
    );
    assert_eq!(addresses[1].display_name.as_deref(), Some("Sender"));
}

#[test]
fn an_entirely_malformed_catalog_is_empty_not_an_availability_error() {
    assert!(sender_addresses(&link(), vec![alias("invalid", None)]).is_empty());
}

struct PanickingTokenProvider;

impl GmailTokenProvider for PanickingTokenProvider {
    async fn fetch_gmail_access_token(&self, _link: &Link) -> Result<String, EmailErr> {
        panic!("non-Gmail links must not request a Gmail access token");
    }

    async fn fetch_gmail_access_token_no_cache(&self, _link: &Link) -> Result<String, EmailErr> {
        panic!("non-Gmail links must not request a Gmail access token");
    }
}

#[tokio::test]
async fn non_gmail_links_return_primary_sender_without_fetching_google_token() {
    let provider = GmailSenderProvider::new(
        gmail_client::GmailClient::without_watch(),
        PanickingTokenProvider,
    );
    for kind in [UserProvider::Rox, UserProvider::Outlook, UserProvider::Imap] {
        let mut inbox = link();
        inbox.provider = kind;
        inbox.email_address = EmailStr::try_from("owner@rox.one".to_owned()).unwrap();
        let senders = provider.send_as(&inbox, true).await.unwrap();
        assert_eq!(senders.len(), 1);
        assert_eq!(senders[0].email_address.0.as_ref(), "owner@rox.one");
        assert!(senders[0].verified);
    }
}
