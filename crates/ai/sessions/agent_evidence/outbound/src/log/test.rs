use super::*;
use crate::testing::seed_session;
use agent_evidence_core::chain::{Integrity, Verification};
use agent_evidence_core::facts::{Fact, Setup};
use rox_db_migrator::ROX_DB_MIGRATIONS;
use rox_uuid::Uuid;

fn fact(model: &str) -> Fact {
    Fact::Setup(Setup {
        agent_id: Uuid::from_u128(1),
        model: model.to_owned(),
        harness: "macrod".to_owned(),
        compute: "default".to_owned(),
        task_id: None,
        instructions_sha256: None,
    })
}

fn verify(session: AgentSessionId, head: &Head, events: &[Event]) -> (Integrity, Vec<Fact>) {
    let mut verification = Verification::new(session);
    verification.add(events);
    verification.finish(head)
}

async fn event(log: &PgEvidenceLog, session: AgentSessionId, model: &str) -> Event {
    let head = log.tail(session, FactKind::Setup).await.unwrap().head;
    let payload = serde_json::to_string(&fact(model)).unwrap();
    Event::next(session, &head, FactKind::Setup, payload, chrono::Utc::now())
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn what_was_appended_reads_back_verified(pool: PgPool) {
    let session = seed_session(&pool).await;
    let log = PgEvidenceLog::new(pool);
    assert_eq!(
        log.read(session, 0, 100).await.unwrap(),
        (Head::EMPTY, vec![])
    );

    for model in ["a", "b", "c"] {
        let next = event(&log, session, model).await;
        assert!(log.append(session, &next).await.unwrap());
    }

    let (head, events) = log.read(session, 0, 100).await.unwrap();
    assert_eq!(
        verify(session, &head, &events),
        (Integrity::Intact, vec![fact("c")])
    );
    // A page has the head of the whole log, also when it is past the end.
    assert_eq!(
        log.read(session, 1, 1).await.unwrap(),
        (head, vec![events[1].clone()])
    );
    assert_eq!(log.read(session, 3, 1).await.unwrap(), (head, vec![]));
    let tail = log.tail(session, FactKind::Setup).await.unwrap();
    assert_eq!(
        (tail.head, tail.latest.as_ref()),
        (head, Some(&events[2].payload))
    );
    let other = log.tail(session, FactKind::Review).await.unwrap();
    assert_eq!((other.head, other.latest), (head, None));
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn two_writers_cannot_take_the_same_place(pool: PgPool) {
    let session = seed_session(&pool).await;
    let log = PgEvidenceLog::new(pool);
    for _ in 0..2 {
        let ours = event(&log, session, "ours").await;
        let theirs = event(&log, session, "theirs").await;
        let (ours, theirs) = tokio::join!(log.append(session, &ours), log.append(session, &theirs));
        assert_ne!(ours.unwrap(), theirs.unwrap());
    }
    let (head, events) = log.read(session, 0, 100).await.unwrap();
    assert_eq!(events.len(), 2);
    assert_eq!(verify(session, &head, &events).0, Integrity::Intact);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn an_edit_is_refused_and_shows_when_forced(pool: PgPool) {
    let session = seed_session(&pool).await;
    let log = PgEvidenceLog::new(pool.clone());
    let first = event(&log, session, "a").await;
    assert!(log.append(session, &first).await.unwrap());

    let edit = || {
        sqlx::query!(
            "UPDATE agent_result_evidence_event SET payload = replace(payload, '\"a\"', '\"z\"') WHERE agent_session_id = $1",
            session.as_uuid(),
        )
        .execute(&pool)
    };
    assert!(edit().await.is_err());

    sqlx::raw_sql("ALTER TABLE agent_result_evidence_event DISABLE TRIGGER ALL")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(edit().await.unwrap().rows_affected(), 1);
    let (head, events) = log.read(session, 0, 100).await.unwrap();
    assert_eq!(
        verify(session, &head, &events),
        (Integrity::Broken { sequence: 1 }, vec![])
    );
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn the_log_goes_with_its_session(pool: PgPool) {
    let session = seed_session(&pool).await;
    let log = PgEvidenceLog::new(pool.clone());
    let first = event(&log, session, "a").await;
    assert!(log.append(session, &first).await.unwrap());
    sqlx::query!("DELETE FROM agent_session WHERE id = $1", session.as_uuid())
        .execute(&pool)
        .await
        .unwrap();
    let left =
        sqlx::query_scalar!(r#"SELECT count(*) AS "count!" FROM agent_result_evidence_event"#)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(left, 0);
}
