use super::*;
use crate::chain::{Head, Integrity};
use crate::facts::{
    ActionCount, Actions, Changes, CheckFact, Checks, FactKind, FileFact, Setup,
    instructions_sha256,
};
use crate::ports::Tail;
use crate::rules::RuleChanges;
use agent_changes_core::model::FileChangeKind;
use rox_user_id::{cowlike::CowLike, user_id::RoxUserIdStr};
use tokio::sync::Notify;

const REVIEWER: &str = "macro|reviewer@example.com";

pub(crate) fn setup() -> Setup {
    Setup {
        agent_id: Uuid::from_u128(1),
        model: "model-a".to_owned(),
        harness: "macrod".to_owned(),
        compute: "default".to_owned(),
        task_id: Some("task-1".to_owned()),
        instructions_sha256: Some(instructions_sha256("Fix the build")),
    }
}

pub(crate) fn changes() -> Changes {
    Changes {
        changeset_id: Uuid::from_u128(2),
        repository: Some("https://github.com/example/example".to_owned()),
        base_sha: Some("base".to_owned()),
        head_sha: Some("head".to_owned()),
        additions: 3,
        deletions: 1,
        files: vec![FileFact {
            path: "src/lib.rs".to_owned(),
            previous_path: None,
            kind: FileChangeKind::Modified,
            additions: 3,
            deletions: 1,
        }],
        files_total: 1,
        rules: RuleChanges::Unchanged,
    }
}

pub(crate) fn check(conclusion: Option<&str>) -> CheckFact {
    CheckFact {
        name: "test".to_owned(),
        status: conclusion.map_or("in_progress", |_| "completed").to_owned(),
        conclusion: conclusion.map(str::to_owned),
    }
}

pub(crate) fn checks(runs: Vec<CheckFact>) -> Checks {
    Checks {
        repository: "https://github.com/example/example".to_owned(),
        head_sha: "head".to_owned(),
        runs,
    }
}

pub(crate) fn review(decision: Decision) -> Review {
    Review {
        changeset_id: Uuid::from_u128(2),
        reviewer: REVIEWER.to_owned(),
        decision,
    }
}

fn actions() -> Actions {
    Actions {
        counts: vec![ActionCount {
            verb: Some("documents.update".to_owned()),
            action: "edited".to_owned(),
            entity_type: "document".to_owned(),
            count: 2,
        }],
        invocations: vec![Uuid::from_u128(3)],
        truncated: false,
    }
}

pub(crate) fn one_of_each() -> Vec<Fact> {
    vec![
        Fact::Setup(setup()),
        Fact::Changes(Changes {
            rules: RuleChanges::Changed {
                paths: vec!["CLAUDE.md".to_owned()],
            },
            ..changes()
        }),
        Fact::Actions(actions()),
        Fact::Checks(checks(vec![check(Some("success"))])),
        Fact::Review(review(Decision::Approved)),
    ]
}

#[derive(Default)]
struct Script {
    result: Option<Changes>,
    runs: Vec<CheckFact>,
    capture_failed: bool,
}

/// Facts a test can change between calls.
#[derive(Clone, Default)]
struct Scripted(Arc<Mutex<Script>>);

impl SessionFacts for Scripted {
    async fn setup(&self, _: AgentSessionId) -> Result<Option<Setup>, rootcause::Report> {
        Ok(Some(setup()))
    }

    async fn changes(&self, _: AgentSessionId) -> Result<Option<Changes>, rootcause::Report> {
        Ok(self.0.lock().unwrap().result.clone())
    }

    async fn latest_result(&self, _: AgentSessionId) -> Result<Option<Uuid>, rootcause::Report> {
        let facts = self.0.lock().unwrap();
        let latest = facts.result.as_ref().filter(|_| !facts.capture_failed);
        Ok(latest.map(|changes| changes.changeset_id))
    }

    async fn actions(&self, _: AgentSessionId) -> Result<Option<Actions>, rootcause::Report> {
        Ok(Some(actions()))
    }

