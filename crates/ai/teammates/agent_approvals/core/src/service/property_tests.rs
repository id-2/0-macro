//! Generated sequential approval histories against the real service, with the
//! existing in-memory ports. The oracle describes the public policy separately.
use super::{fakes::*, *};
use crate::ports::ApprovalEventKind;
use agent_approval_events::AgentApprovalDanger;
use chrono::TimeDelta;
use proptest::{
    prelude::*,
    test_runner::{RngSeed, TestCaseResult},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Person {
    Owner,
    Teammate,
    Outsider,
}

impl Person {
    fn index(self) -> usize {
        match self {
            Self::Owner => 0,
            Self::Teammate => 1,
            Self::Outsider => 2,
        }
    }

    fn id(self) -> &'static str {
        match self {
            Self::Owner => OWNER,
            Self::Teammate => TEAMMATE,
            Self::Outsider => OUTSIDER,
        }
    }
}

const PEOPLE: [Person; 3] = [Person::Owner, Person::Teammate, Person::Outsider];

#[derive(Clone, Copy, Debug)]
enum Action {
    Answer {
        request: usize,
        person: Person,
        answer: Answer,
    },
    Use {
        request: usize,
        danger: AgentApprovalDanger,
        agent: bool,
    },
    Membership(Person, bool),
    Admission(bool),
    Advance(i64),
    Deliver,
}

fn person() -> impl Strategy<Value = Person> {
    prop::sample::select(PEOPLE.to_vec())
}

fn danger() -> impl Strategy<Value = AgentApprovalDanger> {
    prop_oneof![
        Just(AgentApprovalDanger::Payment),
        Just(AgentApprovalDanger::SendMoney)
    ]
}

fn action() -> impl Strategy<Value = Action> {
    prop_oneof![
        5 => (0usize..2, person(), any::<bool>()).prop_map(|(request, person, approve)| Action::Answer {
            request, person, answer: if approve { Answer::Approve } else { Answer::Decline },
        }),
        5 => (0usize..2, danger(), any::<bool>()).prop_map(|(request, danger, agent)| Action::Use { request, danger, agent }),
        2 => (person(), any::<bool>()).prop_map(|(person, present)| Action::Membership(person, present)),
        1 => any::<bool>().prop_map(Action::Admission),
        1 => prop::sample::select(vec![0, 1, 60, 300, 3599, 3600, 7200]).prop_map(Action::Advance),
        1 => Just(Action::Deliver),
    ]
}

/// The two independent requests share a channel but have different addressees
/// and dangers. Only identities and the clock come from the harness.
struct ExpectedRequest {
    id: Uuid,
    addressed: Person,
    danger: AgentApprovalDanger,
    deadline: DateTime<Utc>,
    decision: Option<(Answer, DateTime<Utc>)>,
    used: Option<DateTime<Utc>>,
}

impl ExpectedRequest {
    fn status(&self, now: DateTime<Utc>) -> ApprovalStatus {
        match self.decision {
            Some((Answer::Approve, _)) => ApprovalStatus::Approved,
            Some((Answer::Decline, _)) => ApprovalStatus::Declined,
            None if now >= self.deadline => ApprovalStatus::Expired,
            None => ApprovalStatus::Open,
        }
    }

    fn card(&self, person: Person, now: DateTime<Utc>) -> ApprovalRequestState {
        ApprovalRequestState {
            status: self.status(now),
            answered_by: self.decision.map(|_| user(self.addressed.id())),
            answered_at: self.decision.map(|(_, at)| at),
            expires_at: self.deadline,
            can_answer: self.decision.is_none() && now < self.deadline && person == self.addressed,
        }
    }

    fn agent_state(&self, now: DateTime<Utc>) -> AgentApprovalState {
        AgentApprovalState {
            request_id: self.id,
            status: self.status(now),
            danger: self.danger,
            expires_at: self.deadline,
            answered_at: self.decision.map(|(_, at)| at),
            used_at: self.used,
        }
    }
}

