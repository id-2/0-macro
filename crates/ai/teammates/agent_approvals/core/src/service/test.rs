use super::fakes::*;
use super::*;
use crate::ports::ApprovalEventKind;
use agent_approval_events::AgentApprovalDanger;
use chrono::TimeDelta;

async fn ask(service: &AgentApprovalService) -> AgentApprovalState {
    match service
        .request(&user(AGENT), Ok(body(AgentApprovalDanger::Payment, vec![])))
        .await
        .unwrap()
    {
        Requested::Created(state) => state,
        Requested::Existing(state) => panic!("expected a new request, got {state:?}"),
    }
}

#[tokio::test]
async fn asking_creates_one_open_request_and_asking_again_returns_it() {
    let (service, fakes) = service();
    let created = ask(&service).await;
    assert_eq!(
        created,
        AgentApprovalState {
            request_id: created.request_id,
            status: ApprovalStatus::Open,
            danger: AgentApprovalDanger::Payment,
            expires_at: start() + TimeDelta::hours(1),
            answered_at: None,
            used_at: None,
        }
    );
    let stored = fakes.requests.lock().unwrap()[0].clone();
    assert_eq!(stored.team, TEAM);
    assert_eq!(stored.purpose, "Pay the $40 invoice from Example Hosting?");
    // Naming nobody asks the agent's responsible human.
    assert_eq!(stored.addressed_to, vec![user(OWNER)]);

    let again = service
        .request(&user(AGENT), Ok(body(AgentApprovalDanger::Payment, vec![])))
        .await
        .unwrap();
    assert_eq!(again, Requested::Existing(created.clone()));

    // Another danger is another ask.
    let other = service
        .request(
            &user(AGENT),
            Ok(body(AgentApprovalDanger::SendMoney, vec![TEAMMATE.into()])),
        )
        .await
        .unwrap();
    assert!(matches!(other, Requested::Created(_)));
    assert_eq!(fakes.requests.lock().unwrap().len(), 2);
    assert_eq!(fakes.events.lock().unwrap().len(), 2);

    // Once the open request lapses, asking again makes a new one.
    *fakes.now.lock().unwrap() = start() + TimeDelta::hours(2);
    let renewed = service
        .request(&user(AGENT), Ok(body(AgentApprovalDanger::Payment, vec![])))
        .await
        .unwrap();
    let Requested::Created(renewed) = renewed else {
        panic!("expected a new request after expiry");
    };
    assert_ne!(renewed.request_id, created.request_id);
}

#[tokio::test]
async fn asking_needs_an_admitted_agent_in_the_channel_and_addressees_in_it() {
    let (service, fakes) = service();

    // A person, or any other non-agent caller, is no agent.
    let refused = service
        .request(&user(OWNER), Ok(body(AgentApprovalDanger::Payment, vec![])))
        .await;
    assert_eq!(refused, Err(ApprovalError::InvalidAgent));

    // People outside the channel cannot be asked.
    let refused = service
        .request(
            &user(AGENT),
            Ok(body(AgentApprovalDanger::Payment, vec![OUTSIDER.into()])),
        )
        .await;
    assert_eq!(refused, Err(ApprovalError::Invalid));

    // A channel the agent is not in does not exist for it.
    fakes
        .participants
        .lock()
        .unwrap()
        .retain(|participant| participant != AGENT);
    let refused = service
        .request(&user(AGENT), Ok(body(AgentApprovalDanger::Payment, vec![])))
        .await;
    assert_eq!(refused, Err(ApprovalError::NotFound));

    // A malformed body is refused after admission, and nothing was stored.
    let refused = service
        .request(&user(AGENT), Err(ApprovalError::Invalid))
        .await;
    assert_eq!(refused, Err(ApprovalError::Invalid));
    let mut empty = body(AgentApprovalDanger::Payment, vec![]);
    empty.purpose = "   ".into();
    assert_eq!(
        service.request(&user(AGENT), Ok(empty)).await,
        Err(ApprovalError::Invalid)
    );
    assert!(fakes.requests.lock().unwrap().is_empty());
}

