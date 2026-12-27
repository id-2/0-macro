use super::*;

#[test]
fn refusals_answer_with_the_status_the_buttons_branch_on() {
    let status = |error| ToolApprovalApiError(error).into_response().status();
    assert_eq!(status(ToolApprovalError::NotFound), StatusCode::NOT_FOUND);
    assert_eq!(status(ToolApprovalError::NotPending), StatusCode::CONFLICT);
    assert_eq!(status(ToolApprovalError::NotOwner), StatusCode::FORBIDDEN);
    assert_eq!(
        status(ToolApprovalError::NeedsPerson),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        status(ToolApprovalError::NobodyToRemember),
        StatusCode::UNPROCESSABLE_ENTITY
    );
}

#[test]
fn the_wire_speaks_snake_case() {
    let request: AnswerToolApprovalRequest =
        serde_json::from_value(serde_json::json!({ "answer": "deny" })).unwrap();
    assert_eq!(ApprovalAnswer::from(request.answer), ApprovalAnswer::Deny);
    let request: AnswerToolApprovalRequest =
        serde_json::from_value(serde_json::json!({ "answer": "approve_and_remember" })).unwrap();
    assert_eq!(
        ApprovalAnswer::from(request.answer),
        ApprovalAnswer::ApproveAndRemember
    );
    let response = AnswerToolApprovalResponse {
        status: ToolApprovalStatus::Cancelled.into(),
    };
    assert_eq!(
        serde_json::to_value(response).unwrap(),
        serde_json::json!({ "status": "cancelled" })
    );
}

#[test]
fn an_agent_cannot_approve_a_held_call() {
    let response = refuse_program_approval(
        ToolApprovalAnswerDto::Approve,
        CredentialAttribution::Agent,
        &HeaderMap::new(),
    )
    .unwrap_err()
    .into_response();

    assert_eq!(response.status(), StatusCode::FORBIDDEN);
}

#[test]
fn an_agent_can_deny_a_held_call() {
    let result = refuse_program_approval(
        ToolApprovalAnswerDto::Deny,
        CredentialAttribution::Agent,
        &HeaderMap::new(),
    );

    assert!(result.is_ok());
}

#[test]
fn both_agent_run_markers_refuse_approvals_but_allow_denial_and_cancellation() {
    let execution_headers = HeaderMap::from_iter([(
        axum::http::HeaderName::from_static(rox_authorization_inbound::CODE_EXECUTION_HEADER),
        axum::http::HeaderValue::from_static("execution"),
    )]);

    for (attributed, headers) in [
        (CredentialAttribution::Agent, HeaderMap::new()),
        (CredentialAttribution::Person, execution_headers),
    ] {
        for answer in [
            ToolApprovalAnswerDto::Approve,
            ToolApprovalAnswerDto::ApproveAndRemember,
        ] {
            let response = refuse_program_approval(answer, attributed, &headers)
                .unwrap_err()
                .into_response();
            assert_eq!(response.status(), StatusCode::FORBIDDEN);
        }
        for answer in [ToolApprovalAnswerDto::Deny, ToolApprovalAnswerDto::Cancel] {
            assert!(refuse_program_approval(answer, attributed, &headers).is_ok());
        }
    }
}

#[test]
fn a_person_can_approve_or_remember_a_held_call() {
    for answer in [
        ToolApprovalAnswerDto::Approve,
        ToolApprovalAnswerDto::ApproveAndRemember,
    ] {
        assert!(
            refuse_program_approval(answer, CredentialAttribution::Person, &HeaderMap::new())
                .is_ok()
        );
    }
}

/// A routine code step running as its owner signs `routine_id` and no
/// `agent_id`; the token alone must refuse its approval.
#[test]
fn a_routine_owner_token_cannot_approve_a_held_call_without_the_marker() {
    let routine_step = rox_authorization_core::models::RoxUserAuthentication {
        origin: rox_authorization_core::models::CredentialOrigin::RoxApiJwt,
        agent_id: None,
        agent_via: None,
        routine_id: Some(Uuid::from_u128(0x7001)),
        artifact_id: None,
        rox_user_id: rox_user_id::user_id::RoxUserIdStr::try_from_email("owner@example.com")
            .unwrap(),
        user_context: Default::default(),
    };

    for answer in [
        ToolApprovalAnswerDto::Approve,
        ToolApprovalAnswerDto::ApproveAndRemember,
    ] {
        let response =
            refuse_program_approval(answer, routine_step.attribution(), &HeaderMap::new())
                .unwrap_err()
                .into_response();
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
    }
}

