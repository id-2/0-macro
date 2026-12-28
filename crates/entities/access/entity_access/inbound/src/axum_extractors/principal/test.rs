use super::*;
use crate::axum_extractors::test_support::{BotAccessCall, FakeEntityAccessService};
use entity_access_core::models::{
    AccessLevel, EditAccessLevel, EntityPermission, MemberParticipantRole, ParticipantRole,
};
use model_user::UserContext;
use rox_authorization_core::models::{
    AccountManagerCredential, AccountManagerScope, AccountManagerVia, CredentialOrigin,
    RoxUserAuthentication, ScopeSet,
};

#[tokio::test]
async fn signed_agent_uses_owner_scope_and_preserves_both_identities() {
    let service =
        FakeEntityAccessService::new(None).with_bot_permission(EntityPermission::ChannelRole {
            role: ParticipantRole::Member,
        });
    let agent_id = bot_id::ROX_NEW_BOT_ID;
    let owner = "macro|owner@example.com".to_string().try_into().unwrap();
    let principal = RoxAuthorization::User(RoxUserAuthentication {
        origin: rox_authorization_core::models::CredentialOrigin::RoxApiJwt,
        agent_id: Some(agent_id),
        agent_via: None,
        routine_id: None,
        artifact_id: None,
        rox_user_id: owner,
        user_context: UserContext {
            user_id: "macro|owner@example.com".into(),
            fusion_user_id: "fusion-owner".into(),
            organization_id: Some(42),
            permissions: None,
        },
    });
    let receipt = message_sender_entity_access_receipt::<MemberParticipantRole>(
        &service,
        &principal,
        "channel-id",
        EntityType::Channel,
    )
    .await
    .unwrap();

    assert_eq!(receipt.get_authenticated_bot().unwrap().bot_id(), agent_id);
    assert_eq!(
        receipt.acting_user_id().unwrap().as_ref(),
        "macro|owner@example.com"
    );
    assert_eq!(
        service.bot_calls(),
        vec![BotAccessCall {
            bot_id: agent_id,
            scope: BotAccessScope::User {
                user_id: "macro|owner@example.com".to_string().try_into().unwrap(),
                user_org_id: Some(42),
            },
            entity_id: "channel-id".into(),
            entity_type: EntityType::Channel,
        }]
    );
}

#[tokio::test]
async fn signed_agent_cannot_send_without_owner_access() {
    let service = FakeEntityAccessService::new(None);
    let principal = RoxAuthorization::User(RoxUserAuthentication {
        origin: rox_authorization_core::models::CredentialOrigin::RoxApiJwt,
        agent_id: Some(bot_id::ROX_NEW_BOT_ID),
        agent_via: None,
        routine_id: None,
        artifact_id: None,
        rox_user_id: "macro|owner@example.com".to_string().try_into().unwrap(),
        user_context: UserContext {
            user_id: "macro|owner@example.com".into(),
            fusion_user_id: "fusion-owner".into(),
            organization_id: None,
            permissions: None,
        },
    });
    assert!(matches!(
        message_sender_entity_access_receipt::<MemberParticipantRole>(
            &service,
            &principal,
            "channel-id",
            EntityType::Channel,
        )
        .await,
        Err(AccessError::Unauthorized)
    ));
}

#[tokio::test]
async fn signed_agent_does_not_change_caller_identity_for_existing_messages() {
    let service = FakeEntityAccessService::new(Some(AccessLevel::Edit));
    let principal = RoxAuthorization::User(RoxUserAuthentication {
        origin: rox_authorization_core::models::CredentialOrigin::RoxApiJwt,
        agent_id: Some(bot_id::ROX_NEW_BOT_ID),
        agent_via: None,
        routine_id: None,
        artifact_id: None,
        rox_user_id: "macro|owner@example.com".to_string().try_into().unwrap(),
        user_context: UserContext {
            user_id: "macro|owner@example.com".into(),
            fusion_user_id: "fusion-owner".into(),
            organization_id: Some(42),
            permissions: None,
        },
    });
    let receipt = principal_entity_access_receipt::<EditAccessLevel>(
        &service,
        &principal,
        "document-id",
        EntityType::Document,
    )
    .await
    .unwrap();
    assert_eq!(
        receipt.get_authenticated_user().unwrap().as_ref(),
        "macro|owner@example.com"
    );
    assert!(receipt.get_authenticated_bot().is_err());
    assert!(service.bot_calls().is_empty());
}

/// An account manager holding `scope`, acting for the person.
fn manager(scope: AccountManagerScope) -> RoxAuthorization {
    RoxAuthorization::User(RoxUserAuthentication {
        origin: CredentialOrigin::AccountManager(AccountManagerCredential {
            grant_id: uuid::Uuid::from_u128(1),
            manager_user_id: "macro|manager@example.com".to_string().try_into().unwrap(),
            scopes: ScopeSet::of(&[scope]),
            via: AccountManagerVia::Delegated,
        }),
        agent_id: None,
        agent_via: None,
        routine_id: None,
        artifact_id: None,
        rox_user_id: "macro|owner@example.com".to_string().try_into().unwrap(),
        user_context: UserContext {
            user_id: "macro|owner@example.com".into(),
            fusion_user_id: "fusion-owner".into(),
            organization_id: Some(42),
            permissions: None,
        },
    })
}

/// The person can edit every parent here, so only the grant decides.
#[tokio::test]
async fn an_account_manager_reaches_only_the_parents_its_grant_covers() {
    use AccountManagerScope::*;
    let service = FakeEntityAccessService::new(Some(AccessLevel::Edit));
    for scope in [Channels, Documents, Tasks, MailRead] {
        for (entity_type, covering) in [
            (EntityType::Channel, &[Channels][..]),
            (EntityType::Document, &[Documents, Tasks][..]),
            (EntityType::Initiative, &[][..]),
            (EntityType::CrmCompany, &[][..]),
            (EntityType::CrmContact, &[][..]),
            (EntityType::Call, &[][..]),
        ] {
            let principal = manager(scope);
            let read = principal_entity_access_receipt::<EditAccessLevel>(
                &service,
                &principal,
                "parent-id",
                entity_type,
            )
            .await;
            let sent = message_sender_entity_access_receipt::<EditAccessLevel>(
                &service,
                &principal,
                "parent-id",
                entity_type,
            )
            .await;
            let covered = covering.contains(&scope);
            assert_eq!(read.is_ok(), covered, "{scope:?} reads {entity_type:?}");
            assert_eq!(sent.is_ok(), covered, "{scope:?} sends to {entity_type:?}");
        }
    }
}
