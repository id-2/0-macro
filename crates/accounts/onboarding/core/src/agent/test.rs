use super::*;

fn run() -> Run {
    Run::pending(
        "macro@example.com".to_string(),
        Client::Claude,
        Capability::Cloud,
        Utc::now(),
    )
}

#[test]
fn browser_can_open_a_waiting_run_but_only_the_connected_agent_starts_it() {
    let mut run = run();
    assert_eq!(run.next_step(false), Some(Step::Connect));
    run.start(false, true, None, None);
    assert_eq!(run.state, RunState::Waiting);
    run.start(true, false, None, None);
    assert_eq!(run.state, RunState::Waiting);
    assert_eq!(run.next_step(true), Some(Step::Prompt));
    run.start(true, true, None, None);
    assert_eq!(run.state, RunState::Active);
    assert_eq!(run.completed_steps(true), [Step::Connect, Step::Prompt]);
    assert_eq!(run.next_step(true), Some(Step::Memory));
}

#[test]
fn progress_is_ordered_and_retries_do_not_advance_twice() {
    let mut run = run();
    run.start(true, true, None, None);
    let now = run.updated_at;
    assert_eq!(
        run.advance("macro@example.com", AdvanceStep::History, now),
        Err(RunError::OutOfOrder)
    );
    for step in [
        AdvanceStep::Memory,
        AdvanceStep::History,
        AdvanceStep::Connections,
        AdvanceStep::Workspace,
        AdvanceStep::Complete,
    ] {
        assert_eq!(run.advance("macro@example.com", step, now), Ok(true));
        assert_eq!(run.advance("macro@example.com", step, now), Ok(false));
    }
    assert_eq!(run.state, RunState::Complete);
    assert_eq!(run.next_step(true), None);
}

#[test]
fn wrong_owner_expiry_and_freeze_precede_progress_writes() {
    let mut run = run();
    run.start(true, true, None, None);
    let now = run.updated_at;
    assert_eq!(
        run.advance("different@example.com", AdvanceStep::Memory, now),
        Err(RunError::NotFound)
    );
    assert_eq!(
        run.advance("macro@example.com", AdvanceStep::Memory, now + INACTIVITY),
        Err(RunError::Expired)
    );
    run.rollback_started_at = Some(now);
    assert_eq!(
        run.advance("macro@example.com", AdvanceStep::Memory, now),
        Err(RunError::RollbackInProgress)
    );
    assert_eq!(run.completed_steps(true), [Step::Connect, Step::Prompt]);
}

#[test]
fn actual_progress_renews_inactivity_but_a_retry_does_not() {
    let mut run = run();
    run.start(true, true, None, None);
    let almost_expired = run.updated_at + INACTIVITY - TimeDelta::seconds(1);
    assert_eq!(
        run.advance("macro@example.com", AdvanceStep::Memory, almost_expired),
        Ok(true)
    );
    let almost_expired_again = almost_expired + INACTIVITY - TimeDelta::seconds(1);
    assert_eq!(
        run.advance(
            "macro@example.com",
            AdvanceStep::Memory,
            almost_expired_again
        ),
        Ok(false)
    );
    assert_eq!(
        run.advance(
            "macro@example.com",
            AdvanceStep::History,
            almost_expired_again + TimeDelta::seconds(1)
        ),
        Err(RunError::Expired)
    );
}
