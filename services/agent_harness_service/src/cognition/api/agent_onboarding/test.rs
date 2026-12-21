use super::*;
use agent_attribution::context::{Attribution, scope_attribution};
use rox_user_id::user_id::RoxUserIdStr;

#[tokio::test]
async fn only_personal_sessions_or_signed_mcp_can_start_a_run() {
    let mut user = RoxUserAuthentication {
        origin: CredentialOrigin::Session,
        agent_id: None,
        agent_via: None,
        routine_id: None,
        artifact_id: None,
        rox_user_id: RoxUserIdStr::try_from_email("agent-setup@example.com").unwrap(),
        user_context: Default::default(),
    };
    assert_eq!(caller(&user).unwrap(), OnboardingCaller::Window);
    user.origin = CredentialOrigin::UserApiKey;
    assert_eq!(caller(&user).unwrap(), OnboardingCaller::ExistingRunOnly);

    user.origin = CredentialOrigin::ScopedMacroApiJwt;
    user.agent_id = Some(bot_id::ROX_AI_BOT_ID);
    assert_eq!(caller(&user).unwrap_err().0, StatusCode::FORBIDDEN);
    for (scope, should_admit) in [(SessionScope::Generation, false), (SessionScope::Mcp, true)] {
        scope_attribution(
            Attribution {
                scope: Some(scope),
                ..Default::default()
            },
            async {
                assert_eq!(
                    caller(&user).ok(),
                    should_admit.then_some(OnboardingCaller::Mcp)
                );
            },
        )
        .await;
    }

    user.routine_id = Some(Uuid::nil());
    scope_attribution(
        Attribution {
            scope: Some(SessionScope::Mcp),
            ..Default::default()
        },
        async {
            assert_eq!(caller(&user).unwrap_err().0, StatusCode::FORBIDDEN);
        },
    )
    .await;
}
