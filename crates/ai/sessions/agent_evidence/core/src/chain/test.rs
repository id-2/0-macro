use super::*;
use crate::service::test::one_of_each;

fn verify(session: AgentSessionId, head: &Head, events: &[Event]) -> (Integrity, Vec<Fact>) {
    let mut verification = Verification::new(session);
    // In two parts, as a long log is read.
    let (first, rest) = events.split_at(events.len() / 2);
    verification.add(first);
    verification.add(rest);
    verification.finish(head)
}

fn log(session: AgentSessionId) -> (Head, Vec<Event>) {
    let mut head = Head::EMPTY;
    let mut events = Vec::new();
    for fact in one_of_each() {
        let payload = serde_json::to_string(&fact).unwrap();
        let event = Event::next(session, &head, fact.kind(), payload, Utc::now());
        head = Head {
            events: event.sequence,
            link: event.link,
        };
        events.push(event);
    }
    (head, events)
}

#[test]
fn an_untouched_log_verifies_and_reads_back() {
    let session = AgentSessionId::new();
    let (head, events) = log(session);
    assert_eq!(
        verify(session, &head, &events),
        (Integrity::Intact, one_of_each())
    );
    assert_eq!(
        verify(session, &Head::EMPTY, &[]),
        (Integrity::Intact, vec![])
    );
}

#[test]
fn every_kind_of_tampering_is_found() {
    let session = AgentSessionId::new();
    let (head, events) = log(session);
    let broken_at = |head: &Head, events: &[Event]| match verify(session, head, events).0 {
        Integrity::Broken { sequence } => sequence,
        Integrity::Intact => 0,
    };

    let mut edited = events.clone();
    edited[1].payload = edited[1]
        .payload
        .replace("\"additions\":3", "\"additions\":4");
    assert_ne!(edited, events);
    assert_eq!(broken_at(&head, &edited), 2);

    let mut backdated = events.clone();
    backdated[2].recorded_at -= chrono::Duration::days(1);
    assert_eq!(broken_at(&head, &backdated), 3);

    let mut removed = events.clone();
    removed.remove(1);
    assert_eq!(broken_at(&head, &removed), 2);

    let mut swapped = events.clone();
    swapped.swap(2, 3);
    assert_eq!(broken_at(&head, &swapped), 3);

    // An event cut from the end leaves a valid chain; the head tells.
    assert_eq!(broken_at(&head, &events[..4]), 5);
    assert_eq!(broken_at(&head, &[]), 1);

    // A log moved to another session.
    assert_ne!(
        verify(AgentSessionId::new(), &head, &events).0,
        Integrity::Intact
    );
}