<<<<<<< HEAD
/// Stands in for the sessions of a personal bot, or of any other agent.
struct Sessions {
    personal: bool,
}

impl PersonalBotSessions for Sessions {
    fn ensure_may_answer(
        &self,
        _: AgentSessionId,
        in_person: bool,
    ) -> std::pin::Pin<Box<dyn Future<Output = agent_session_core::error::Result<()>> + Send + '_>>
    {
        Box::pin(async move {
            if self.personal && !in_person {
                return Err(AgentSessionError::Forbidden);
            }
            Ok(())
        })
    }
}

/// The owner's API key approves what an ordinary agent asks. What a personal
/// bot asks is answered in the owner's own session; a key may only stop the wait.
#[tokio::test]
async fn an_api_key_does_not_answer_a_personal_bot() {
    use rox_authorization_core::models::{CredentialOrigin, RoxUserAuthentication};
    let owner = |origin| RoxUserAuthentication {
        origin,
        agent_id: None,
        agent_via: None,
        routine_id: None,
        artifact_id: None,
        rox_user_id: rox_user_id::user_id::RoxUserIdStr::try_from_email("owner@example.com")
            .unwrap(),
        user_context: Default::default(),
    };
    let session = AgentSessionId::new_from_uuid(Uuid::from_u128(1));
    let headers = HeaderMap::new();

    for (personal, origin, answers) in [
        (true, CredentialOrigin::Session, true),
        (true, CredentialOrigin::UserApiKey, false),
        (true, CredentialOrigin::RoxApiJwt, false),
        (false, CredentialOrigin::UserApiKey, true),
    ] {
        let caller = owner(origin);
        for answer in [
            ToolApprovalAnswerDto::Approve,
            ToolApprovalAnswerDto::ApproveAndRemember,
            ToolApprovalAnswerDto::Deny,
            ToolApprovalAnswerDto::Cancel,
        ] {
            let checked =
                ensure_may_answer(&Sessions { personal }, session, answer, &caller, &headers).await;
            let expected = answers || matches!(answer, ToolApprovalAnswerDto::Cancel);
            assert_eq!(
                checked.is_ok(),
                expected,
                "{personal} {caller:?} {answer:?}"
            );
            if let Err(refused) = checked {
                assert_eq!(refused.status(), StatusCode::FORBIDDEN);
            }
        }
||||||| 969dd62ca1
=======
/// An account manager's credential authenticates as the person, but another
/// account's agent holds it: it may deny or cancel a held call, never approve
/// one.
#[test]
fn an_account_manager_cannot_approve_a_held_call() {
    let manager = rox_authorization_core::models::RoxUserAuthentication {
        origin: rox_authorization_core::models::CredentialOrigin::AccountManager(
            rox_authorization_core::models::AccountManagerCredential {
                grant_id: Uuid::from_u128(0xA11),
                manager_user_id: rox_user_id::user_id::RoxUserIdStr::try_from_email(
                    "agent@example.com",
                )
                .unwrap(),
                via: rox_authorization_core::models::AccountManagerVia::LegacyKey,
                scopes: rox_authorization_core::models::ScopeSet::ALL,
            },
        ),
        agent_id: None,
        agent_via: None,
        routine_id: None,
        artifact_id: None,
        rox_user_id: rox_user_id::user_id::RoxUserIdStr::try_from_email("owner@example.com")
            .unwrap(),
        user_context: Default::default(),
    };

    for answer in [
        ToolApprovalAnswerDto::Approve,
        ToolApprovalAnswerDto::ApproveAndRemember,
    ] {
        let response = refuse_program_approval(answer, manager.attribution(), &HeaderMap::new())
            .unwrap_err()
            .into_response();
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
    }
    for answer in [ToolApprovalAnswerDto::Deny, ToolApprovalAnswerDto::Cancel] {
        assert!(refuse_program_approval(answer, manager.attribution(), &HeaderMap::new()).is_ok());
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
    }
}
