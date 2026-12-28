//! Integration tests for [`PgSkillsRegistryRepo`] against the real schema.

use rox_db_migrator::ROX_DB_MIGRATIONS;
use sqlx::PgPool;
use uuid::Uuid;

use super::PgSkillsRegistryRepo;
use skills_core::service::test::FakeSkillSets;
use skills_registry_core::{
    models::{
        CreateRegisteredSkillCommand, CreateSkillBindingCommand, ListRegisteredSkillsQuery,
        SessionLoadSkillCommand, SessionUnloadSkillCommand, SkillBindingTargetKind,
        SkillRegistryError, SkillScopeKind, ToggleRegisteredSkillCommand,
        UpdateRegisteredSkillCommand, compute_markdown_sha256,
    },
    ports::{SkillsRegistryRepository, SkillsRegistryService},
    service::SkillsRegistryServiceImpl,
    starter_catalog::builtin_starter_skills,
};

const ALICE: &str = "macro|skills-alice@rox.one";
const BOB: &str = "macro|skills-bob@rox.one";

async fn insert_user(pool: &PgPool, id: &str) {
    let rox_user_id = Uuid::now_v7();
    sqlx::query(
        r#"INSERT INTO rox_user (id, username, email, stripe_customer_id) VALUES ($1, $2, $2, $2)"#,
    )
    .bind(rox_user_id)
    .bind(id)
    .execute(pool)
    .await
    .expect("rox_user should insert");
    sqlx::query(r#"INSERT INTO "User" (id, email, rox_user_id) VALUES ($1, $1, $2)"#)
        .bind(id)
        .bind(rox_user_id)
        .execute(pool)
        .await
        .expect("user should insert");
}

async fn insert_team(pool: &PgPool, owner: &str) -> Uuid {
    let team_id = Uuid::now_v7();
    sqlx::query("INSERT INTO team (id, name, owner_id) VALUES ($1, 'Skills team', $2)")
        .bind(team_id)
        .bind(owner)
        .execute(pool)
        .await
        .expect("team should insert");
    sqlx::query("INSERT INTO team_user (user_id, team_id, team_role) VALUES ($1, $2, 'owner')")
        .bind(owner)
        .bind(team_id)
        .execute(pool)
        .await
        .expect("team_user should insert");
    team_id
}

async fn insert_owned_bot(pool: &PgPool, owner: &str) -> Uuid {
    let bot_id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO bots (id, kind, owner_user_id, name, handle) VALUES ($1, 'owned', $2, 'Skill agent', $3)",
    )
    .bind(bot_id)
    .bind(owner)
    .bind(format!("skill-agent-{bot_id}"))
    .execute(pool)
    .await
    .expect("bot should insert");
    bot_id
}

async fn insert_routine(pool: &PgPool, owner: &str) -> Uuid {
    sqlx::query_scalar(
        r#"
        INSERT INTO scheduled_action (owner, name, schedule, kind, timezone, task, next_run_at, enabled)
        VALUES ($1, 'skills routine', '0 9 * * *', 'Agent', 'UTC', '{}', now(), true)
        RETURNING id
        "#,
    )
    .bind(owner)
    .fetch_one(pool)
    .await
    .expect("routine should insert")
}