#[tokio::test]
async fn an_addressed_person_approves_and_the_agent_uses_it_once() {
    let (service, fakes) = service();
    let created = ask(&service).await;
    let request = created.request_id;

    let card = service.state(&user(OWNER), request).await.unwrap();
    assert!(card.can_answer);
    // A teammate in the channel sees the card but may not answer it.
    let card = service.state(&user(TEAMMATE), request).await.unwrap();
    assert!(!card.can_answer);
    assert_eq!(
        service
            .answer(&user(TEAMMATE), request, Answer::Approve)
            .await,
        Err(ApprovalError::Forbidden)
    );
    // Someone outside the channel cannot see it at all.
    assert_eq!(
        service.state(&user(OUTSIDER), request).await,
        Err(ApprovalError::NotFound)
    );

    // Not approved yet: the agent cannot act.
    assert_eq!(
        service
            .use_approval(
                &user(AGENT),
                request,
                Ok(UseApprovalBody {
                    danger: AgentApprovalDanger::Payment
                })
            )
            .await,
        Err(ApprovalError::NotApproved)
    );

    let approved = service
        .answer(&user(OWNER), request, Answer::Approve)
        .await
        .unwrap();
    assert_eq!(
        approved,
        ApprovalRequestState {
            status: ApprovalStatus::Approved,
            answered_by: Some(user(OWNER)),
            answered_at: Some(start()),
            expires_at: start() + TimeDelta::hours(1),
            can_answer: false,
        }
    );
    // Approving again returns the card; declining now conflicts.
    assert_eq!(
        service.answer(&user(OWNER), request, Answer::Approve).await,
        Ok(approved)
    );
    assert_eq!(
        service.answer(&user(OWNER), request, Answer::Decline).await,
        Err(ApprovalError::NotOpen)
    );
    assert_eq!(
        *fakes.events.lock().unwrap(),
        vec![
            (ApprovalEventKind::Created, request),
            (ApprovalEventKind::Answered, request),
        ]
    );

    // The approval covers only the danger asked about.
    assert_eq!(
        service
            .use_approval(
                &user(AGENT),
                request,
                Ok(UseApprovalBody {
                    danger: AgentApprovalDanger::SendMoney
                })
            )
            .await,
        Err(ApprovalError::DangerMismatch)
    );

    *fakes.now.lock().unwrap() = start() + TimeDelta::minutes(5);
    let used = service
        .use_approval(
            &user(AGENT),
            request,
            Ok(UseApprovalBody {
                danger: AgentApprovalDanger::Payment,
            }),
        )
        .await
        .unwrap();
    assert_eq!(used.status, ApprovalStatus::Approved);
    assert_eq!(used.used_at, Some(start() + TimeDelta::minutes(5)));
    assert_eq!(
        service
            .use_approval(
                &user(AGENT),
                request,
                Ok(UseApprovalBody {
                    danger: AgentApprovalDanger::Payment
                })
            )
            .await,
        Err(ApprovalError::AlreadyUsed)
    );
    assert_eq!(service.agent_request(&user(AGENT), request).await, Ok(used));
}

#[tokio::test]
async fn a_declined_request_cannot_be_used() {
    let (service, _) = service();
    let request = ask(&service).await.request_id;
    let declined = service
        .answer(&user(OWNER), request, Answer::Decline)
        .await
        .unwrap();
    assert_eq!(declined.status, ApprovalStatus::Declined);
    assert_eq!(
        service.answer(&user(OWNER), request, Answer::Approve).await,
        Err(ApprovalError::NotOpen)
    );
    assert_eq!(
        service
            .use_approval(
                &user(AGENT),
                request,
                Ok(UseApprovalBody {
                    danger: AgentApprovalDanger::Payment
                })
            )
            .await,
        Err(ApprovalError::NotApproved)
    );
}

#[tokio::test]
async fn requests_and_approvals_expire_after_an_hour() {
    let (service, fakes) = service();
    let unanswered = ask(&service).await.request_id;
    *fakes.now.lock().unwrap() = start() + TimeDelta::hours(1);
    assert_eq!(
        service.state(&user(OWNER), unanswered).await.unwrap(),
        ApprovalRequestState {
            status: ApprovalStatus::Expired,
            answered_by: None,
            answered_at: None,
            expires_at: start() + TimeDelta::hours(1),
            can_answer: false,
        }
    );
    assert_eq!(
        service
            .answer(&user(OWNER), unanswered, Answer::Approve)
            .await,
        Err(ApprovalError::NotOpen)
    );
    assert_eq!(
        service
            .use_approval(
                &user(AGENT),
                unanswered,
                Ok(UseApprovalBody {
                    danger: AgentApprovalDanger::Payment
                })
            )
            .await,
        Err(ApprovalError::Expired)
    );

    // An approval left unused past the hour no longer authorizes.
    *fakes.now.lock().unwrap() = start() + TimeDelta::hours(2);
    let approved = ask(&service).await.request_id;
    service
        .answer(&user(OWNER), approved, Answer::Approve)
        .await
        .unwrap();
    *fakes.now.lock().unwrap() = start() + TimeDelta::hours(3);
    assert_eq!(
        service
            .use_approval(
                &user(AGENT),
                approved,
                Ok(UseApprovalBody {
                    danger: AgentApprovalDanger::Payment
                })
            )
            .await,
        Err(ApprovalError::Expired)
    );
}

