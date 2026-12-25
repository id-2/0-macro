use super::*;
use agent_attribution::context::{Attribution, scope_attribution};

const USER: &str = "macro|user@example.com";
const PINNED: Uuid = Uuid::from_u128(1);
const UNPINNED: Uuid = Uuid::from_u128(2);

/// Knows [`PINNED`] and [`UNPINNED`], and can't read any other session.
struct Sessions;

#[async_trait::async_trait]
impl PinnedSessions for Sessions {
    async fn is_pinned(&self, session: Uuid) -> Result<bool, rootcause::Report> {
        match session {
            PINNED => Ok(true),
            UNPINNED => Ok(false),
            _ => Err(rootcause::report!("no such session")),
        }
    }
}

async fn admit(feature: AiFeature) -> Result<(), AiAdmissionError> {
    let admission = PinnedSessionAdmission::new(
        Arc::new(crate::DisabledAiAdmissionService),
        Arc::new(Sessions),
    );
    let user = RoxUserIdStr::parse_from_str(USER).unwrap();
    admission.admit(&user, feature).await
}

fn code_of(session: Uuid) -> Attribution {
    Attribution {
        session_id: Some(session),
        ..Attribution::default()
    }
}

#[tokio::test]
async fn a_pinned_sessions_code_and_tools_reach_no_other_model() {
    for feature in [
        AiFeature::ImageGeneration,
        AiFeature::DynamicCompletionsApi,
        AiFeature::AgentSession,
    ] {
        assert_eq!(
            scope_attribution(code_of(PINNED), admit(feature)).await,
            Err(AiAdmissionError::ProcessingPinned)
        );
        assert_eq!(
            called_by_session(PINNED, admit(feature)).await,
            Err(AiAdmissionError::ProcessingPinned)
        );
    }
    assert!(!AiAdmissionError::ProcessingPinned.is_retryable());
}

#[tokio::test]
async fn a_pinned_session_still_searches_the_web() {
    assert_eq!(
        called_by_session(PINNED, admit(AiFeature::WebSearch)).await,
        Ok(())
    );
}

#[tokio::test]
async fn people_and_unpinned_sessions_are_admitted() {
    assert_eq!(admit(AiFeature::ImageGeneration).await, Ok(()));
    assert_eq!(
        scope_attribution(code_of(UNPINNED), admit(AiFeature::ImageGeneration)).await,
        Ok(())
    );
    assert_eq!(
        called_by_session(UNPINNED, admit(AiFeature::ImageGeneration)).await,
        Ok(())
    );
}

#[tokio::test]
async fn an_unreadable_pin_refuses_the_work() {
    assert_eq!(
        called_by_session(Uuid::from_u128(3), admit(AiFeature::ImageGeneration)).await,
        Err(AiAdmissionError::Unavailable)
    );
}
