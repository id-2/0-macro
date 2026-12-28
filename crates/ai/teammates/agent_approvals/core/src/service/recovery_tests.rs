//! Controlled failures of the existing in-memory ports. These tests exercise
//! service error handling and retries without a live broker or database.
use super::{fakes::*, *};
use crate::ports::{ApprovalEvent, ApprovalEventKind};
use agent_approval_events::AgentApprovalDanger;
use std::sync::Mutex;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Operation {
    Open,
    Read,
    Answer,
    Use,
    ListEvents,
    Acknowledge,
    Defer,
}

/// One injected error before forwarding a selected operation to the existing
/// in-memory repository. It does not simulate an ambiguous database commit.
struct InterruptedRepository {
    inner: Arc<dyn ApprovalRepository>,
    next_failure: Mutex<Option<Operation>>,
    deferred: Mutex<Vec<Uuid>>,
}

impl InterruptedRepository {
    fn fail_next(&self, operation: Operation) {
        assert!(
            self.next_failure
                .lock()
                .unwrap()
                .replace(operation)
                .is_none()
        );
    }

    fn check(&self, operation: Operation) -> Result<(), ApprovalError> {
        let mut next = self.next_failure.lock().unwrap();
        if *next == Some(operation) {
            *next = None;
            return Err(ApprovalError::Unavailable);
        }
        Ok(())
    }
}

#[async_trait::async_trait]
impl ApprovalRepository for InterruptedRepository {
    async fn open(&self, request: NewApprovalRequest) -> Result<ApprovalOpened, ApprovalError> {
        self.check(Operation::Open)?;
        self.inner.open(request).await
    }

    async fn request(&self, id: Uuid) -> Result<Option<StoredApprovalRequest>, ApprovalError> {
        self.check(Operation::Read)?;
        self.inner.request(id).await
    }

    async fn answer(
        &self,
        id: Uuid,
        answer: Answer,
        answered_by: &RoxUserIdStr<'static>,
    ) -> Result<Option<StoredApprovalRequest>, ApprovalError> {
        self.check(Operation::Answer)?;
        self.inner.answer(id, answer, answered_by).await
    }

    async fn mark_used(
        &self,
        id: Uuid,
        danger: AgentApprovalDanger,
    ) -> Result<Option<StoredApprovalRequest>, ApprovalError> {
        self.check(Operation::Use)?;
        self.inner.mark_used(id, danger).await
    }

    async fn undelivered_events(&self) -> Result<Vec<ApprovalEvent>, ApprovalError> {
        self.check(Operation::ListEvents)?;
        self.inner.undelivered_events().await
    }

    async fn event_delivered(&self, id: Uuid) -> Result<(), ApprovalError> {
        self.check(Operation::Acknowledge)?;
        self.inner.event_delivered(id).await
    }

    async fn defer_event(&self, id: Uuid) -> Result<(), ApprovalError> {
        self.check(Operation::Defer)?;
        self.inner.defer_event(id).await?;
        self.deferred.lock().unwrap().push(id);
        Ok(())
    }
}

#[derive(Default)]
struct InterruptedSink {
    next_failure: Mutex<Option<Uuid>>,
    attempts: Mutex<Vec<Uuid>>,
    accepted: Mutex<Vec<Uuid>>,
}

#[async_trait::async_trait]
impl ApprovalEventSink for InterruptedSink {
    async fn deliver(&self, event: &ApprovalEvent) -> Result<(), ApprovalError> {
        self.attempts.lock().unwrap().push(event.id);
        let mut next = self.next_failure.lock().unwrap();
        if *next == Some(event.id) {
            *next = None;
            return Err(ApprovalError::Unavailable);
        }
        self.accepted.lock().unwrap().push(event.id);
        Ok(())
    }
}

fn with_interruptions() -> (
    AgentApprovalService,
    Arc<Fakes>,
    Arc<InterruptedRepository>,
    Arc<InterruptedSink>,
) {
    let (mut service, fakes) = service();
    let repository = Arc::new(InterruptedRepository {
        inner: service.repository.clone(),
        next_failure: Mutex::new(None),
        deferred: Mutex::new(Vec::new()),
    });
    let sink = Arc::new(InterruptedSink::default());
    service.repository = repository.clone();
    service.events = sink.clone();
    (service, fakes, repository, sink)
}

async fn request(service: &AgentApprovalService) -> Result<Requested, ApprovalError> {
    service
        .request(&user(AGENT), Ok(body(AgentApprovalDanger::Payment, vec![])))
        .await
}

async fn new_request(service: &AgentApprovalService) -> Uuid {
    let Requested::Created(state) = request(service).await.expect("request") else {
        panic!("expected a new request");
    };
    state.request_id
}

async fn use_request(
    service: &AgentApprovalService,
    id: Uuid,
) -> Result<AgentApprovalState, ApprovalError> {
    service
        .use_approval(
            &user(AGENT),
            id,
            Ok(UseApprovalBody {
                danger: AgentApprovalDanger::Payment,
            }),
        )
        .await
}

fn committed(fakes: &Fakes) -> Vec<(ApprovalEventKind, Uuid)> {
    fakes.events.lock().unwrap().clone()
}

#[tokio::test]
async fn a_request_can_be_retried_after_a_storage_error() {
    let (service, fakes, repository, _) = with_interruptions();
    repository.fail_next(Operation::Open);
    assert_eq!(request(&service).await, Err(ApprovalError::Unavailable));
    assert!(fakes.requests.lock().unwrap().is_empty());
    assert!(committed(&fakes).is_empty());
    let id = new_request(&service).await;
    let Requested::Existing(existing) = request(&service).await.expect("retry") else {
        panic!("expected the existing request");
    };
    assert_eq!(existing.request_id, id);
    assert_eq!(committed(&fakes), vec![(ApprovalEventKind::Created, id)]);
}