    async fn checks(
        &self,
        _: AgentSessionId,
        repository: &str,
        head_sha: &str,
    ) -> Result<Option<Checks>, rootcause::Report> {
        Ok(Some(Checks {
            repository: repository.to_owned(),
            head_sha: head_sha.to_owned(),
            runs: self.0.lock().unwrap().runs.clone(),
        }))
    }
}

/// The log, and a signal for every append.
#[derive(Clone)]
struct MemoryLog(Arc<Mutex<(Head, Vec<Event>)>>, Arc<Notify>);

impl EvidenceLog for MemoryLog {
    async fn tail(&self, _: AgentSessionId, kind: FactKind) -> Result<Tail, rootcause::Report> {
        let log = self.0.lock().unwrap();
        Ok(Tail {
            head: log.0,
            latest: log
                .1
                .iter()
                .rfind(|event| event.kind == kind.to_string())
                .map(|event| event.payload.clone()),
        })
    }

    async fn append(&self, _: AgentSessionId, event: &Event) -> Result<bool, rootcause::Report> {
        let mut log = self.0.lock().unwrap();
        if log.0.events + 1 != event.sequence {
            return Ok(false);
        }
        log.0 = Head {
            events: event.sequence,
            link: event.link,
        };
        log.1.push(event.clone());
        self.1.notify_one();
        Ok(true)
    }

    async fn read(
        &self,
        _: AgentSessionId,
        after: i64,
        limit: usize,
    ) -> Result<(Head, Vec<Event>), rootcause::Report> {
        let log = self.0.lock().unwrap();
        let events = log.1.iter().skip(after as usize).take(limit).cloned();
        Ok((log.0, events.collect()))
    }
}

struct Fixture {
    service: AgentEvidenceService<Scripted, MemoryLog>,
    facts: Scripted,
    log: MemoryLog,
    session: AgentSessionId,
}

fn fixture() -> Fixture {
    let facts = Scripted::default();
    *facts.0.lock().unwrap() = Script {
        result: Some(changes()),
        runs: vec![check(None)],
        capture_failed: false,
    };
    let log = MemoryLog(
        Arc::new(Mutex::new((Head::EMPTY, vec![]))),
        Arc::new(Notify::new()),
    );
    Fixture {
        service: AgentEvidenceService::new(facts.clone(), log.clone()),
        facts,
        log,
        session: AgentSessionId::new(),
    }
}

impl Fixture {
    fn access<T: RequiredPermission>(&self) -> EntityAccessReceipt<T> {
        EntityAccessReceipt::dangerously_assert_authenticated_user(
            RoxUserIdStr::parse_from_str(REVIEWER).unwrap().into_owned(),
            &self.session.as_uuid().to_string(),
            EntityType::AgentSession,
        )
    }

    fn logged(&self) -> Vec<String> {
        let log = self.log.0.lock().unwrap();
        log.1.iter().map(|event| event.kind.clone()).collect()
    }
}

#[tokio::test]
async fn only_what_changed_is_logged_again() {
    let fx = fixture();
    fx.service.observe(fx.session).await.unwrap();
    fx.service.observe(fx.session).await.unwrap();
    assert_eq!(fx.logged(), ["setup", "actions", "changes", "checks"]);

    // Opening the card picks up a check that ended after the turn.
    fx.facts.0.lock().unwrap().runs = vec![check(Some("success"))];
    let card = fx.service.card(&fx.access()).await.unwrap();
    assert_eq!(card.verdict, Verdict::ChecksPassed);
    assert_eq!(fx.logged().len(), 5);
}

/// Reads the result, and lets the agent push again and another observer record
/// that before handing the first result over.
struct Overtaken {
    facts: Scripted,
    other: AgentEvidenceService<Scripted, MemoryLog>,
    overtaken: Mutex<bool>,
}

impl SessionFacts for Overtaken {
    async fn setup(&self, session: AgentSessionId) -> Result<Option<Setup>, rootcause::Report> {
        self.facts.setup(session).await
    }

    async fn changes(&self, session: AgentSessionId) -> Result<Option<Changes>, rootcause::Report> {
        let seen = self.facts.changes(session).await?;
        if !std::mem::replace(&mut *self.overtaken.lock().unwrap(), true) {
            self.facts.0.lock().unwrap().result = Some(later_changes());
            self.other.observe(session).await?;
        }
        Ok(seen)
    }