async fn run_history(actions: &[Action]) -> TestCaseResult {
    let (service, fakes) = service();
    let mut now = start();
    let mut members = [true, true, false];
    let mut admitted = true;
    let mut requests = Vec::new();
    let mut events = Vec::new();
    let mut delivered = 0;

    for (addressed, danger, addressees) in [
        (Person::Owner, AgentApprovalDanger::Payment, vec![]),
        (
            Person::Teammate,
            AgentApprovalDanger::SendMoney,
            vec![TEAMMATE.into()],
        ),
    ] {
        let result = service
            .request(&user(AGENT), Ok(body(danger, addressees)))
            .await;
        let Ok(Requested::Created(created)) = result else {
            return Err(TestCaseError::fail(format!(
                "expected a new request: {result:?}"
            )));
        };
        let expected = ExpectedRequest {
            id: created.request_id,
            addressed,
            danger,
            deadline: start() + TimeDelta::hours(1),
            decision: None,
            used: None,
        };
        prop_assert_eq!(created, expected.agent_state(now));
        events.push((ApprovalEventKind::Created, expected.id));
        requests.push(expected);
    }
    prop_assert_ne!(requests[0].id, requests[1].id);

    for (step, action) in actions.iter().copied().enumerate() {
        match action {
            Action::Answer {
                request,
                person,
                answer,
            } => {
                let expected = &mut requests[request];
                let outcome = if !members[person.index()] {
                    Err(ApprovalError::NotFound)
                } else if person != expected.addressed {
                    Err(ApprovalError::Forbidden)
                } else if let Some((previous, _)) = expected.decision {
                    if previous == answer {
                        Ok(expected.card(person, now))
                    } else {
                        Err(ApprovalError::NotOpen)
                    }
                } else if now >= expected.deadline {
                    Err(ApprovalError::NotOpen)
                } else {
                    expected.decision = Some((answer, now));
                    events.push((ApprovalEventKind::Answered, expected.id));
                    Ok(expected.card(person, now))
                };
                let actual = service
                    .answer(&user(person.id()), expected.id, answer)
                    .await;
                prop_assert_eq!(actual, outcome, "step {}: {:?}", step, action);
            }
            Action::Use {
                request,
                danger,
                agent,
            } => {
                let expected = &mut requests[request];
                let outcome = if !agent || !admitted {
                    Err(ApprovalError::InvalidAgent)
                } else if danger != expected.danger {
                    Err(ApprovalError::DangerMismatch)
                } else {
                    match expected.status(now) {
                        ApprovalStatus::Open | ApprovalStatus::Declined => {
                            Err(ApprovalError::NotApproved)
                        }
                        ApprovalStatus::Expired => Err(ApprovalError::Expired),
                        ApprovalStatus::Approved if expected.used.is_some() => {
                            Err(ApprovalError::AlreadyUsed)
                        }
                        ApprovalStatus::Approved if now >= expected.deadline => {
                            Err(ApprovalError::Expired)
                        }
                        ApprovalStatus::Approved => {
                            expected.used = Some(now);
                            Ok(expected.agent_state(now))
                        }
                    }
                };
                let caller = if agent { AGENT } else { OUTSIDER };
                let actual = service
                    .use_approval(&user(caller), expected.id, Ok(UseApprovalBody { danger }))
                    .await;
                prop_assert_eq!(actual, outcome, "step {}: {:?}", step, action);
            }
            Action::Membership(person, present) => {
                members[person.index()] = present;
                let mut participants = fakes.participants.lock().unwrap();
                participants.retain(|member| member != person.id());
                if present {
                    participants.push(person.id().into());
                }
            }
            Action::Admission(accepted) => {
                admitted = accepted;
                *fakes.admitted.lock().unwrap() = accepted;
            }
            Action::Advance(seconds) => {
                now += TimeDelta::seconds(seconds);
                *fakes.now.lock().unwrap() = now;
            }
            Action::Deliver => {
                prop_assert_eq!(
                    service.deliver_events().await,
                    Ok(events.len() - delivered),
                    "step {}: {:?}",
                    step,
                    action
                );
                delivered = events.len();
            }
        }

        // Inspect both requests after every operation, not just the target:
        // a rejection must preserve both requests' lifecycle fields, and an
        // answer/use must not change the other request or add a duplicate event.
        for expected in &requests {
            for person in PEOPLE {
                let outcome = if members[person.index()] {
                    Ok(expected.card(person, now))
                } else {
                    Err(ApprovalError::NotFound)
                };
                prop_assert_eq!(
                    service.state(&user(person.id()), expected.id).await,
                    outcome,
                    "step {}: {:?}, card {:?}",
                    step,
                    action,
                    person
                );
            }
            let outcome = if admitted {
                Ok(expected.agent_state(now))
            } else {
                Err(ApprovalError::InvalidAgent)
            };
            prop_assert_eq!(
                service.agent_request(&user(AGENT), expected.id).await,
                outcome,
                "step {}: {:?}, agent state",
                step,
                action
            );
            prop_assert_eq!(
                service.agent_request(&user(OUTSIDER), expected.id).await,
                Err(ApprovalError::InvalidAgent)
            );
        }
        let stored = fakes.requests.lock().unwrap();
        prop_assert_eq!(stored.len(), requests.len());
        for expected in &requests {
            let row = stored
                .iter()
                .find(|row| row.id == expected.id)
                .ok_or_else(|| TestCaseError::fail("request disappeared"))?;
            let raw_status = match expected.decision {
                None => ApprovalStatus::Open,
                Some((Answer::Approve, _)) => ApprovalStatus::Approved,
                Some((Answer::Decline, _)) => ApprovalStatus::Declined,
            };
            prop_assert_eq!(row.status, raw_status, "step {}: {:?}", step, action);
            prop_assert_eq!(
                &row.answered_by,
                &expected.decision.map(|_| user(expected.addressed.id()))
            );
            prop_assert_eq!(row.answered_at, expected.decision.map(|(_, at)| at));
            prop_assert_eq!(row.used_at, expected.used);
            prop_assert_eq!(row.expires_at, expected.deadline);
            prop_assert_eq!(row.danger, expected.danger);
            prop_assert_eq!(&row.addressed_to, &vec![user(expected.addressed.id())]);
            prop_assert_eq!(&row.agent, &user(AGENT));
        }
        drop(stored);
        prop_assert_eq!(
            &*fakes.events.lock().unwrap(),
            &events,
            "step {}: {:?}",
            step,
            action
        );
        let expected_deliveries: Vec<_> = (0..delivered)
            .map(|index| Uuid::from_u128(index as u128))
            .collect();
        prop_assert_eq!(
            &*fakes.delivered.lock().unwrap(),
            &expected_deliveries,
            "step {}: {:?}",
            step,
            action
        );
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 256,
        rng_seed: RngSeed::Fixed(0x524f_582d_5256_3034),
        failure_persistence: None,
        ..ProptestConfig::default()
    })]
    #[test]
    fn generated_histories_preserve_approval_policy(actions in prop::collection::vec(action(), 1..65)) {
        tokio::runtime::Builder::new_current_thread().build().unwrap().block_on(run_history(&actions))?;
    }
}