#[tokio::test]
async fn a_read_or_answer_error_preserves_the_request_for_retry() {
    let (service, fakes, repository, _) = with_interruptions();
    let id = new_request(&service).await;
    for failure in [Operation::Read, Operation::Answer] {
        repository.fail_next(failure);
        assert_eq!(
            service.answer(&user(OWNER), id, Answer::Approve).await,
            Err(ApprovalError::Unavailable)
        );
        let state = service
            .agent_request(&user(AGENT), id)
            .await
            .expect("read after recovery");
        assert_eq!(state.status, ApprovalStatus::Open);
        assert_eq!(state.answered_at, None);
        assert_eq!(committed(&fakes), vec![(ApprovalEventKind::Created, id)]);
    }
    let answered = service
        .answer(&user(OWNER), id, Answer::Approve)
        .await
        .expect("answer after recovery");
    assert_eq!(answered.status, ApprovalStatus::Approved);
    assert_eq!(
        service.answer(&user(OWNER), id, Answer::Approve).await,
        Ok(answered)
    );
    assert_eq!(
        committed(&fakes),
        vec![
            (ApprovalEventKind::Created, id),
            (ApprovalEventKind::Answered, id)
        ]
    );
}

#[tokio::test]
async fn a_use_error_preserves_the_approval_for_retry() {
    let (service, fakes, repository, _) = with_interruptions();
    let id = new_request(&service).await;
    service
        .answer(&user(OWNER), id, Answer::Approve)
        .await
        .expect("approve");
    repository.fail_next(Operation::Use);
    assert_eq!(
        use_request(&service, id).await,
        Err(ApprovalError::Unavailable)
    );
    assert_eq!(
        service
            .agent_request(&user(AGENT), id)
            .await
            .expect("read")
            .used_at,
        None
    );
    assert_eq!(
        use_request(&service, id)
            .await
            .expect("use after recovery")
            .used_at,
        Some(start())
    );
    assert_eq!(
        use_request(&service, id).await,
        Err(ApprovalError::AlreadyUsed)
    );
    assert_eq!(
        committed(&fakes),
        vec![
            (ApprovalEventKind::Created, id),
            (ApprovalEventKind::Answered, id)
        ]
    );
}

#[tokio::test]
async fn a_delivery_error_is_deferred_without_holding_the_remaining_event() {
    let (service, fakes, repository, sink) = with_interruptions();
    let id = new_request(&service).await;
    service
        .answer(&user(OWNER), id, Answer::Approve)
        .await
        .expect("answer");
    let events = repository
        .undelivered_events()
        .await
        .expect("pending events");
    assert_eq!(events.len(), 2);
    let (first, second) = (events[0].id, events[1].id);
    *sink.next_failure.lock().unwrap() = Some(first);
    assert_eq!(service.deliver_events().await, Ok(1));
    assert_eq!(*repository.deferred.lock().unwrap(), vec![first]);
    assert_eq!(*fakes.delivered.lock().unwrap(), vec![second]);
    assert_eq!(*sink.attempts.lock().unwrap(), vec![first, second]);
    // The existing in-memory repository does not model elapsed backoff time.
    assert_eq!(service.deliver_events().await, Ok(1));
    assert_eq!(service.deliver_events().await, Ok(0));
    assert_eq!(*sink.accepted.lock().unwrap(), vec![second, first]);
    assert_eq!(*fakes.delivered.lock().unwrap(), vec![second, first]);
}

#[tokio::test]
async fn delivery_listing_and_acknowledgement_errors_remain_retryable() {
    let (service, fakes, repository, sink) = with_interruptions();
    new_request(&service).await;
    let events = repository
        .undelivered_events()
        .await
        .expect("pending events");
    assert_eq!(events.len(), 1);
    let event = events[0].id;
    repository.fail_next(Operation::ListEvents);
    assert_eq!(
        service.deliver_events().await,
        Err(ApprovalError::Unavailable)
    );
    assert!(sink.attempts.lock().unwrap().is_empty());
    repository.fail_next(Operation::Acknowledge);
    assert_eq!(
        service.deliver_events().await,
        Err(ApprovalError::Unavailable)
    );
    assert!(fakes.delivered.lock().unwrap().is_empty());
    assert_eq!(service.deliver_events().await, Ok(1));
    assert_eq!(service.deliver_events().await, Ok(0));
    // At-least-once delivery retries the same event id after an ack error.
    assert_eq!(*sink.attempts.lock().unwrap(), vec![event, event]);
    assert_eq!(*fakes.delivered.lock().unwrap(), vec![event]);
}

#[tokio::test]
async fn a_deferral_error_leaves_the_event_available_for_retry() {
    let (service, fakes, repository, sink) = with_interruptions();
    new_request(&service).await;
    let events = repository
        .undelivered_events()
        .await
        .expect("pending events");
    assert_eq!(events.len(), 1);
    let event = events[0].id;
    *sink.next_failure.lock().unwrap() = Some(event);
    repository.fail_next(Operation::Defer);
    assert_eq!(
        service.deliver_events().await,
        Err(ApprovalError::Unavailable)
    );
    assert!(fakes.delivered.lock().unwrap().is_empty());
    assert!(repository.deferred.lock().unwrap().is_empty());
    assert_eq!(service.deliver_events().await, Ok(1));
    assert_eq!(service.deliver_events().await, Ok(0));
    assert_eq!(*sink.attempts.lock().unwrap(), vec![event, event]);
    assert_eq!(*fakes.delivered.lock().unwrap(), vec![event]);
}