async fn revision_count(pool: &PgPool, skill_id: Uuid) -> i64 {
    sqlx::query_scalar("SELECT COUNT(*) FROM skill_revisions WHERE skill_id = $1")
        .bind(skill_id)
        .fetch_one(pool)
        .await
        .expect("count revisions")
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn starter_seeding_is_idempotent_and_appends_changed_bodies(pool: PgPool) {
    insert_user(&pool, ALICE).await;
    let repo = PgSkillsRegistryRepo::new(pool.clone());
    let mut seeds = builtin_starter_skills();

    repo.ensure_starter_skills(&seeds).await.expect("seed once");
    repo.ensure_starter_skills(&seeds)
        .await
        .expect("seed twice");

    let svc = SkillsRegistryServiceImpl::new(repo.clone(), FakeSkillSets::empty());
    let catalog = svc
        .list_skills(ALICE, ListRegisteredSkillsQuery::default())
        .await
        .expect("list catalog");
    assert_eq!(catalog.items.len(), seeds.len());
    assert!(
        catalog
            .items
            .iter()
            .all(|item| item.scope_kind == SkillScopeKind::System
                && item.enabled
                && item.latest_revision_number == 1)
    );

    // A shipped body change becomes revision 2; revision 1 stays intact.
    let seed = &mut seeds[0];
    let skill_id = seed.skill_id;
    let original_body = seed.markdown_body.clone();
    seed.markdown_body.push_str("\n\nUpdated guidance.");
    seed.content_sha256 = compute_markdown_sha256(&seed.markdown_body);
    seed.revision_id = Uuid::now_v7();
    repo.ensure_starter_skills(&seeds).await.expect("reseed");
    repo.ensure_starter_skills(&seeds)
        .await
        .expect("reseed again");

    assert_eq!(revision_count(&pool, skill_id).await, 2);
    let detail = svc.get_skill(ALICE, skill_id).await.expect("detail");
    assert_eq!(detail.latest_revision_number, 2);
    assert_eq!(detail.latest_content_sha256, seeds[0].content_sha256);
    assert_eq!(detail.revisions[1].markdown_body, original_body);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn the_owners_defaults_apply_until_a_person_chooses(pool: PgPool) {
    insert_user(&pool, ALICE).await;
    let repo = PgSkillsRegistryRepo::new(pool.clone());
    let seeds = builtin_starter_skills();
    repo.ensure_starter_skills(&seeds).await.expect("seed");
    let (off, gone) = (seeds[0].skill_id, seeds[1].skill_id);
    sqlx::query(
        "UPDATE owner_global_defaults
         SET value = jsonb_build_object('off', ARRAY[$1::text], 'unavailable', ARRAY[$2::text])
         WHERE area = 'skills'",
    )
    .bind(off.to_string())
    .bind(gone.to_string())
    .execute(&pool)
    .await
    .expect("set defaults");

    let svc = SkillsRegistryServiceImpl::new(repo.clone(), FakeSkillSets::empty());
    let catalog = svc
        .list_skills(ALICE, ListRegisteredSkillsQuery::default())
        .await
        .expect("list");
    assert!(catalog.items.iter().all(|item| item.id != gone));
    assert!(
        catalog
            .items
            .iter()
            .any(|item| item.id == off && !item.enabled)
    );
    assert!(matches!(
        svc.get_skill(ALICE, gone).await,
        Err(SkillRegistryError::NotFound)
    ));
    assert!(
        repo.get_runtime_skill(ALICE, gone)
            .await
            .expect("runtime")
            .is_none()
    );
    let routed = |id: Uuid| {
        let svc = &svc;
        async move {
            svc.list_routable_skills(ALICE, 100)
                .await
                .expect("route")
                .iter()
                .any(|skill| skill.id == id)
        }
    };
    assert!(!routed(off).await);
    assert!(!routed(gone).await);

    // The person's own choice wins over the starting value.
    svc.toggle_skill(
        ALICE,
        off,
        ToggleRegisteredSkillCommand {
            enabled: true,
            team_id: None,
            pinned_revision_id: None,
        },
    )
    .await
    .expect("enable");
    assert!(routed(off).await);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn scopes_toggles_and_routing_follow_visibility(pool: PgPool) {
    insert_user(&pool, ALICE).await;
    insert_user(&pool, BOB).await;
    let team_id = insert_team(&pool, ALICE).await;
    let svc = SkillsRegistryServiceImpl::new(
        PgSkillsRegistryRepo::new(pool.clone()),
        FakeSkillSets::empty(),
    );

    let personal = svc
        .create_skill(
            ALICE,
            CreateRegisteredSkillCommand {
                title: Some("Release Notes".to_string()),
                markdown_body: Some("# Release notes\nSummarize merged changes.".to_string()),
                ..Default::default()
            },
        )
        .await
        .expect("create personal skill");
    let team = svc
        .create_skill(
            ALICE,
            CreateRegisteredSkillCommand {
                title: Some("Team Triage".to_string()),
                markdown_body: Some("# Team triage\nLabel incoming issues.".to_string()),
                scope_kind: Some(SkillScopeKind::Team),
                owner_team_id: Some(team_id),
                ..Default::default()
            },
        )
        .await
        .expect("create team skill");

    // Bob is in neither scope.
    assert!(matches!(
        svc.get_skill(BOB, personal.id).await,
        Err(SkillRegistryError::NotFound)
    ));
    assert!(matches!(
        svc.get_skill(BOB, team.id).await,
        Err(SkillRegistryError::NotFound)
    ));

    let routable = svc.list_routable_skills(ALICE, 100).await.expect("route");
    assert!(routable.iter().any(|s| s.id == personal.id));
    assert!(routable.iter().any(|s| s.id == team.id));

    // Disabling takes effect for the next routing decision.
    svc.toggle_skill(
        ALICE,
        personal.id,
        ToggleRegisteredSkillCommand {
            enabled: false,
            team_id: None,
            pinned_revision_id: None,
        },
    )
    .await
    .expect("disable");
    let routable = svc.list_routable_skills(ALICE, 100).await.expect("route");
    assert!(!routable.iter().any(|s| s.id == personal.id));
    let disabled = svc
        .list_skills(
            ALICE,
            ListRegisteredSkillsQuery {
                enabled_only: Some(true),
                ..Default::default()
            },
        )
        .await
        .expect("list enabled");
    assert!(!disabled.items.iter().any(|s| s.id == personal.id));

    // Routed skills land in the durable session journal with their request.
    let state = svc
        .record_routed_session_skills(ALICE, "session-1", 3, &[team.id])
        .await
        .expect("journal routed");
    assert_eq!(state.loaded_skills.len(), 1);
    assert_eq!(state.loaded_skills[0].skill_id, team.id);
    assert_eq!(state.loaded_skills[0].request_index, Some(3));
    assert_eq!(state.journal[0].request_index, Some(3));

    let runtime = svc.read_runtime_skill(ALICE, team.id).await.expect("read");
    assert_eq!(
        runtime.markdown_body,
        "# Team triage\nLabel incoming issues."
    );

    let state = svc
        .unload_session_skill(
            ALICE,
            "session-1",
            SessionUnloadSkillCommand {
                skill_id: Some(team.id),
                slug: None,
            },
        )
        .await
        .expect("unload");
    assert!(state.loaded_skills.is_empty());
    assert_eq!(state.journal.len(), 2);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn bindings_pin_revisions_and_require_target_ownership(pool: PgPool) {
    insert_user(&pool, ALICE).await;
    insert_user(&pool, BOB).await;
    let bot_id = insert_owned_bot(&pool, ALICE).await.to_string();
    let routine_id = insert_routine(&pool, ALICE).await.to_string();
    let svc = SkillsRegistryServiceImpl::new(
        PgSkillsRegistryRepo::new(pool.clone()),
        FakeSkillSets::empty(),
    );

    let v1 = "# Escalation\nPage the on-call owner.";
    let skill = svc
        .create_skill(
            ALICE,
            CreateRegisteredSkillCommand {
                title: Some("Escalation".to_string()),
                markdown_body: Some(v1.to_string()),
                ..Default::default()
            },
        )
        .await
        .expect("create");

    for (target_kind, target_id) in [
        (SkillBindingTargetKind::Agent, bot_id.as_str()),
        (SkillBindingTargetKind::Routine, routine_id.as_str()),
    ] {
        svc.create_binding(
            ALICE,
            CreateSkillBindingCommand {
                target_kind,
                target_id: target_id.to_string(),
                skill_id: skill.id,
                pinned_revision_id: None,
                expected_sha256: None,
            },
        )
        .await
        .expect("bind owned target");
    }

    // Bob cannot attach anything to Alice's agent.
    let bob_skill = svc
        .create_skill(
            BOB,
            CreateRegisteredSkillCommand {
                title: Some("Bob skill".to_string()),
                markdown_body: Some("# Bob".to_string()),
                ..Default::default()
            },
        )
        .await
        .expect("bob create");
    let denied = svc
        .create_binding(
            BOB,
            CreateSkillBindingCommand {
                target_kind: SkillBindingTargetKind::Agent,
                target_id: bot_id.clone(),
                skill_id: bob_skill.id,
                pinned_revision_id: None,
                expected_sha256: None,
            },
        )
        .await;
    assert!(matches!(denied, Err(SkillRegistryError::NotFound)));

    // Publishing v2 does not move the pinned bindings.
    svc.update_skill(
        ALICE,
        skill.id,
        UpdateRegisteredSkillCommand {
            markdown_body: Some("# Escalation v2\nPage the team channel.".to_string()),
            ..Default::default()
        },
    )
    .await
    .expect("publish v2");

    let bound = svc
        .resolve_bound_skills(ALICE, SkillBindingTargetKind::Agent, &bot_id)
        .await
        .expect("resolve agent");
    assert_eq!(bound.len(), 1);
    assert_eq!(bound[0].markdown_body, v1);
    assert_eq!(bound[0].pinned_sha256, compute_markdown_sha256(v1));

    let bound = svc
        .resolve_bound_skills(ALICE, SkillBindingTargetKind::Routine, &routine_id)
        .await
        .expect("resolve routine");
    assert_eq!(bound.len(), 1);

    let detail = svc.get_skill(ALICE, skill.id).await.expect("detail");
    assert_eq!(detail.active_bindings_count, 2);
    assert_eq!(detail.bindings.len(), 2);

    // Disabled skills drop out of bound resolution without unbinding.
    svc.toggle_skill(
        ALICE,
        skill.id,
        ToggleRegisteredSkillCommand {
            enabled: false,
            team_id: None,
            pinned_revision_id: None,
        },
    )
    .await
    .expect("disable");
    let bound = svc
        .resolve_bound_skills(ALICE, SkillBindingTargetKind::Agent, &bot_id)
        .await
        .expect("resolve disabled");
    assert!(bound.is_empty());
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn drive_skill_documents_import_once_under_their_ids(pool: PgPool) {
    insert_user(&pool, ALICE).await;
    insert_user(&pool, BOB).await;
    let document_id = Uuid::now_v7();
    sqlx::query(r#"INSERT INTO "Document" (id, name, owner, "fileType") VALUES ($1, 'Weekly Report', $2, 'md')"#)
        .bind(document_id.to_string())
        .bind(ALICE)
        .execute(&pool)
        .await
        .expect("document should insert");
    sqlx::query("INSERT INTO document_sub_type (document_id, sub_type) VALUES ($1, 'skill')")
        .bind(document_id.to_string())
        .execute(&pool)
        .await
        .expect("sub type should insert");
    sqlx::query(
        "INSERT INTO skill_description (document_id, description) VALUES ($1, 'Friday report')",
    )
    .bind(document_id.to_string())
    .execute(&pool)
    .await
    .expect("description should insert");
    // A personal skill already holds the title's slug.
    let svc = SkillsRegistryServiceImpl::new(
        PgSkillsRegistryRepo::new(pool.clone()),
        FakeSkillSets::empty(),
    );
    svc.create_skill(
        ALICE,
        CreateRegisteredSkillCommand {
            title: Some("Weekly Report".to_string()),
            markdown_body: Some("# Mine".to_string()),
            ..Default::default()
        },
    )
    .await
    .expect("create clashing slug");

    assert!(
        svc.list_unimported_legacy_skills(BOB)
            .await
            .expect("bob")
            .is_empty()
    );
    let pending = svc
        .list_unimported_legacy_skills(ALICE)
        .await
        .expect("pending");
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].document_id, document_id);
    assert_eq!(pending[0].description, "Friday report");

    for _ in 0..2 {
        svc.import_legacy_skill(
            ALICE,
            pending[0].clone(),
            "# Weekly\nSummarize.".to_string(),
        )
        .await
        .expect("import");
    }
    assert!(
        svc.list_unimported_legacy_skills(ALICE)
            .await
            .expect("none left")
            .is_empty()
    );
    let detail = svc.get_skill(ALICE, document_id).await.expect("imported");
    assert_eq!(detail.description, "Friday report");
    assert_eq!(detail.latest_revision_number, 1);
    assert!(detail.slug.starts_with("weekly-report-"));
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_team_skill_stops_resolving_for_a_person_who_left_the_team(pool: PgPool) {
    insert_user(&pool, ALICE).await;
    insert_user(&pool, BOB).await;
    let team_id = insert_team(&pool, ALICE).await;
    sqlx::query("INSERT INTO team_user (user_id, team_id, team_role) VALUES ($1, $2, 'member')")
        .bind(BOB)
        .bind(team_id)
        .execute(&pool)
        .await
        .expect("join team");
    let bot_id = insert_owned_bot(&pool, BOB).await.to_string();
    let svc = SkillsRegistryServiceImpl::new(
        PgSkillsRegistryRepo::new(pool.clone()),
        FakeSkillSets::empty(),
    );
    let skill = svc
        .create_skill(
            ALICE,
            CreateRegisteredSkillCommand {
                title: Some("Team Triage".to_string()),
                markdown_body: Some("# Team triage".to_string()),
                scope_kind: Some(SkillScopeKind::Team),
                owner_team_id: Some(team_id),
                ..Default::default()
            },
        )
        .await
        .expect("create team skill");
    svc.create_binding(
        BOB,
        CreateSkillBindingCommand {
            target_kind: SkillBindingTargetKind::Agent,
            target_id: bot_id.clone(),
            skill_id: skill.id,
            pinned_revision_id: None,
            expected_sha256: None,
        },
    )
    .await
    .expect("a member binds the team skill");
    let resolve = || svc.resolve_bound_skills(BOB, SkillBindingTargetKind::Agent, &bot_id);
    assert_eq!(resolve().await.expect("member resolves").len(), 1);
    let session = svc
        .load_session_skill(
            BOB,
            "session-1",
            SessionLoadSkillCommand {
                skill_id: Some(skill.id),
                ..Default::default()
            },
        )
        .await
        .expect("member loads");
    assert_eq!(session.loaded_skills.len(), 1);

    sqlx::query("DELETE FROM team_user WHERE user_id = $1 AND team_id = $2")
        .bind(BOB)
        .bind(team_id)
        .execute(&pool)
        .await
        .expect("leave team");
    assert!(resolve().await.expect("former member resolves").is_empty());
    let session = svc
        .get_session_skills(BOB, "session-1")
        .await
        .expect("former member reads the session");
    assert!(session.loaded_skills.is_empty());
    assert!(session.effective_skills.is_empty());
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_frontmatter_update_keeps_a_body_saved_while_it_waited(pool: PgPool) {
    insert_user(&pool, ALICE).await;
    let svc = SkillsRegistryServiceImpl::new(
        PgSkillsRegistryRepo::new(pool.clone()),
        FakeSkillSets::empty(),
    );
    let skill = svc
        .create_skill(
            ALICE,
            CreateRegisteredSkillCommand {
                title: Some("Incident review".to_string()),
                markdown_body: Some("# Old text".to_string()),
                ..Default::default()
            },
        )
        .await
        .expect("create skill");

    // Another edit has written its new body and not committed yet.
    let body = "# New text";
    let revision_id = Uuid::now_v7();
    let mut edit = pool.begin().await.expect("begin edit");
    sqlx::query("SELECT id FROM skills WHERE id = $1 FOR UPDATE")
        .bind(skill.id)
        .execute(&mut *edit)
        .await
        .expect("lock skill");
    sqlx::query(
        "INSERT INTO skill_revisions (id, skill_id, revision_number, content_sha256, \
         markdown_body, frontmatter_json, created_by, created_at) \
         VALUES ($1, $2, 2, $3, $4, '{}', $5, now())",
    )
    .bind(revision_id)
    .bind(skill.id)
    .bind(compute_markdown_sha256(body))
    .bind(body)
    .bind(ALICE)
    .execute(&mut *edit)
    .await
    .expect("append body");
    sqlx::query("UPDATE skills SET latest_revision_id = $2 WHERE id = $1")
        .bind(skill.id)
        .bind(revision_id)
        .execute(&mut *edit)
        .await
        .expect("point at body");

    let frontmatter_edit = svc.update_skill(
        ALICE,
        skill.id,
        UpdateRegisteredSkillCommand {
            frontmatter_json: Some(serde_json::json!({ "owner": "ops" })),
            ..Default::default()
        },
    );
    let commit_once_it_waits = async {
        tokio::time::timeout(std::time::Duration::from_secs(20), async {
            loop {
                let waiting: bool = sqlx::query_scalar(
                    "SELECT EXISTS (SELECT 1 FROM pg_stat_activity \
                     WHERE datname = current_database() AND wait_event_type = 'Lock')",
                )
                .fetch_one(&pool)
                .await
                .expect("read waits");
                if waiting {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
        })
        .await
        .expect("the frontmatter edit waits for the lock");
        edit.commit().await.expect("commit body");
    };
    let (updated, ()) = tokio::join!(frontmatter_edit, commit_once_it_waits);

    let updated = updated.expect("update frontmatter");
    assert_eq!(updated.latest_revision_number, 3);
    assert_eq!(updated.latest_markdown_body, body);
    assert_eq!(updated.latest_content_sha256, compute_markdown_sha256(body));
    assert_eq!(updated.latest_frontmatter_json["owner"], "ops");
}
