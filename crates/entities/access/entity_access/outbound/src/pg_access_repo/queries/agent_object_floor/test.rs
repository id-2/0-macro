use crate::PgAccessRepository;
use entity_access_core::{
    models::{AccessLevel, EntityType},
    ports::AccessRepository,
};
use rox_db_migrator::ROX_DB_MIGRATIONS;
use rox_user_id::{lowercased::Lowercase, user_id::RoxUserId};
use sqlx::PgPool;
use uuid::{Uuid, uuid};

const OWNER: &str = "macro|owner@floor.test";
const PERSON: &str = "macro|person@floor.test";
const AGENT: &str = "macro|helper-1@agents.macro.invalid";
const OTHER_AGENT: &str = "macro|helper-2@agents.macro.invalid";

const DOCUMENT: Uuid = uuid!("d1000000-0000-0000-0000-000000000001");
const TASK: Uuid = uuid!("d1000000-0000-0000-0000-000000000002");
const ATTACHED: Uuid = uuid!("d1000000-0000-0000-0000-000000000003");
const AGENT_OWN: Uuid = uuid!("d1000000-0000-0000-0000-000000000004");
const LEGACY: &str = "floor-legacy";
const THREAD: Uuid = uuid!("e1000000-0000-0000-0000-000000000001");
const EMPTY_THREAD: Uuid = uuid!("e1000000-0000-0000-0000-000000000002");
const FIRST_MESSAGE: Uuid = uuid!("f1000000-0000-0000-0000-000000000001");
const SECOND_MESSAGE: Uuid = uuid!("f1000000-0000-0000-0000-000000000002");

fn user(id: &str) -> RoxUserId<Lowercase<'_>> {
    RoxUserId::parse_from_str(id).unwrap().lowercase()
}

/// The owner's documents and mail, all shared for viewing with a person and
/// two agents, and one document of the agent's own.
async fn seed(pool: &PgPool) {
    sqlx::raw_sql(include_str!("test/seed.sql"))
        .execute(pool)
        .await
        .unwrap();
}

async fn set_default(pool: &PgPool, kind: &str, level: &str) {
    sqlx::query!(
        "INSERT INTO agent_object_access_defaults
             (agent_user_id, user_id, object_kind, level, external_model)
         VALUES ($1, $2, $3, $4, false)
         ON CONFLICT (agent_user_id, user_id, object_kind) DO UPDATE SET level = EXCLUDED.level",
        AGENT,
        OWNER,
        kind,
        level,
    )
    .execute(pool)
    .await
    .unwrap();
}

struct TestGrant<'a> {
    kind: &'a str,
    object: &'a str,
    level: &'a str,
    task: Option<Uuid>,
    expires_in_hours: Option<f64>,
}

async fn grant(pool: &PgPool, grant: TestGrant<'_>) {
    sqlx::query!(
        "INSERT INTO agent_object_access_grants
             (id, agent_user_id, user_id, object_kind, object_id, level, external_model,
              task_id, expires_at, created_at)
         VALUES ($1, $2, $3, $4, $5, $6, false, $7,
                 now() + $8::float8 * interval '1 hour', now() - interval '2 days')",
        Uuid::now_v7(),
        AGENT,
        OWNER,
        grant.kind,
        grant.object,
        grant.level,
        grant.task,
        grant.expires_in_hours,
    )
    .execute(pool)
    .await
    .unwrap();
}

/// Which of the fixture's objects `who` opens. Every way to check one object
/// must give the same answer.
async fn opens(pool: &PgPool, who: &str) -> Vec<&'static str> {
    let repo = PgAccessRepository::new(pool.clone());
    let who = user(who);
    let mut open = Vec::new();
    let documents = [
        ("document", DOCUMENT.to_string()),
        ("task", TASK.to_string()),
        ("attached", ATTACHED.to_string()),
        ("agent_own", AGENT_OWN.to_string()),
        ("legacy", LEGACY.to_owned()),
    ];
    let ids: Vec<String> = documents
        .iter()
        .flat_map(|(_, id)| [id.clone(), id.to_uppercase()])
        .filter(|id| id != &LEGACY.to_uppercase())
        .collect();
    let batch = repo.get_documents_access(&ids, &who).await.unwrap();
    for (name, id) in documents {
        let single = repo.get_document_access(&id, Some(&who)).await.unwrap();
        assert_eq!(batch.get(&id).copied(), single, "{name} in a batch");
        if let Ok(uuid) = id.parse::<Uuid>() {
            let shouted = id.to_uppercase();
            assert_eq!(batch.get(&shouted).copied(), single, "{name} uppercase");
            assert_eq!(
                repo.get_document_access(&shouted, Some(&who))
                    .await
                    .unwrap(),
                single,
                "{name} uppercase alone"
            );
            let related = repo
                .get_relationship_access(&uuid, EntityType::Document, &who)
                .await
                .unwrap();
            assert_eq!(related, single, "{name} by relationship");
        }
        if single.is_some() {
            open.push(name);
        }
    }
    let threads = [("thread", THREAD), ("empty_thread", EMPTY_THREAD)];
    let batch = repo
        .get_threads_access(&[THREAD, EMPTY_THREAD], &who)
        .await
        .unwrap();
    assert!(batch.failed.is_empty());
    for (name, id) in threads {
        let single = repo
            .get_thread_access(&id.to_string(), Some(&who))
            .await
            .unwrap();
        assert_eq!(batch.levels.get(&id).copied(), single, "{name} in a batch");
        let related = repo
            .get_relationship_access(&id, EntityType::EmailThread, &who)
            .await
            .unwrap();
        assert_eq!(related, single, "{name} by relationship");
        if single.is_some() {
            open.push(name);
        }
    }
    open
}