#[tokio::test]
async fn an_addressed_person_who_leaves_the_channel_cannot_answer() {
    let (service, fakes) = service();
    let request = ask(&service).await.request_id;
    fakes
        .participants
        .lock()
        .expect("participants")
        .retain(|participant| participant != OWNER);

    assert_eq!(
        service.answer(&user(OWNER), request, Answer::Approve).await,
        Err(ApprovalError::NotFound)
    );
    let stored = service
        .agent_request(&user(AGENT), request)
        .await
        .expect("read");
    assert_eq!(stored.status, ApprovalStatus::Open);
    assert_eq!(stored.answered_at, None);
}

#[tokio::test]
async fn an_agent_cannot_spend_another_agents_approval() {
    let (service, fakes) = service();
    let request = ask(&service).await.request_id;
    service
        .answer(&user(OWNER), request, Answer::Approve)
        .await
        .expect("approve");
    fakes.requests.lock().expect("requests")[0].agent = user("macro|other-agent@example.test");

    assert_eq!(
        service
            .use_approval(
                &user(AGENT),
                request,
                Ok(UseApprovalBody {
                    danger: AgentApprovalDanger::Payment,
                }),
            )
            .await,
        Err(ApprovalError::NotFound)
    );
    assert_eq!(fakes.requests.lock().expect("requests")[0].used_at, None);
}

#[tokio::test]
async fn only_the_asking_agent_reads_its_request() {
    let (service, fakes) = service();
    let request = ask(&service).await.request_id;
    fakes.requests.lock().unwrap()[0].agent = user("macro|other-agent@example.test");
    assert_eq!(
        service.agent_request(&user(AGENT), request).await,
        Err(ApprovalError::NotFound)
    );
}

#[tokio::test]
async fn delivery_marks_each_committed_event_delivered_once() {
    let (service, fakes) = service();
    let request = ask(&service).await.request_id;
    service
        .answer(&user(OWNER), request, Answer::Approve)
        .await
        .unwrap();
    assert_eq!(service.deliver_events().await, Ok(2));
    assert_eq!(fakes.delivered.lock().unwrap().len(), 2);
    assert_eq!(service.deliver_events().await, Ok(0));
}

mod approval_model {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Fault {
        None,
        UnaddressedAnswer,
        OutsideChannelAnswer,
        ForeignAgent,
        WrongDanger,
        UnapprovedSpend,
        AnswerAfterExpiry,
        SpendAfterExpiry,
        DoubleAnswer,
        DoubleSpend,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Violation {
        AnswererNotAddressed,
        AnswererOutsideChannel,
        ForeignAgent,
        WrongDanger,
        SpendWithoutApproval,
        AnswerAfterExpiry,
        SpendAfterExpiry,
        MultipleAnswers,
        MultipleSpends,
    }

    #[derive(Debug, Default)]
    struct Coverage {
        states: usize,
        transitions: usize,
        conflicting_answers: bool,
        overlapping_spends: bool,
        expiry_during_answer: bool,
        expiry_during_spend: bool,
        successful_spend: bool,
    }

    #[derive(Debug)]
    struct Counterexample {
        violation: Violation,
        path: Vec<Action>,
    }

