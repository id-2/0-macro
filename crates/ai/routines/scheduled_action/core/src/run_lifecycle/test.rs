use ai_billing_core::DenyReason;
use anyhow::anyhow;

use super::*;

#[test]
fn only_a_run_whose_work_failed_counts_as_failed() {
    let ended = |error: anyhow::Error| RunStatus::of(&Err(error));

    assert_eq!(RunStatus::of(&Ok(())), RunStatus::Completed);
    assert_eq!(ended(anyhow!("the site is down")), RunStatus::Failed);
    assert_eq!(ended(AlreadyActed(Vec::new()).into()), RunStatus::Failed);

    assert_eq!(ended(RunHalted::ApprovalExpired.into()), RunStatus::Expired);
    assert_eq!(ended(RunHalted::NeedsLogin.into()), RunStatus::Expired);
    assert_eq!(
        ended(RunHalted::SpendCapReached.into()),
        RunStatus::LimitReached
    );
    assert_eq!(
        ended(AiAdmissionError::Denied(DenyReason::OverageLimitReached).into()),
        RunStatus::LimitReached
    );
    assert_eq!(
        ended(AiAdmissionError::Unavailable.into()),
        RunStatus::Cancelled
    );
    // The same refusals, when the agent's session answers with them.
    assert_eq!(
        ended(RoutineSessionError::Admission(AiAdmissionError::Unavailable).into()),
        RunStatus::Cancelled
    );
    assert_eq!(
        ended(SponsorshipDenied::from(SponsorshipPauseReason::ConsentExpired).into()),
        RunStatus::Expired
    );
    assert_eq!(
        ended(SponsorshipDenied::from(SponsorshipPauseReason::CeilingReached).into()),
        RunStatus::LimitReached
    );
    assert_eq!(
        ended(SponsorshipDenied::from(SponsorshipPauseReason::MissingConsent).into()),
        RunStatus::Cancelled
    );
}

#[test]
fn a_run_refused_for_a_disconnected_app_is_no_failure_of_its_work() {
    let refused = |error: RoutineAppsError| RunStatus::of(&Err(error.into()));
    let apps = || vec!["Notion".to_owned()];
    assert_eq!(
        refused(RoutineAppsError::NotConnected(apps())),
        RunStatus::Cancelled
    );
    assert_eq!(
        refused(RoutineAppsError::Unsupported(apps())),
        RunStatus::Failed
    );
}
