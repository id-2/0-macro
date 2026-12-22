use chrono::Duration;
use rox_db_migrator::ROX_DB_MIGRATIONS;
use sqlx::PgPool;
use uuid::Uuid;

use agent_mailbox_core::models::{
    AddressRevocation, DependentRoutine, DependentSend, MailboxWalk, QueueEntry, QueueSend,
    RevokedAddress, SendLimits, SendReservation, SendState,
};
use agent_mailbox_core::ports::{AgentMailboxRepository, MailboxAddresses};
use chrono::{DateTime, Utc};
use rox_user_id::cowlike::CowLike;
use rox_user_id::user_id::RoxUserIdStr;

use super::super::PgAgentMailboxRepository;
use super::super::test::{ADA, ada, insert_user, provisioned, queue_entry, ready_mailbox};

const GRACE: &str = "macro|grace@example.com";
const LIMITS: SendLimits = SendLimits {
    per_hour: 10,
    per_day: 10,
};

fn grace() -> RoxUserIdStr<'static> {
    RoxUserIdStr::parse_from_str(GRACE).unwrap().into_owned()
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_revoke_keeps_the_mailbox_fails_its_queue_and_a_repeat_changes_nothing(pool: PgPool) {
    insert_user(&pool, ADA, true).await;
    insert_user(&pool, GRACE, false).await;
    let repository = PgAgentMailboxRepository::new(pool.clone());
    ready_mailbox(&repository).await;
    for key in [1, 2] {
        repository
            .queue_send(
                &ada(),
                &provisioned().id,
                &queue_entry(key, "2026-12-01T10:00:00Z"),
                100,
            )
            .await
            .unwrap();
    }
    let at: DateTime<Utc> = "2026-12-22T10:00:00Z".parse().unwrap();

    let revoked = repository
        .revoke(&ada(), &grace(), at)
        .await
        .unwrap()
        .unwrap();
    let repeat = repository
        .revoke(&ada(), &grace(), at + Duration::hours(1))
        .await
        .unwrap()
        .unwrap();
    let mailbox = repository.mailbox(&ada()).await.unwrap().unwrap();
    let states = sqlx::query!(
        "SELECT send_state, send_error FROM agent_mailbox_messages WHERE user_id = $1",
        ADA,
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    let revoked_by = sqlx::query_scalar!(
        "SELECT revoked_by FROM agent_mailboxes WHERE user_id = $1",
        ADA,
    )
    .fetch_one(&pool)
    .await
    .unwrap();

    assert_eq!(revoked.revocation.revoked_at, at);
    assert_eq!(revoked.revocation.failed_sends, 2);
    let mut failed = revoked.failed;
    failed.sort_by(|left, right| left.0.cmp(&right.0));
    assert_eq!(
        failed,
        [1, 2]
            .map(|key| QueueEntry::queued_id(Uuid::from_u128(key)))
            .to_vec()
    );
    assert_eq!(
        repeat,
        RevokedAddress {
            revocation: AddressRevocation {
                revoked_at: at,
                failed_sends: 0,
            },
            failed: Vec::new(),
        },
        "a repeat keeps the first revoke's time and fails nothing"
    );
    assert!(mailbox.ready, "a revoked mailbox keeps its row and history");
    assert_eq!(mailbox.provider, Some(provisioned()));
    assert_eq!(mailbox.revoked_at, Some(at));
    assert_eq!(revoked_by.as_deref(), Some(GRACE));
    assert_eq!(states.len(), 2);
    for state in states {
        assert_eq!(state.send_state.as_deref(), Some("failed"));
        assert_eq!(state.send_error.as_deref(), Some("address_revoked"));
    }
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_mailbox_not_yet_ready_has_no_address_to_revoke(pool: PgPool) {
    insert_user(&pool, ADA, true).await;
    insert_user(&pool, GRACE, false).await;
    let repository = PgAgentMailboxRepository::new(pool);
    repository
        .reserve(&ada(), Uuid::from_u128(1))
        .await
        .unwrap();

    let revoked = repository
        .revoke(&ada(), &grace(), Utc::now())
        .await
        .unwrap();
    let missing = repository
        .revoke(&grace(), &grace(), Utc::now())
        .await
        .unwrap();

    assert_eq!(revoked, None);
    assert_eq!(missing, None);
    assert_eq!(
        repository.mailbox(&ada()).await.unwrap().unwrap().revoked_at,
        None
    );
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_revoked_mailbox_counts_and_queues_no_send_but_is_still_walked(pool: PgPool) {
    insert_user(&pool, ADA, true).await;
    insert_user(&pool, GRACE, false).await;
    let repository = PgAgentMailboxRepository::new(pool);
    ready_mailbox(&repository).await;
    let at: DateTime<Utc> = "2026-12-22T10:00:00Z".parse().unwrap();
    repository.revoke(&ada(), &grace(), at).await.unwrap();

    let reserved = repository
        .reserve_send(&ada(), Uuid::from_u128(7), LIMITS, Utc::now())
        .await
        .unwrap();
    let queued = repository
        .queue_send(
            &ada(),
            &provisioned().id,
            &queue_entry(7, "2026-12-01T10:00:00Z"),
            100,
        )
        .await
        .unwrap();
    let walk = repository
        .claim_unwalked(Duration::minutes(5))
        .await
        .unwrap();
    let addresses = repository.ready_addresses(&[ada()]).await.unwrap();

    assert_eq!(reserved, SendReservation::Revoked);
    assert_eq!(queued, QueueSend::Revoked);
    assert_eq!(
        walk,
        Some(MailboxWalk {
            agent: ada(),
            mailbox: provisioned().id,
            revoked_at: Some(at),
        }),
        "history before the revoke is still indexed"
    );
    assert!(addresses.is_empty(), "a revoked address is not shown");
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn the_dependents_are_the_unsent_queue_the_open_expectations_and_owned_routines(
    pool: PgPool,
) {
    use agent_mailbox_core::expectations::{ExpectedDomain, MailExpectation};
    insert_user(&pool, ADA, true).await;
    let repository = PgAgentMailboxRepository::new(pool.clone());
    ready_mailbox(&repository).await;
    repository
        .queue_send(
            &ada(),
            &provisioned().id,
            &queue_entry(1, "2026-12-01T10:00:00Z"),
            100,
        )
        .await
        .unwrap();
    let until = Utc::now() + Duration::minutes(30);
    repository
        .expect_mail(
            &ada(),
            &MailExpectation {
                from_domain: ExpectedDomain::parse("example.com").unwrap(),
                until,
            },
            10,
        )
        .await
        .unwrap();
    let routine = Uuid::now_v7();
    sqlx::query!(
        r#"
        INSERT INTO scheduled_action (id, owner, name, schedule, kind, timezone, task, next_run_at, enabled)
        VALUES ($1, $2, 'Weekly digest', '0 9 * * 1', 'agent', 'UTC', '{}', now(), true)
        "#,
        routine,
        ADA,
    )
    .execute(&pool)
    .await
    .unwrap();

    let dependents = repository.address_dependents(&ada()).await.unwrap();

    assert_eq!(
        dependents.queued_sends,
        vec![DependentSend {
            id: QueueEntry::queued_id(Uuid::from_u128(1)),
            subject: "Hello".to_owned(),
            recipients: vec!["grace@example.com".to_owned(), "bob@example.com".to_owned()],
            send_state: SendState::Queued,
            send_at: Some("2026-12-01T10:00:00Z".parse().unwrap()),
        }]
    );
    assert_eq!(dependents.expectations.len(), 1);
    assert_eq!(dependents.expectations[0].from_domain, "example.com");
    assert_eq!(
        dependents.routines,
        vec![DependentRoutine {
            id: routine,
            name: "Weekly digest".to_owned(),
            enabled: true,
        }]
    );
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_send_the_relay_puts_back_after_the_revoke_fails_and_later_mail_is_not_listed(
    pool: PgPool,
) {
    use agent_mailbox_core::models::{IndexedMessage, MessageDirection};
    insert_user(&pool, ADA, true).await;
    insert_user(&pool, GRACE, false).await;
    let repository = PgAgentMailboxRepository::new(pool.clone());
    ready_mailbox(&repository).await;
    repository
        .queue_send(
            &ada(),
            &provisioned().id,
            &queue_entry(1, "2026-12-01T10:00:00Z"),
            100,
        )
        .await
        .unwrap();
    let claimed = repository
        .claim_due_sends(10, Duration::minutes(5))
        .await
        .unwrap();
    let at: DateTime<Utc> = "2026-12-22T10:00:00Z".parse().unwrap();
    let inbound = |id: &str, received: &str| IndexedMessage {
        message_id: agent_mailbox_core::models::ProviderMessageId(id.to_owned()),
        direction: MessageDirection::Inbound,
        send_state: None,
        send_at: None,
        at: received.parse().unwrap(),
        ..queue_entry(9, "2026-12-01T10:00:00Z").message
    };
    for (id, received) in [("before", "2026-12-22T09:00:00Z"), ("after", "2026-12-22T11:00:00Z")] {
        repository
            .index_message(&ada(), &provisioned().id, &inbound(id, received), None)
            .await
            .unwrap();
    }

    let revoked = repository
        .revoke(&ada(), &grace(), at)
        .await
        .unwrap()
        .unwrap();
    repository
        .reschedule_queued(&claimed[0], at + Duration::hours(1), 1)
        .await
        .unwrap();
    let state = sqlx::query!(
        "SELECT send_state, send_error FROM agent_mailbox_messages WHERE message_id = $1",
        QueueEntry::queued_id(Uuid::from_u128(1)).0,
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let listed: Vec<String> = repository
        .indexed_messages(&ada(), None, 10)
        .await
        .unwrap()
        .into_iter()
        .map(|message| message.message_id.0)
        .collect();
    let after = repository
        .indexed_message(&ada(), &agent_mailbox_core::models::ProviderMessageId("after".to_owned()))
        .await
        .unwrap();

    assert_eq!(revoked.revocation.failed_sends, 0, "the relay held it");
    assert_eq!(state.send_state.as_deref(), Some("failed"));
    assert_eq!(state.send_error.as_deref(), Some("address_revoked"));
    assert!(listed.contains(&"before".to_owned()));
    assert!(!listed.contains(&"after".to_owned()));
    assert_eq!(after, None);
}
