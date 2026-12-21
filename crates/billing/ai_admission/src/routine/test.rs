use super::*;
use agent_attribution::context::{Attribution, RoutineRun, capture, scope_attribution};
use rox_uuid::Uuid;
use std::sync::Mutex;

const USER: &str = "macro|user@example.com";
const ROUTINE: Uuid = Uuid::from_u128(7);

/// Answers with what it holds, and counts how often it was asked.
struct Consents(Mutex<(Result<(), AiAdmissionError>, usize)>);

impl RoutineConsents for Consents {
    fn check(&self, run: RoutineRun) -> AdmissionFuture<'_> {
        assert_eq!((run.routine_id, run.step), (ROUTINE, Some(0)));
        let mut state = self.0.lock().unwrap();
        state.1 += 1;
        let answer = state.0;
        Box::pin(async move { answer })
    }
}

fn admission(
    answer: Result<(), AiAdmissionError>,
) -> (Arc<RoutineConsentAdmission>, Arc<Consents>) {
    let consents = Arc::new(Consents(Mutex::new((answer, 0))));
    let admission = RoutineConsentAdmission::new(
        Arc::new(crate::DisabledAiAdmissionService),
        consents.clone(),
    );
    (Arc::new(admission), consents)
}

async fn admit(admission: &RoutineConsentAdmission) -> Result<(), AiAdmissionError> {
    let user = RoxUserIdStr::parse_from_str(USER).unwrap();
    admission.admit(&user, AiFeature::Chat).await
}

fn routine_step() -> Attribution {
    Attribution {
        routine_id: Some(ROUTINE),
        routine_run: Some(RoutineRun {
            routine_id: ROUTINE,
            run_id: Uuid::from_u128(8),
            root_id: ROUTINE,
            step: Some(0),
        }),
        ..Attribution::default()
    }
}

#[tokio::test]
async fn a_routine_step_spends_only_under_consent() {
    let refused = AiAdmissionError::RoutineConsent;
    let (without, _) = admission(Err(refused));
    assert_eq!(
        scope_attribution(routine_step(), admit(&without)).await,
        Err(refused)
    );
    assert!(!refused.is_retryable());

    let (with, _) = admission(Ok(()));
    assert_eq!(
        scope_attribution(routine_step(), admit(&with)).await,
        Ok(())
    );

    let (unreadable, _) = admission(Err(AiAdmissionError::Unavailable));
    assert_eq!(
        scope_attribution(routine_step(), admit(&unreadable)).await,
        Err(AiAdmissionError::Unavailable)
    );
}

#[tokio::test]
async fn consent_revoked_during_a_step_stops_its_next_call() {
    let (admission, consents) = admission(Ok(()));
    scope_attribution(routine_step(), async {
        assert_eq!(admit(&admission).await, Ok(()));
        consents.0.lock().unwrap().0 = Err(AiAdmissionError::RoutineConsent);
        assert_eq!(
            admit(&admission).await,
            Err(AiAdmissionError::RoutineConsent)
        );
    })
    .await;
}

#[tokio::test]
async fn free_ai_needs_no_consent() {
    let (admission, consents) = admission(Err(AiAdmissionError::RoutineConsent));
    let user = RoxUserIdStr::parse_from_str(USER).unwrap();
    // `admit` reads the run when it is called, so call it inside the scope.
    let free = scope_attribution(routine_step(), async {
        admission.admit(&user, AiFeature::AgentModeChoice).await
    });
    assert_eq!(free.await, Ok(()));
    assert_eq!(consents.0.lock().unwrap().1, 0);
}

#[tokio::test]
async fn people_and_dry_runs_are_never_asked_for_consent() {
    let (admission, consents) = admission(Err(AiAdmissionError::RoutineConsent));
    assert_eq!(admit(&admission).await, Ok(()));
    let dry_run = Attribution {
        routine_run: None,
        ..routine_step()
    };
    assert_eq!(scope_attribution(dry_run, admit(&admission)).await, Ok(()));
    assert_eq!(consents.0.lock().unwrap().1, 0);
}

#[tokio::test]
async fn work_a_step_leaves_running_still_needs_its_consent() {
    let (admission, _) = admission(Err(AiAdmissionError::RoutineConsent));
    let left = scope_attribution(routine_step(), async {
        let admission = admission.clone();
        tokio::spawn(capture(async move { admit(&admission).await }))
    })
    .await;
    assert_eq!(left.await.unwrap(), Err(AiAdmissionError::RoutineConsent));
}

#[tokio::test]
async fn a_host_without_routine_requests_refuses_one() {
    let admission = RoutineConsentAdmission::new(
        Arc::new(crate::DisabledAiAdmissionService),
        Arc::new(NoRoutineRequests),
    );
    assert_eq!(
        scope_attribution(routine_step(), admit(&admission)).await,
        Err(AiAdmissionError::RoutineConsent)
    );
    assert_eq!(admit(&admission).await, Ok(()));
}