#[tokio::test]
async fn approval_history_exercises_success_retries_and_exact_expiry() -> TestCaseResult {
    use Action::*;
    use AgentApprovalDanger::*;
    use Person::*;
    run_history(&[
        Answer {
            request: 0,
            person: Owner,
            answer: super::Answer::Approve,
        },
        Answer {
            request: 0,
            person: Owner,
            answer: super::Answer::Approve,
        },
        Answer {
            request: 0,
            person: Owner,
            answer: super::Answer::Decline,
        },
        Use {
            request: 0,
            danger: SendMoney,
            agent: true,
        },
        Admission(false),
        Use {
            request: 0,
            danger: Payment,
            agent: true,
        },
        Admission(true),
        Use {
            request: 0,
            danger: Payment,
            agent: true,
        },
        Use {
            request: 0,
            danger: Payment,
            agent: true,
        },
        Membership(Teammate, false),
        Answer {
            request: 1,
            person: Teammate,
            answer: super::Answer::Approve,
        },
        Membership(Teammate, true),
        Advance(3599),
        Answer {
            request: 1,
            person: Teammate,
            answer: super::Answer::Approve,
        },
        Advance(1),
        Use {
            request: 1,
            danger: SendMoney,
            agent: true,
        },
        Deliver,
        Deliver,
    ])
    .await?;
    run_history(&[
        Answer {
            request: 1,
            person: Teammate,
            answer: super::Answer::Decline,
        },
        Use {
            request: 1,
            danger: SendMoney,
            agent: true,
        },
        Answer {
            request: 1,
            person: Teammate,
            answer: super::Answer::Approve,
        },
        Deliver,
        Deliver,
    ])
    .await?;
    run_history(&[
        Advance(3600),
        Answer {
            request: 0,
            person: Owner,
            answer: super::Answer::Approve,
        },
        Use {
            request: 0,
            danger: Payment,
            agent: true,
        },
        Answer {
            request: 1,
            person: Teammate,
            answer: super::Answer::Decline,
        },
    ])
    .await
}
