use super::*;

#[test]
fn an_unreachable_connected_app_is_a_bad_gateway_not_an_internal_error() {
    let response = CodeExecutionApiError(CodeModeError::ConnectedAppUnreachable).into_response();

    assert_eq!(response.status(), StatusCode::BAD_GATEWAY);
}

#[test]
fn an_agent_attributed_review_decision_is_forbidden() {
    let response = decode_user_decision(
        CredentialAttribution::Agent,
        &HeaderMap::new(),
        b"invalid JSON",
    )
    .err()
    .unwrap()
    .into_response();

    assert_eq!(response.status(), StatusCode::FORBIDDEN);
}

#[test]
fn a_code_execution_review_decision_is_forbidden_without_agent_attribution() {
    let headers = HeaderMap::from_iter([(
        axum::http::HeaderName::from_static(rox_authorization_inbound::CODE_EXECUTION_HEADER),
        axum::http::HeaderValue::from_static("execution"),
    )]);

    let response = decode_user_decision(CredentialAttribution::Person, &headers, b"invalid JSON")
        .err()
        .unwrap()
        .into_response();

    assert_eq!(response.status(), StatusCode::FORBIDDEN);
}

#[test]
fn a_person_can_decide_a_review() {
    let decision = decode_user_decision(
        CredentialAttribution::Person,
        &HeaderMap::new(),
        br#"{"action":"submit","revision":1,"items":[]}"#,
    );

    assert!(matches!(
        decision,
        Ok(ReviewDecision::Submit { revision: 1, .. })
    ));
}

#[test]
fn agent_runs_cannot_edit_submit_or_dismiss_a_review() {
    for body in [
        br#"{"action":"edit"}"#.as_slice(),
        br#"{"action":"submit","revision":1,"items":[]}"#.as_slice(),
        br#"{"action":"dismiss","revision":1,"items":[]}"#.as_slice(),
    ] {
        let response = decode_user_decision(CredentialAttribution::Agent, &HeaderMap::new(), body)
            .err()
            .unwrap()
            .into_response();

        assert_eq!(response.status(), StatusCode::FORBIDDEN);
    }
}

/// A routine code step running as its owner signs `routine_id` and no
/// `agent_id`; the token alone must refuse its decision.
#[test]
fn a_routine_owner_token_cannot_decide_a_review_without_the_marker() {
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

    let response = decode_user_decision(
        routine_step.attribution(),
        &HeaderMap::new(),
        br#"{"action":"submit","revision":1,"items":[]}"#,
    )
    .err()
    .unwrap()
    .into_response();

    assert_eq!(response.status(), StatusCode::FORBIDDEN);
}

#[test]
fn a_rate_limited_connected_app_is_too_many_requests_with_retry_after() {
    let response = CodeExecutionApiError(CodeModeError::ConnectedAppRateLimited {
        retry_after: Some(std::time::Duration::from_millis(1500)),
    })
    .into_response();

    assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(
        response.headers()[axum::http::header::RETRY_AFTER],
        "2",
        "Retry-After rounds up to whole seconds"
    );
}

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

#[tokio::test]
async fn a_personal_bots_review_is_decided_by_its_owner_in_person() {
    for (personal, in_person, decides) in [
        (true, true, true),
        (true, false, false),
        (false, false, true),
    ] {
        let checked =
            ensure_may_decide(&Sessions { personal }, Uuid::from_u128(1), in_person).await;
        assert_eq!(checked.is_ok(), decides, "{personal} {in_person}");
        if let Err(refused) = checked {
            assert_eq!(refused.into_response().status(), StatusCode::FORBIDDEN);
        }
    }
}

/// An account manager's credential authenticates as the person, but another
/// account's agent holds it: it can't decide the person's review.
#[test]
fn an_account_manager_cannot_decide_a_review() {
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

    for body in [
        br#"{"action":"edit"}"#.as_slice(),
        br#"{"action":"submit","revision":1,"items":[]}"#.as_slice(),
        br#"{"action":"dismiss","revision":1,"items":[]}"#.as_slice(),
    ] {
        let response = decode_user_decision(manager.attribution(), &HeaderMap::new(), body)
            .err()
            .unwrap()
            .into_response();
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
    }
}

/// CRM deletes only for the person's own session, so only that session's
/// card decision can approve a CRM deletion; their API key or token can't.
#[test]
fn only_the_persons_own_session_decides_as_their_card() {
    let credential = |origin| rox_authorization_core::models::RoxUserAuthentication {
        origin,
        agent_id: None,
        agent_via: None,
        routine_id: None,
        artifact_id: None,
        rox_user_id: rox_user_id::user_id::RoxUserIdStr::try_from_email("owner@example.com")
            .unwrap(),
        user_context: Default::default(),
    };
    use rox_authorization_core::models::CredentialOrigin;
    assert_eq!(
        card_caller(&credential(CredentialOrigin::Session)),
        CardCaller::PersonSession
    );
    for origin in [
        CredentialOrigin::UserApiKey,
        CredentialOrigin::RoxApiJwt,
        CredentialOrigin::ScopedMacroApiJwt,
    ] {
        assert_eq!(
            card_caller(&credential(origin)),
            CardCaller::OtherCredential
        );
    }
}