const SHARED: [&str; 6] = [
    "document",
    "task",
    "attached",
    "legacy",
    "thread",
    "empty_thread",
];
const AGENT_ALL: [&str; 7] = [
    "document",
    "task",
    "attached",
    "agent_own",
    "legacy",
    "thread",
    "empty_thread",
];

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn an_agent_nobody_restricted_opens_everything_shared_with_it(pool: PgPool) {
    seed(&pool).await;
    assert_eq!(opens(&pool, AGENT).await, AGENT_ALL);
    assert_eq!(opens(&pool, PERSON).await, SHARED);

    set_default(&pool, "document", "read_content").await;
    set_default(&pool, "email_message", "read_content").await;
    assert_eq!(opens(&pool, AGENT).await, AGENT_ALL);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_lower_document_default_closes_documents_to_that_agent_only(pool: PgPool) {
    seed(&pool).await;
    for level in ["hidden", "discover", "read_metadata"] {
        set_default(&pool, "document", level).await;
        assert_eq!(
            opens(&pool, AGENT).await,
            ["task", "agent_own", "thread", "empty_thread"],
            "{level}"
        );
    }
    assert_eq!(opens(&pool, PERSON).await, SHARED);
    assert_eq!(opens(&pool, OTHER_AGENT).await, SHARED);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_lower_mail_default_closes_threads_and_documents_saved_from_them(pool: PgPool) {
    seed(&pool).await;
    set_default(&pool, "email_message", "discover").await;
    assert_eq!(
        opens(&pool, AGENT).await,
        ["document", "task", "agent_own", "legacy"]
    );

    // Opening one message leaves the other, and so the thread, closed. The
    // attachment came with the opened one.
    grant(
        &pool,
        TestGrant {
            kind: "email_message",
            object: &FIRST_MESSAGE.to_string(),
            level: "read_content",
            task: None,
            expires_in_hours: None,
        },
    )
    .await;
    assert_eq!(
        opens(&pool, AGENT).await,
        ["document", "task", "attached", "agent_own", "legacy"]
    );
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn one_closed_message_closes_its_thread(pool: PgPool) {
    seed(&pool).await;
    grant(
        &pool,
        TestGrant {
            kind: "email_message",
            object: &SECOND_MESSAGE.to_string(),
            level: "read_metadata",
            task: None,
            expires_in_hours: None,
        },
    )
    .await;
    assert_eq!(
        opens(&pool, AGENT).await,
        [
            "document",
            "task",
            "attached",
            "agent_own",
            "legacy",
            "empty_thread"
        ]
    );
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_task_grant_or_an_expired_one_does_not_open_a_document(pool: PgPool) {
    seed(&pool).await;
    set_default(&pool, "document", "hidden").await;
    let object = DOCUMENT.to_string();
    let closed = ["task", "agent_own", "thread", "empty_thread"];
    let level = "read_content";
    let kind = "document";
    grant(
        &pool,
        TestGrant {
            kind,
            object: &object,
            level,
            task: Some(TASK),
            expires_in_hours: None,
        },
    )
    .await;
    assert_eq!(opens(&pool, AGENT).await, closed, "task grant");

    let standing = |expires_in_hours| TestGrant {
        kind,
        object: &object,
        level,
        task: None,
        expires_in_hours,
    };
    grant(&pool, standing(Some(-1.0))).await;
    assert_eq!(opens(&pool, AGENT).await, closed, "expired grant");

    sqlx::query!("UPDATE agent_object_access_grants SET revoked_at = now() WHERE task_id IS NULL")
        .execute(&pool)
        .await
        .unwrap();
    grant(&pool, standing(Some(1.0))).await;
    assert_eq!(
        opens(&pool, AGENT).await,
        ["document", "task", "agent_own", "thread", "empty_thread"],
        "live standing grant"
    );
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn an_opened_document_keeps_its_share_level(pool: PgPool) {
    seed(&pool).await;
    set_default(&pool, "document", "read_content").await;
    let repo = PgAccessRepository::new(pool);
    assert_eq!(
        repo.get_document_access(&DOCUMENT.to_string(), Some(&user(AGENT)))
            .await
            .unwrap(),
        Some(AccessLevel::View)
    );
}
