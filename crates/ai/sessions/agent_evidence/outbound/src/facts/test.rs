use super::*;
use crate::testing::seed_session;
use agent_changes_core::model::{Changeset, ChangesetId, ChangesetRange, ChangesetSource, GitRef};
use agent_changes_outbound::postgres::PgChangesetRepo;
use chrono::Utc;
use rox_db_migrator::ROX_DB_MIGRATIONS;

fn facts(pool: &PgPool) -> PgSessionFacts<PgChangesetRepo> {
    PgSessionFacts::new(pool.clone(), PgChangesetRepo::new(pool.clone()))
}

async fn insert_action(pool: &PgPool, session: AgentSessionId, action: &str, invocation: Uuid) {
    sqlx::query!(
        r#"
        WITH correlation AS (
            INSERT INTO agent_correlations (id, agent_session_id) VALUES ($2, $3)
            ON CONFLICT (id) DO NOTHING
        )
        INSERT INTO activity_events
            (id, actor_id, subject_id, action, entity_type, entity_id, occurred_at,
             agent_correlation_id, agent_verb, agent_session_id, action_payload)
        VALUES ($1, 'bot|a', 'bot|a', $4, 'document', 'doc', now(), $2, 'documents.update', $3,
                '{"text": "private words"}')
        "#,
        rox_uuid::generate_uuid_v7(),
        invocation,
        session.as_uuid(),
        action,
    )
    .execute(pool)
    .await
    .expect("insert activity event");
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn setup_holds_a_hash_and_not_the_instructions(pool: PgPool) {
    let session = seed_session(&pool).await;
    let before = facts(&pool).setup(session).await.unwrap().unwrap();
    assert_eq!(before.instructions_sha256, None);
    assert_eq!(
        (before.model.as_str(), before.compute.as_str()),
        ("claude", "default")
    );

    sqlx::query!(
        "UPDATE agent_session SET instructions = 'private words' WHERE id = $1",
        session.as_uuid(),
    )
    .execute(&pool)
    .await
    .unwrap();
    let after = facts(&pool).setup(session).await.unwrap().unwrap();
    assert_eq!(
        after.instructions_sha256,
        Some(instructions_sha256("private words"))
    );
    assert!(!format!("{after:?}").contains("private words"));

    assert_eq!(
        facts(&pool).setup(AgentSessionId::new()).await.unwrap(),
        None
    );
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn actions_are_counted_with_the_invocations_behind_them(pool: PgPool) {
    let session = seed_session(&pool).await;
    assert_eq!(facts(&pool).actions(session).await.unwrap(), None);

    let (first, second) = (Uuid::from_u128(1), Uuid::from_u128(2));
    insert_action(&pool, session, "edited", first).await;
    insert_action(&pool, session, "edited", second).await;
    insert_action(&pool, session, "opened", first).await;

    let actions = facts(&pool).actions(session).await.unwrap().unwrap();
    assert_eq!(
        actions,
        Actions {
            counts: vec![ActionCount {
                verb: Some("documents.update".to_owned()),
                action: "edited".to_owned(),
                entity_type: "document".to_owned(),
                count: 2,
            }],
            invocations: vec![second, first],
            truncated: false,
        }
    );
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_result_is_the_latest_only_while_the_last_capture_ended_with_it(pool: PgPool) {
    let session = seed_session(&pool).await;
    let changesets = PgChangesetRepo::new(pool.clone());
    assert_eq!(facts(&pool).latest_result(session).await.unwrap(), None);

    let changeset = Changeset {
        id: ChangesetId::new(),
        session,
        source: ChangesetSource::GithubPullRequest,
        range: ChangesetRange {
            repository: Some("https://github.com/example/app".to_owned()),
            base: GitRef::named("main"),
            head: GitRef::named("work"),
        },
        files: vec![],
        additions: 0,
        deletions: 0,
        patch_bytes: 0,
        truncated: false,
        captured_at: Utc::now(),
    };
    let captured = Some(changeset.id.as_uuid());
    changesets
        .record_changeset(&changeset, None, Utc::now())
        .await
        .unwrap();
    assert_eq!(facts(&pool).latest_result(session).await.unwrap(), captured);

    changesets.begin_attempt(session, Utc::now()).await.unwrap();
    assert_eq!(facts(&pool).latest_result(session).await.unwrap(), None);
    changesets
        .record_failure(session, AttemptOutcome::Failed, None, Utc::now())
        .await
        .unwrap();
    assert_eq!(facts(&pool).latest_result(session).await.unwrap(), None);
    let kept = facts(&pool).changes(session).await.unwrap().unwrap();
    assert_eq!(Some(kept.changeset_id), captured);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn checks_are_those_of_the_asked_commit_in_the_freshest_copy(pool: PgPool) {
    let session = seed_session(&pool).await;
    sqlx::query!(
        "UPDATE agent_session SET pull_request_url = 'https://github.com/Example/App/pull/7' WHERE id = $1",
        session.as_uuid(),
    )
    .execute(&pool)
    .await
    .unwrap();
    for (key, source, age, sha, conclusion) in [
        ("example/app/pull/7", "old", 2, "head", "failure"),
        ("example/app/pull/7", "new", 1, "head", "success"),
        ("example/app/pull/7", "ahead", 0, "next", "failure"),
        ("example/app/pull/70", "other", 0, "head", "failure"),
    ] {
        sqlx::query!(
            r#"
            INSERT INTO foreign_entity
                (id, foreign_entity_id, foreign_entity_source, metadata, stored_for_id,
                 stored_for_auth_entity, updated_at)
            VALUES ($1, $2, 'github_pull_request', $3, $4, 'user', now() - make_interval(days => $5))
            "#,
            rox_uuid::generate_uuid_v7(),
            key,
            serde_json::json!({
                "head": { "ref": "work", "sha": sha },
                "description": "private words",
                "checks": [
                    { "id": 2, "name": "test", "status": "completed", "conclusion": conclusion },
                    { "id": 1, "name": "build", "status": "queued", "conclusion": null },
                ],
            }),
            source,
            age,
        )
        .execute(&pool)
        .await
        .unwrap();
    }

    let repository = "https://github.com/example/app";
    let checks = facts(&pool)
        .checks(session, repository, "head")
        .await
        .unwrap()
        .unwrap();
    let runs: Vec<_> = checks
        .runs
        .iter()
        .map(|run| (run.name.as_str(), run.conclusion.as_deref()))
        .collect();
    assert_eq!(runs, [("build", None), ("test", Some("success"))]);
    for (repository, head_sha) in [
        (repository, "gone"),
        // The session was linked to this pull request after another
        // repository's result with the same head was captured.
        ("https://github.com/example/ap", "head"),
        ("https://github.com/other/app", "head"),
    ] {
        let checks = facts(&pool)
            .checks(session, repository, head_sha)
            .await
            .unwrap();
        assert_eq!(checks, None, "{repository} {head_sha}");
    }
}
