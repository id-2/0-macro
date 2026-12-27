//! The background run of a personal bot is admitted by its owner's daily limit,
//! whatever is left of their chat allowance.

use ai_admission::{
    bot_limit::BotLimitError,
    bot_runs::{AdmittedRuns, BotRunAdmission},
};

use super::*;

/// The daily limit admitted the run of one session.
struct AdmittedRun(AgentSessionId);

#[async_trait::async_trait]
impl AdmittedRuns for AdmittedRun {
    async fn is_admitted(&self, run: rox_uuid::Uuid) -> Result<bool, BotLimitError> {
        Ok(run == self.0.as_uuid())
    }
}

#[tokio::test]
async fn an_exhausted_allowance_stops_a_conversation_and_not_an_admitted_run() {
    let repo = InMemoryAgentSessionRepo::new();
    let owner = || Owner::User(sender());
    let run = session(&repo, BotId::TEST_A, "in-memory", owner()).await;
    let conversation = session(&repo, BotId::TEST_A, "in-memory", owner()).await;
    let allowance = Arc::new(AdmissionMock {
        failure: Mutex::new(Some(denied())),
        ..Default::default()
    });
    let admission = BotRunAdmission::new(allowance.clone(), Arc::new(AdmittedRun(run)));
    let service = harness_sharing_repo(repo.clone()).with_session_funding(
        agent_api_keys_core::SessionFunding::new(
            Arc::new(agent_api_keys_core::NoAgentKeys),
            Arc::new(admission),
        ),
    );
    let deliver = async |id| {
        service.inner.busy.admit(id);
        let command = HarnessCommand::Deliver(action(AgentAction::Compact));
        service.execute_here(id, command).await
    };

    assert_eq!(deliver(run).await.unwrap(), CommandOutcome::Queued);
    let stored = repo.get(run).await.unwrap();
    service.inner.admit_session(&stored).await.unwrap();
    assert!(allowance.calls.lock().unwrap().is_empty());

    let refused = deliver(conversation).await;
    assert!(matches!(refused, Err(HarnessError::Admission(error)) if error == denied()));
    let stored = repo.get(conversation).await.unwrap();
    let refused = service.inner.admit_session(&stored).await;
    assert!(matches!(refused, Err(HarnessError::Admission(error)) if error == denied()));
}