    // Independent finite specification, not the service or database implementation.
    // One existing request, two overlapping operations, a monotonic expiry boundary,
    // fixed actor permissions and danger classes. Begin is the service-side check;
    // Commit is the atomic persistence step. No external action is executed here.
    use std::collections::{HashSet, VecDeque};

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    enum Decision {
        Approve,
        Decline,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    enum Human {
        AddressedMember,
        OtherMember,
        AddressedOutsider,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    enum Agent {
        Owner,
        Other,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    enum Danger {
        Requested,
        Other,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    enum Intent {
        Answer(Human, Decision),
        Spend(Agent, Danger),
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Action {
        Begin(usize, Intent),
        Commit(usize),
        Expire,
    }

    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
    struct State {
        answer: Option<Decision>,
        expired: bool,
        spent: bool,
        pending: [Option<Intent>; 2],
    }

    fn actions() -> Vec<Action> {
        let mut actions = vec![Action::Expire];

        for worker in 0..2 {
            actions.push(Action::Commit(worker));

            for human in [
                Human::AddressedMember,
                Human::OtherMember,
                Human::AddressedOutsider,
            ] {
                for decision in [Decision::Approve, Decision::Decline] {
                    actions.push(Action::Begin(worker, Intent::Answer(human, decision)));
                }
            }

            for agent in [Agent::Owner, Agent::Other] {
                for danger in [Danger::Requested, Danger::Other] {
                    actions.push(Action::Begin(worker, Intent::Spend(agent, danger)));
                }
            }
        }

        actions
    }

    fn begin_allowed(state: State, intent: Intent, fault: Fault) -> bool {
        if state.expired {
            return false;
        }

        match intent {
            Intent::Answer(human, _) => {
                let addressed = human != Human::OtherMember || fault == Fault::UnaddressedAnswer;
                let member =
                    human != Human::AddressedOutsider || fault == Fault::OutsideChannelAnswer;
                addressed && member && state.answer.is_none()
            }
            Intent::Spend(agent, danger) => {
                let owns = agent == Agent::Owner || fault == Fault::ForeignAgent;
                let matches = danger == Danger::Requested || fault == Fault::WrongDanger;
                let approved =
                    state.answer == Some(Decision::Approve) || fault == Fault::UnapprovedSpend;
                owns && matches && approved && !state.spent
            }
        }
    }

    // Only successful writes return a committed intent. Refusals and repeated
    // answers do not change the durable state; a losing request clears its slot.
    fn step(state: State, action: Action, fault: Fault) -> (State, Option<Intent>) {
        let mut next = state;
        let mut committed = None;

        match action {
            Action::Expire => next.expired = true,
            Action::Begin(worker, intent) => {
                if next.pending[worker].is_none() && begin_allowed(state, intent, fault) {
                    next.pending[worker] = Some(intent);
                }
            }
            Action::Commit(worker) => {
                if let Some(intent) = next.pending[worker].take() {
                    let allowed = match intent {
                        Intent::Answer(_, _) => {
                            (!state.expired || fault == Fault::AnswerAfterExpiry)
                                && (state.answer.is_none() || fault == Fault::DoubleAnswer)
                        }
                        Intent::Spend(_, danger) => {
                            (!state.expired || fault == Fault::SpendAfterExpiry)
                                && (state.answer == Some(Decision::Approve)
                                    || fault == Fault::UnapprovedSpend)
                                && (!state.spent || fault == Fault::DoubleSpend)
                                && (danger == Danger::Requested || fault == Fault::WrongDanger)
                        }
                    };

                    if allowed {
                        match intent {
                            Intent::Answer(_, decision) => next.answer = Some(decision),
                            Intent::Spend(_, _) => next.spent = true,
                        }
                        committed = Some(intent);
                    }
                }
            }
        }

        (next, committed)
    }

    // Check the contract on successful writes, independently of admission
    // guards. Checking every edge (including ones leading to a visited state)
    // is essential: a repeated spend can leave exactly the same durable state.
    fn violation(before: State, committed: Intent) -> Option<Violation> {
        match committed {
            Intent::Answer(human, _) => {
                if human == Human::OtherMember {
                    return Some(Violation::AnswererNotAddressed);
                }
                if human == Human::AddressedOutsider {
                    return Some(Violation::AnswererOutsideChannel);
                }
                if before.expired {
                    return Some(Violation::AnswerAfterExpiry);
                }
                if before.answer.is_some() {
                    return Some(Violation::MultipleAnswers);
                }
            }
            Intent::Spend(agent, danger) => {
                if agent != Agent::Owner {
                    return Some(Violation::ForeignAgent);
                }
                if danger != Danger::Requested {
                    return Some(Violation::WrongDanger);
                }
                if before.answer != Some(Decision::Approve) {
                    return Some(Violation::SpendWithoutApproval);
                }
                if before.expired {
                    return Some(Violation::SpendAfterExpiry);
                }
                if before.spent {
                    return Some(Violation::MultipleSpends);
                }
            }
        }

        None
    }

    fn explore(fault: Fault) -> Result<Coverage, Counterexample> {
        let initial = State::default();
        let mut visited = HashSet::from([initial]);
        let mut queue = VecDeque::from([(initial, Vec::new())]);
        let actions = actions();
        let mut coverage = Coverage::default();

        // Breadth-first exploration to exhaustion gives a shortest counterexample
        // in modeled actions. No time limits, random seeds or depth cutoffs.
        while let Some((state, path)) = queue.pop_front() {
            coverage.states += 1;

            match state.pending {
                [Some(Intent::Answer(_, a)), Some(Intent::Answer(_, b))] if a != b => {
                    coverage.conflicting_answers = true;
                }
                [Some(Intent::Spend(_, _)), Some(Intent::Spend(_, _))] => {
                    coverage.overlapping_spends = true;
                }
                _ => {}
            }

            if state.expired {
                coverage.expiry_during_answer |= state
                    .pending
                    .iter()
                    .any(|intent| matches!(intent, Some(Intent::Answer(_, _))));
                coverage.expiry_during_spend |= state
                    .pending
                    .iter()
                    .any(|intent| matches!(intent, Some(Intent::Spend(_, _))));
            }

            for &action in &actions {
                let (next, committed) = step(state, action, fault);
                coverage.transitions += 1;

                if let Some(intent) = committed {
                    if let Some(violation) = violation(state, intent) {
                        let mut path = path.clone();
                        path.push(action);
                        return Err(Counterexample { violation, path });
                    }

                    coverage.successful_spend |= matches!(intent, Intent::Spend(_, _));
                }

                if visited.insert(next) {
                    let mut path = path.clone();
                    path.push(action);
                    queue.push_back((next, path));
                }
            }
        }

        Ok(coverage)
    }

    #[test]
    fn all_reachable_approval_states_preserve_the_rules() {
        let coverage = explore(Fault::None).expect("reference model violates its contract");
        assert!(coverage.states > 0);
        assert!(coverage.transitions > coverage.states);
        assert!(coverage.conflicting_answers);
        assert!(coverage.overlapping_spends);
        assert!(coverage.expiry_during_answer);
        assert!(coverage.expiry_during_spend);
        assert!(coverage.successful_spend);
        eprintln!("{coverage:?}");
    }

    #[test]
    fn retries_and_declined_requests_do_not_commit_again() {
        let decline = Intent::Answer(Human::AddressedMember, Decision::Decline);
        let (pending, _) = step(State::default(), Action::Begin(0, decline), Fault::None);
        let (declined, committed) = step(pending, Action::Commit(0), Fault::None);
        assert_eq!(committed, Some(decline));

        for intent in [
            decline,
            Intent::Answer(Human::AddressedMember, Decision::Approve),
            Intent::Spend(Agent::Owner, Danger::Requested),
        ] {
            let (after_retry, committed) = step(declined, Action::Begin(0, intent), Fault::None);
            assert_eq!(after_retry, declined);
            assert_eq!(committed, None);
        }

        let approval = Intent::Answer(Human::AddressedMember, Decision::Approve);
        let (pending, _) = step(State::default(), Action::Begin(0, approval), Fault::None);
        let (approved, committed) = step(pending, Action::Commit(0), Fault::None);
        assert_eq!(committed, Some(approval));

        let (after_retry, committed) = step(approved, Action::Begin(0, approval), Fault::None);
        assert_eq!(after_retry, approved);
        assert_eq!(committed, None);
    }

    #[test]
    fn intentionally_broken_rules_have_reproducible_counterexamples() {
        for (fault, expected) in [
            (Fault::UnaddressedAnswer, Violation::AnswererNotAddressed),
            (
                Fault::OutsideChannelAnswer,
                Violation::AnswererOutsideChannel,
            ),
            (Fault::ForeignAgent, Violation::ForeignAgent),
            (Fault::WrongDanger, Violation::WrongDanger),
            (Fault::UnapprovedSpend, Violation::SpendWithoutApproval),
            (Fault::AnswerAfterExpiry, Violation::AnswerAfterExpiry),
            (Fault::SpendAfterExpiry, Violation::SpendAfterExpiry),
            (Fault::DoubleAnswer, Violation::MultipleAnswers),
            (Fault::DoubleSpend, Violation::MultipleSpends),
        ] {
            let error = explore(fault).expect_err("broken rule must be found");
            assert_eq!(error.violation, expected, "{fault:?}");
            assert!(!error.path.is_empty());

            // Replay the exact shortest trace, not just its printed representation.
            let mut state = State::default();
            let mut replayed = None;
            for (index, action) in error.path.iter().copied().enumerate() {
                let (next, committed) = step(state, action, fault);
                if let Some(intent) = committed
                    && let Some(found) = violation(state, intent)
                {
                    assert_eq!(index + 1, error.path.len());
                    replayed = Some(found);
                }
                state = next;
            }
            assert_eq!(replayed, Some(expected));
            eprintln!("{fault:?}: {:?}", error.path);
        }
    }
}