    async fn latest_result(
        &self,
        session: AgentSessionId,
    ) -> Result<Option<Uuid>, rootcause::Report> {
        self.facts.latest_result(session).await
    }

    async fn actions(&self, session: AgentSessionId) -> Result<Option<Actions>, rootcause::Report> {
        self.facts.actions(session).await
    }

    async fn checks(
        &self,
        session: AgentSessionId,
        repository: &str,
        head_sha: &str,
    ) -> Result<Option<Checks>, rootcause::Report> {
        self.facts.checks(session, repository, head_sha).await
    }
}

fn later_changes() -> Changes {
    Changes {
        changeset_id: Uuid::from_u128(50),
        head_sha: Some("later".to_owned()),
        ..changes()
    }
}

#[tokio::test]
async fn a_slow_observer_does_not_put_an_old_result_after_a_new_one() {
    let fx = fixture();
    let slow = AgentEvidenceService::new(
        Overtaken {
            facts: fx.facts.clone(),
            other: fx.service,
            overtaken: Mutex::new(false),
        },
        fx.log.clone(),
    );
    slow.observe(fx.session).await.unwrap();
    let card = slow.read(fx.session).await.unwrap();
    assert_eq!(card.integrity, Some(Integrity::Intact));
    assert_eq!(card.changes, Some(later_changes()));
}

#[tokio::test]
async fn a_log_longer_than_a_page_is_verified_to_its_end() {
    let fx = fixture();
    for id in 0..(2 * READ_PAGE as u128) {
        fx.facts.0.lock().unwrap().result = Some(Changes {
            changeset_id: Uuid::from_u128(100 + id),
            ..changes()
        });
        fx.service.observe(fx.session).await.unwrap();
    }
    let length = fx.logged().len();
    assert!(length > 2 * READ_PAGE);
    let card = fx.service.read(fx.session).await.unwrap();
    assert_eq!(card.integrity, Some(Integrity::Intact));

    fx.log.0.lock().unwrap().1[length - 1].payload = "{}".to_owned();
    let card = fx.service.read(fx.session).await.unwrap();
    let sequence = length as i64;
    assert_eq!(card.integrity, Some(Integrity::Broken { sequence }));
}

#[tokio::test]
async fn a_review_counts_for_the_result_the_reviewer_saw() {
    let fx = fixture();
    let seen = changes().changeset_id;
    let card = fx
        .service
        .review(&fx.access(), seen, Decision::Approved)
        .await
        .unwrap();
    assert_eq!(card.verdict, Verdict::Approved);
    assert_eq!(card.review.unwrap().reviewer, REVIEWER);

    // The agent pushes again before the next decision.
    fx.facts.0.lock().unwrap().result = Some(later_changes());
    let refused = fx
        .service
        .review(&fx.access(), seen, Decision::Approved)
        .await;
    assert!(matches!(refused, Err(EvidenceError::ResultMoved)));
    let card = fx.service.card(&fx.access()).await.unwrap();
    assert_eq!(card.verdict, Verdict::ChecksPending);
}

#[tokio::test]
async fn after_a_failed_capture_the_old_result_neither_passes_nor_takes_a_review() {
    let fx = fixture();
    fx.facts.0.lock().unwrap().runs = vec![check(Some("success"))];
    let card = fx.service.card(&fx.access()).await.unwrap();
    assert!(card.verdict.auto_approvable());

    fx.facts.0.lock().unwrap().capture_failed = true;
    let card = fx.service.card(&fx.access()).await.unwrap();
    assert_eq!(card.verdict, Verdict::Outdated);
    let review = fx
        .service
        .review(&fx.access(), changes().changeset_id, Decision::Approved)
        .await;
    assert!(matches!(review, Err(EvidenceError::ResultMoved)));
}

/// Lets another observer record a newer result right before a review lands.
struct Raced {
    log: MemoryLog,
    facts: Scripted,
    other: AgentEvidenceService<Scripted, MemoryLog>,
}

