use super::*;
use crate::sponsorship::{
    ConfirmSponsorshipRequest, RevokeSponsorshipRequest, SponsorshipPauseReason, SponsorshipStatus,
};

#[tokio::test]
async fn enforced_paid_schedule_requires_owner_session_consent_and_pauses_on_scope_change_or_revoke()
 {
    let (service, repo) = service_with_sponsorship(true);
    let created = service
        .create_action(&user_principal(), configuration(false))
        .await
        .unwrap();
    let id = created.id.unwrap();
    // Creating an enabled paid schedule pauses it until confirmed.
    assert!(!created.enabled);

    let err = service
        .set_enabled(edit_receipt(id), true, Requester::Person)
        .await
        .unwrap_err();
    assert!(matches!(
        err.downcast_ref::<ActionPolicyError>(),
        Some(ActionPolicyError::SponsorshipPaused(
            SponsorshipPauseReason::MissingConsent
        ))
    ));

    // Only the responsible user in their own direct session may view/confirm/revoke.
    for req in [Requester::Program] {
        assert!(matches!(
            service
                .view_sponsorship(owner_receipt(id), req)
                .await
                .unwrap_err()
                .downcast_ref::<ActionPolicyError>(),
            Some(ActionPolicyError::SponsorshipSessionRequired)
        ));
        assert!(matches!(
            service
                .confirm_sponsorship(
                    owner_receipt(id),
                    req,
                    ConfirmSponsorshipRequest {
                        ceiling_micro_usd: 2_500_000,
                        ends_at: None,
                        scope_digest: None,
                    }
                )
                .await
                .unwrap_err()
                .downcast_ref::<ActionPolicyError>(),
            Some(ActionPolicyError::SponsorshipSessionRequired)
        ));
        assert!(matches!(
            service
                .revoke_sponsorship(owner_receipt(id), req, RevokeSponsorshipRequest::default())
                .await
                .unwrap_err()
                .downcast_ref::<ActionPolicyError>(),
            Some(ActionPolicyError::SponsorshipSessionRequired)
        ));
    }

    let unconfirmed = service
        .view_sponsorship(owner_receipt(id), Requester::Person)
        .await
        .unwrap();
    assert!(unconfirmed.requires_paid_sponsorship);
    assert_eq!(unconfirmed.status, SponsorshipStatus::Unconfirmed);
    assert_eq!(
        unconfirmed.pause_reason,
        Some(SponsorshipPauseReason::MissingConsent)
    );

    repo.set_membership(
        Some(Uuid::from_u128(10)),
        3,
        Some(Uuid::from_u128(20)),
        true,
    );

    let confirmed = service
        .confirm_sponsorship(
            owner_receipt(id),
            Requester::Person,
            ConfirmSponsorshipRequest {
                ceiling_micro_usd: 5_000_000,
                ends_at: None,
                scope_digest: None,
            },
        )
        .await
        .unwrap();
    assert_eq!(confirmed.status, SponsorshipStatus::Confirmed);
    assert_eq!(confirmed.terms_version, Some(1));
    assert_eq!(confirmed.membership_generation, 3);
    assert_eq!(confirmed.confirmed_membership_generation, Some(3));
    assert!(confirmed.pause_reason.is_none());

    let enabled = service
        .set_enabled(edit_receipt(id), true, Requester::Person)
        .await
        .unwrap();
    assert!(enabled.enabled);

    // Modifying the paid action pauses the schedule because confirmed scope changed.
    let mut modified_cfg = configuration(false);
    modified_cfg.task = json!({"model": "gpt-5", "prompt": "summarize", "user_prompt": "updated"});
    let updated = service
        .update_action(edit_receipt(id), update(modified_cfg), Requester::Person)
        .await
        .unwrap();
    assert!(!updated.enabled);
    let after_scope_change = service
        .view_sponsorship(owner_receipt(id), Requester::Person)
        .await
        .unwrap();
    assert_eq!(after_scope_change.status, SponsorshipStatus::Paused);
    assert_eq!(
        after_scope_change.pause_reason,
        Some(SponsorshipPauseReason::ScopeChanged)
    );

    // The terms on a page opened before the change can no longer be agreed to.
    let stale = service
        .confirm_sponsorship(
            owner_receipt(id),
            Requester::Person,
            ConfirmSponsorshipRequest {
                ceiling_micro_usd: 10_000_000,
                ends_at: None,
                scope_digest: Some(confirmed.scope_digest.clone()),
            },
        )
        .await
        .unwrap_err();
    assert!(matches!(
        stale.downcast_ref::<ActionPolicyError>(),
        Some(ActionPolicyError::UpdateConflict)
    ));

    // Re-confirm under immutable terms_version 2, then revoke.
    let reconfirmed = service
        .confirm_sponsorship(
            owner_receipt(id),
            Requester::Person,
            ConfirmSponsorshipRequest {
                ceiling_micro_usd: 10_000_000,
                ends_at: None,
                scope_digest: Some(after_scope_change.scope_digest),
            },
        )
        .await
        .unwrap();
    assert_eq!(reconfirmed.terms_version, Some(2));
    assert_eq!(reconfirmed.status, SponsorshipStatus::Confirmed);

    service
        .set_enabled(edit_receipt(id), true, Requester::Person)
        .await
        .unwrap();

    let revoked = service
        .revoke_sponsorship(
            owner_receipt(id),
            Requester::Person,
            RevokeSponsorshipRequest {
                reason: Some("no longer needed".to_owned()),
            },
        )
        .await
        .unwrap();
    assert_eq!(revoked.status, SponsorshipStatus::Revoked);
    assert_eq!(
        revoked.pause_reason,
        Some(SponsorshipPauseReason::ConsentRevoked)
    );
    assert!(!stored_actions(&service)[0].enabled);
}
