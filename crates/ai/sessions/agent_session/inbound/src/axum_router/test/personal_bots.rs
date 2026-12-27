//! At a personal bot an API key is a program, whatever it is elsewhere.

use super::tool_actions::{Controls, FakeEntityAccessService};
use super::*;
use agent_session_core::model::PrompterKind;
use entity_access_core::models::AccessLevel;

/// Takes the bearer for the user it names, as their session or, after
/// `key:`, as their API key.
#[derive(Clone)]
struct SessionOrKey;

impl JwtValidator for SessionOrKey {
    fn validate_credential(
        &self,
        jwt: &str,
    ) -> Result<rox_authorization_core::models::ValidatedCredential, Report<RoxAuthorizationError>>
    {
        let key = jwt.strip_prefix("key:");
        let mut credential = FakeJwtValidator.validate_credential(key.unwrap_or(jwt))?;
        if key.is_some() {
            credential.origin = rox_authorization_core::models::CredentialOrigin::UserApiKey;
        }
        Ok(credential)
    }
}

fn authorization() -> RoxAuthorizationState<impl RoxAuthorizationService> {
    RoxAuthorizationState::new(Arc::new(RoxAuthorizationServiceImpl::new(
        SessionOrKey,
        InternalAuthConfig {
            api_key: "test-key".into(),
            default_user_id: None,
        },
        SelfBotAuthorizer,
        NoUserApiKeyAuthorizer,
    )))
}

async fn send(
    controls: &Arc<Controls>,
    bearer: &str,
    method: &str,
    path: &str,
    body: serde_json::Value,
) -> StatusCode {
    let router: Router = agent_session_control_router(AgentSessionControlState::new(
        controls.clone(),
        Arc::new(FakeEntityAccessService {
            access_level: Some(AccessLevel::Owner),
        }),
        authorization(),
    ));
    let request = Request::builder()
        .method(method)
        .uri(format!("/{}{path}", AgentSessionId::TEST_A))
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::AUTHORIZATION, format!("Bearer {bearer}"))
        .body(Body::from(body.to_string()))
        .unwrap();
    router.oneshot(request).await.unwrap().status()
}

fn controls(personal: bool) -> Arc<Controls> {
    Arc::new(Controls {
        personal,
        ..Controls::default()
    })
}

#[tokio::test]
async fn a_keys_prompt_or_edit_is_the_owners_word_for_no_personal_bot() {
    let key = format!("key:{OWNER}");
    for (personal, bearer, prompter) in [
        (true, OWNER, PrompterKind::User),
        (true, key.as_str(), PrompterKind::Program),
        (false, key.as_str(), PrompterKind::User),
    ] {
        let controls = controls(personal);
        let prompt = serde_json::json!({"type": "prompt", "prompt": "Send it"});
        assert_eq!(
            send(&controls, bearer, "POST", "/control", prompt).await,
            StatusCode::OK
        );
        let queued = format!("/queue/{}", Uuid::from_u128(1));
        let edit = serde_json::json!({"prompt": "Send it to all"});
        assert_eq!(
            send(&controls, bearer, "PUT", &queued, edit).await,
            StatusCode::NO_CONTENT
        );
        assert_eq!(*controls.prompters.lock().unwrap(), [prompter, prompter]);
    }
}

#[tokio::test]
async fn a_key_answers_nothing_a_personal_bot_asks() {
    let key = format!("key:{OWNER}");
    for (personal, bearer, status) in [
        (true, OWNER, StatusCode::OK),
        (true, key.as_str(), StatusCode::FORBIDDEN),
        (false, key.as_str(), StatusCode::OK),
    ] {
        for answer in [
            serde_json::json!({
                "type": "respondToPermission", "requestId": "permission",
                "answer": { "kind": "selected", "optionId": "allow" },
            }),
            serde_json::json!({
                "type": "respondElicitation", "requestId": 0, "action": "accept",
            }),
        ] {
            let controls = controls(personal);
            assert_eq!(
                send(&controls, bearer, "POST", "/control", answer).await,
                status,
                "personal: {personal}, {bearer}"
            );
        }
    }
}

#[tokio::test]
async fn a_key_opens_a_personal_bots_session_as_a_program() {
    let key = format!("key:{OWNER}");
    for (personal, bearer, prompter) in [
        (true, OWNER, PrompterKind::User),
        (true, key.as_str(), PrompterKind::Program),
        (false, key.as_str(), PrompterKind::User),
    ] {
        let opener = Arc::new(RecordingOpener::default());
        let mut bots = OneBotDirectory::managed_agent();
        bots.facts.personal = personal;
        let router: Router = agent_session_create_router(CreateSessionState::new(
            opener.clone(),
            Arc::new(bots),
            Arc::new(RecordingRequester::default()),
            Arc::new(RecordingControls::default()),
            authorization(),
            NonUserOwners::Disabled,
        ));
        let body = serde_json::json!({"botId": BotId::TEST_A.as_uuid(), "prompt": "Send it"});

        let response = router.oneshot(as_user(bearer, body.to_string())).await;

        let response = response.unwrap();
        assert_eq!(response.status(), StatusCode::CREATED);
        {
            let managed = opener.managed.lock().unwrap();
            assert_eq!(managed[0].prompt.as_ref().unwrap().prompter, prompter);
        }
        // Rox chooses a personal bot's model and doesn't say which.
        let body = axum::body::to_bytes(response.into_body(), 8192).await;
        let body: serde_json::Value = serde_json::from_slice(&body.unwrap()).unwrap();
        let model = body["session"]
            .get("model")
            .and_then(|model| model.as_str());
        assert_eq!(model, (!personal).then_some("claude"));
    }
}