impl EvidenceLog for Raced {
    async fn tail(
        &self,
        session: AgentSessionId,
        kind: FactKind,
    ) -> Result<Tail, rootcause::Report> {
        self.log.tail(session, kind).await
    }

    async fn append(
        &self,
        session: AgentSessionId,
        event: &Event,
    ) -> Result<bool, rootcause::Report> {
        if event.kind == FactKind::Review.to_string() {
            self.facts.0.lock().unwrap().result = Some(later_changes());
            self.other.observe(session).await?;
        }
        self.log.append(session, event).await
    }

    async fn read(
        &self,
        session: AgentSessionId,
        after: i64,
        limit: usize,
    ) -> Result<(Head, Vec<Event>), rootcause::Report> {
        self.log.read(session, after, limit).await
    }
}

#[tokio::test]
async fn a_review_overtaken_by_a_new_result_is_refused_and_not_logged() {
    let fx = fixture();
    let access = fx.access();
    let raced = AgentEvidenceService::new(
        fx.facts.clone(),
        Raced {
            log: fx.log.clone(),
            facts: fx.facts,
            other: fx.service,
        },
    );
    let refused = raced
        .review(&access, changes().changeset_id, Decision::Approved)
        .await;
    assert!(matches!(refused, Err(EvidenceError::ResultMoved)));
    let log = fx.log.0.lock().unwrap();
    assert!(!log.1.iter().any(|event| event.kind == "review"));
}

#[tokio::test]
async fn a_decision_shows_again_when_the_session_returns_to_its_result() {
    let fx = fixture();
    for (result, decision) in [
        (changes(), Decision::Approved),
        (later_changes(), Decision::ChangesRequested),
    ] {
        let id = result.changeset_id;
        fx.facts.0.lock().unwrap().result = Some(result);
        fx.service.review(&fx.access(), id, decision).await.unwrap();
    }
    fx.facts.0.lock().unwrap().result = Some(changes());
    let card = fx.service.card(&fx.access()).await.unwrap();
    assert_eq!(card.verdict, Verdict::Approved);
}

#[tokio::test]
async fn an_edited_log_cannot_be_approved_back_into_shape() {
    let fx = fixture();
    fx.service.observe(fx.session).await.unwrap();
    fx.log.0.lock().unwrap().1[2].payload = "{}".to_owned();

    let card = fx.service.card(&fx.access()).await.unwrap();
    assert_eq!(card.verdict, Verdict::Tampered);
    assert_eq!(card.integrity, Some(Integrity::Broken { sequence: 3 }));
    let review = fx
        .service
        .review(&fx.access(), changes().changeset_id, Decision::Approved)
        .await;
    assert!(matches!(review, Err(EvidenceError::Tampered)));
}

#[tokio::test]
async fn a_receipt_for_another_kind_of_entity_or_without_a_person_is_refused() {
    let fx = fixture();
    let id = fx.session.as_uuid().to_string();
    let document: EntityAccessReceipt<ViewAccessLevel> =
        EntityAccessReceipt::dangerously_assert_internal_user(&id, EntityType::Document);
    assert!(matches!(
        fx.service.card(&document).await,
        Err(EvidenceError::Forbidden)
    ));
    let internal: EntityAccessReceipt<EditAccessLevel> =
        EntityAccessReceipt::dangerously_assert_internal_user(&id, EntityType::AgentSession);
    assert!(matches!(
        fx.service
            .review(&internal, changes().changeset_id, Decision::Approved)
            .await,
        Err(EvidenceError::Forbidden)
    ));
}

#[tokio::test]
async fn a_turn_records_its_start_and_its_end() {
    let fx = fixture();
    let (log, session) = (fx.log.clone(), fx.session);
    let recorder = RecordTurns::new(Arc::new(fx.service));
    recorder.turn_under_way(session);
    recorder.after_capture(session);
    while log.0.lock().unwrap().1.len() < 4 {
        log.1.notified().await;
    }
    let mut kinds: Vec<_> = log
        .0
        .lock()
        .unwrap()
        .1
        .iter()
        .map(|e| e.kind.clone())
        .collect();
    kinds.sort();
    assert_eq!(kinds, ["actions", "changes", "checks", "setup"]);
}
