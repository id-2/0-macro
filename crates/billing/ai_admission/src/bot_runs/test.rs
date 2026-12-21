use super::*;
use crate::DenyReason;

const ADMITTED: Uuid = Uuid::from_u128(1);
const UNREADABLE: Uuid = Uuid::from_u128(2);
const CONVERSATION: Uuid = Uuid::from_u128(3);

/// A chat allowance that is used up.
struct Exhausted;

impl AiAdmissionService for Exhausted {
    fn admit<'a>(&'a self, _: &'a RoxUserIdStr<'_>, _: AiFeature) -> AdmissionFuture<'a> {
        Box::pin(async { Err(AiAdmissionError::Denied(DenyReason::AllowanceExhausted)) })
    }
}

struct Runs;

#[async_trait::async_trait]
impl AdmittedRuns for Runs {
    async fn is_admitted(&self, run: Uuid) -> Result<bool, BotLimitError> {
        if run == UNREADABLE {
            return Err(BotLimitError::Internal(
                rootcause::report!("down").into_dynamic(),
            ));
        }
        Ok(run == ADMITTED)
    }
}

#[tokio::test]
async fn only_a_run_the_daily_limit_admitted_passes_an_exhausted_allowance() {
    let admission = BotRunAdmission::new(Arc::new(Exhausted), Arc::new(Runs));
    let user = RoxUserIdStr::try_from("macro|owner@example.com".to_owned()).unwrap();
    let denied = Err(AiAdmissionError::Denied(DenyReason::AllowanceExhausted));
    let admit = || admission.admit(&user, AiFeature::AgentSession);

    assert_eq!(in_session(ADMITTED, admit()).await, denied, "asked outside");
    assert_eq!(in_session(ADMITTED, async { admit().await }).await, Ok(()));
    assert_eq!(
        in_session(CONVERSATION, async { admit().await }).await,
        denied
    );
    assert_eq!(
        in_session(UNREADABLE, async { admit().await }).await,
        Err(AiAdmissionError::Unavailable)
    );
    assert_eq!(admit().await, denied);
}
