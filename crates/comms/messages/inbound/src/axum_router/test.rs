mod access;

use super::*;
use rox_authorization_core::models::{
    AccountManagerCredential, AccountManagerScope, AccountManagerVia, RoxUserAuthentication,
    ScopeSet,
};

fn person(origin: CredentialOrigin) -> RoxAuthorization {
    let id = "macro|owner@example.com";
    RoxAuthorization::User(RoxUserAuthentication {
        origin,
        agent_id: None,
        agent_via: None,
        routine_id: None,
        artifact_id: None,
        rox_user_id: id.to_string().try_into().unwrap(),
        user_context: model_user::UserContext {
            user_id: id.into(),
            fusion_user_id: "fusion-owner".into(),
            organization_id: None,
            permissions: None,
        },
    })
}

fn manager(scopes: &[AccountManagerScope]) -> RoxAuthorization {
    person(CredentialOrigin::AccountManager(AccountManagerCredential {
        grant_id: Uuid::from_u128(1),
        manager_user_id: "macro|manager@example.com".to_string().try_into().unwrap(),
        scopes: ScopeSet::of(scopes),
        via: AccountManagerVia::Delegated,
    }))
}

fn attachment(kind: &str) -> NewAttachment {
    NewAttachment {
        entity_type: kind.into(),
        entity_id: "item".into(),
        width: None,
        height: None,
    }
}

/// The kinds of mention left, or `None` when the message is refused.
fn kept(principal: &RoxAuthorization, mentions: &[&str], attached: &[&str]) -> Option<Vec<String>> {
    let mut mentions: Vec<_> = mentions
        .iter()
        .map(|kind| SimpleMention {
            entity_type: (*kind).into(),
            entity_id: "item".into(),
        })
        .collect();
    let attached: Vec<_> = attached.iter().map(|kind| attachment(kind)).collect();
    hold_references_to_grant(principal, &mut mentions, &attached).ok()?;
    Some(mentions.into_iter().map(|m| m.entity_type).collect())
}

/// A post shares what it mentions and attaches with the channel's members.
#[test]
fn an_account_managers_message_shares_nothing_outside_its_grant() {
    use AccountManagerScope::*;
    let kinds = ["user", "date", "channel", "document", "thread", "database"];
    let channels = manager(&[Channels]);

    assert_eq!(
        kept(&channels, &kinds, &[]).unwrap(),
        ["user", "date", "channel"]
    );
    assert_eq!(
        kept(&manager(&[Channels, Documents]), &kinds, &["document"]).unwrap(),
        ["user", "date", "channel", "document"]
    );
    assert_eq!(kept(&channels, &[], &["static/image"]), Some(vec![]));
    for kind in ["document", "email", "calendar_event", "call", "database"] {
        assert_eq!(kept(&channels, &[], &[kind]), None, "{kind}");
    }
}

#[test]
fn a_persons_own_message_keeps_every_reference() {
    let kinds = ["user", "document", "thread", "crm_company"];
    let session = person(CredentialOrigin::Session);
    assert_eq!(kept(&session, &kinds, &["call"]).unwrap(), kinds);
}
