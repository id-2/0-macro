//! Unit tests for [`SkillsRegistryServiceImpl`] domain invariants.

use bot_id::BotId;
use skills_core::service::test::FakeSkillSets;
use uuid::Uuid;

use crate::{
    models::{
        CreateRegisteredSkillCommand, CreateSkillBindingCommand, ListRegisteredSkillsQuery,
        SessionLoadSkillCommand, SessionUnloadSkillCommand, SkillBindingTargetKind,
        SkillRegistryError, SkillScopeKind, ToggleRegisteredSkillCommand,
        UpdateRegisteredSkillCommand, compute_markdown_sha256,
    },
    ports::SkillsRegistryService,
    service::SkillsRegistryServiceImpl,
    testing::InMemorySkillsRepo,
};

#[tokio::test]
async fn seeds_starter_catalog_and_supports_forking_into_personal_and_team_scopes() {
    let repo = InMemorySkillsRepo::default();
    let team_id = Uuid::now_v7();
    repo.add_team_member("user-a", team_id);
    let svc = SkillsRegistryServiceImpl::new(repo, FakeSkillSets::empty());

    let catalog = svc
        .list_skills("user-a", ListRegisteredSkillsQuery::default())
        .await
        .expect("list starter skills");
    assert_eq!(
        catalog.items.len(),
        crate::starter_catalog::builtin_starter_skills().len()
    );
    assert!(
        catalog
            .items
            .iter()
            .all(|item| item.scope_kind == SkillScopeKind::System && item.enabled)
    );

    let research_starter = catalog
        .items
        .iter()
        .find(|s| s.slug == "research-and-synthesis")
        .expect("research starter skill");

    // Starter skills are read-only; direct PATCH or DELETE is forbidden.
    let err = svc
        .update_skill(
            "user-a",
            research_starter.id,
            UpdateRegisteredSkillCommand {
                title: Some("Edited Starter".to_string()),
                ..Default::default()
            },
        )
        .await
        .expect_err("starter update must fail");
    assert!(matches!(err, SkillRegistryError::Forbidden(_)));

    let archive_err = svc
        .archive_skill("user-a", research_starter.id)
        .await
        .expect_err("starter archive must fail");
    assert!(matches!(archive_err, SkillRegistryError::Forbidden(_)));

    // Fork starter skill into personal scope.
    let forked = svc
        .create_skill(
            "user-a",
            CreateRegisteredSkillCommand {
                fork_from_skill_id: Some(research_starter.id),
                ..Default::default()
            },
        )
        .await
        .expect("fork starter skill");
    assert_eq!(forked.scope_kind, SkillScopeKind::Personal);
    assert_eq!(forked.forked_from_skill_id, Some(research_starter.id));
    assert_eq!(forked.title, "Research & Synthesis (Fork)");
    assert_eq!(forked.slug, "research-and-synthesis-fork");
    assert_eq!(forked.latest_revision_number, 1);
    assert_eq!(
        forked.latest_content_sha256,
        research_starter.latest_content_sha256
    );
    assert!(!forked.tags.contains(&"starter".to_string()));

    // Other users cannot see user-a's personal fork.
    let user_b_lookup = svc.get_skill("user-b", forked.id).await;
    assert!(matches!(user_b_lookup, Err(SkillRegistryError::NotFound)));

    // Non-team member cannot create a team skill under team_id.
    let non_member_team_create = svc
        .create_skill(
            "user-b",
            CreateRegisteredSkillCommand {
                scope_kind: Some(SkillScopeKind::Team),
                owner_team_id: Some(team_id),
                title: Some("Team Playbook".to_string()),
                markdown_body: Some("# Playbook\nFollow team steps.".to_string()),
                ..Default::default()
            },
        )
        .await;
    assert!(matches!(
        non_member_team_create,
        Err(SkillRegistryError::Forbidden(_))
    ));
}

#[tokio::test]
async fn appends_immutable_sha256_revisions_and_enforces_digest_pinned_bindings() {
    let repo = InMemorySkillsRepo::default();
    repo.add_binding_target(
        "user-a",
        SkillBindingTargetKind::Routine,
        "routine-daily-digest",
    );
    repo.add_binding_target("user-a", SkillBindingTargetKind::Agent, "agent-responder");
    let svc = SkillsRegistryServiceImpl::new(repo.clone(), FakeSkillSets::empty());

    let v1_body = "---\nowner: ops\n---\n# Incident Review\nStep 1: gather logs.";
    let created = svc
        .create_skill(
            "user-a",
            CreateRegisteredSkillCommand {
                title: Some("Incident Review".to_string()),
                description: Some("Post-incident review checklist".to_string()),
                tags: Some(vec!["Ops".to_string(), "Incident".to_string()]),
                markdown_body: Some(v1_body.to_string()),
                ..Default::default()
            },
        )
        .await
        .expect("create skill v1");

    let rev1_id = created.latest_revision_id;
    let rev1_sha = compute_markdown_sha256(v1_body);
    assert_eq!(created.latest_revision_number, 1);
    assert_eq!(created.latest_content_sha256, rev1_sha);
    assert_eq!(created.tags, vec!["ops", "incident"]);
    assert_eq!(created.latest_frontmatter_json["owner"], "ops");

    // Publish v2 markdown instructions: rev 1 must stay untouched and rev 2 appended.
    let v2_body =
        "---\nowner: ops\n---\n# Incident Review v2\nStep 1: gather logs.\nStep 2: timeline.";
    let updated = svc
        .update_skill(
            "user-a",
            created.id,
            UpdateRegisteredSkillCommand {
                markdown_body: Some(v2_body.to_string()),
                ..Default::default()
            },
        )
        .await
        .expect("publish v2 revision");

    let rev2_id = updated.latest_revision_id;
    let rev2_sha = compute_markdown_sha256(v2_body);
    assert_ne!(rev1_id, rev2_id);
    assert_eq!(updated.latest_revision_number, 2);
    assert_eq!(updated.latest_content_sha256, rev2_sha);
    assert_eq!(updated.revisions.len(), 2);
    assert_eq!(updated.revisions[0].revision_number, 2);
    assert_eq!(updated.revisions[0].content_sha256, rev2_sha);
    assert_eq!(updated.revisions[1].revision_number, 1);
    assert_eq!(updated.revisions[1].id, rev1_id);
    assert_eq!(updated.revisions[1].content_sha256, rev1_sha);
    assert_eq!(updated.revisions[1].markdown_body, v1_body);

    // Pin rev 1 explicitly to a routine with verified SHA-256 digest.
    let routine_binding = svc
        .create_binding(
            "user-a",
            CreateSkillBindingCommand {
                target_kind: SkillBindingTargetKind::Routine,
                target_id: "routine-daily-digest".to_string(),
                skill_id: created.id,
                pinned_revision_id: Some(rev1_id),
                expected_sha256: Some(rev1_sha.clone()),
            },
        )
        .await
        .expect("bind rev1 to routine");
    assert_eq!(routine_binding.pinned_revision_id, rev1_id);
    assert_eq!(routine_binding.pinned_revision_number, 1);
    assert_eq!(routine_binding.pinned_sha256, rev1_sha);

    // Binding with wrong expectedSha256 must fail with Conflict.
    let wrong_sha = "0".repeat(64);
    let mismatch_err = svc
        .create_binding(
            "user-a",
            CreateSkillBindingCommand {
                target_kind: SkillBindingTargetKind::Agent,
                target_id: "agent-responder".to_string(),
                skill_id: created.id,
                pinned_revision_id: Some(rev2_id),
                expected_sha256: Some(wrong_sha),
            },
        )
        .await
        .expect_err("wrong digest must be rejected");
    assert!(matches!(mismatch_err, SkillRegistryError::Conflict(_)));

    // Bind latest (rev 2) to an agent without explicit pinnedRevisionId.
    let agent_binding = svc
        .create_binding(
            "user-a",
            CreateSkillBindingCommand {
                target_kind: SkillBindingTargetKind::Agent,
                target_id: "agent-responder".to_string(),
                skill_id: created.id,
                pinned_revision_id: None,
                expected_sha256: None,
            },
        )
        .await
        .expect("bind latest rev2 to agent");
    assert_eq!(agent_binding.pinned_revision_id, rev2_id);
    assert_eq!(agent_binding.pinned_revision_number, 2);
    assert_eq!(agent_binding.pinned_sha256, rev2_sha);

    // Detail now reflects active_bindings_count == 2.
    let detail_with_bindings = svc
        .get_skill("user-a", created.id)
        .await
        .expect("get detail with bindings");
    assert_eq!(detail_with_bindings.active_bindings_count, 2);
    assert_eq!(detail_with_bindings.bindings.len(), 2);

    // Corrupted stored SHA-256 is caught on read.
    repo.corrupt_revision_sha(
        rev2_id,
        "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
    );
    let tampered_read = svc.get_skill("user-a", created.id).await;
    assert!(matches!(
        tampered_read,
        Err(SkillRegistryError::Conflict(_))
    ));
}

#[tokio::test]
async fn resolves_durable_session_load_unload_reload_and_live_runtime_toggle() {
    let repo = InMemorySkillsRepo::default();
    let svc = SkillsRegistryServiceImpl::new(repo, FakeSkillSets::empty());

    let custom = svc
        .create_skill(
            "user-a",
            CreateRegisteredSkillCommand {
                title: Some("SQL Triage".to_string()),
                markdown_body: Some("# SQL Triage v1\nInspect query plans.".to_string()),
                ..Default::default()
            },
        )
        .await
        .expect("create custom skill");

    // 1. Load by slug into session-1.
    let after_load = svc
        .load_session_skill(
            "user-a",
            "session-1",
            SessionLoadSkillCommand {
                slug: Some("sql-triage".to_string()),
                ..Default::default()
            },
        )
        .await
        .expect("load skill into session");
    assert_eq!(after_load.loaded_skills.len(), 1);
    assert_eq!(after_load.effective_skills.len(), 1);
    assert_eq!(after_load.effective_skills[0].revision_number, 1);
    assert_eq!(after_load.journal.len(), 1);

    // 2. Unload from session-1.
    let after_unload = svc
        .unload_session_skill(
            "user-a",
            "session-1",
            SessionUnloadSkillCommand {
                skill_id: Some(custom.id),
                slug: None,
            },
        )
        .await
        .expect("unload skill from session");
    assert!(after_unload.loaded_skills.is_empty());
    assert!(after_unload.effective_skills.is_empty());
    assert_eq!(after_unload.journal.len(), 2);

    // Publish revision 2, then reload into session-1.
    let custom_v2 = svc
        .update_skill(
            "user-a",
            custom.id,
            UpdateRegisteredSkillCommand {
                markdown_body: Some(
                    "# SQL Triage v2\nInspect query plans and index scans.".to_string(),
                ),
                ..Default::default()
            },
        )
        .await
        .expect("publish custom v2");

    let after_reload = svc
        .load_session_skill(
            "user-a",
            "session-1",
            SessionLoadSkillCommand {
                skill_id: Some(custom.id),
                ..Default::default()
            },
        )
        .await
        .expect("reload skill into session");
    assert_eq!(after_reload.loaded_skills.len(), 1);
    assert_eq!(after_reload.effective_skills.len(), 1);
    assert_eq!(
        after_reload.effective_skills[0].revision_id,
        custom_v2.latest_revision_id
    );
    assert_eq!(after_reload.effective_skills[0].revision_number, 2);
    assert_eq!(after_reload.journal.len(), 3);

    // 3. Toggle runtime `enabled = false` without restarting session-1:
    // loaded_skills retains the journal state, while effective_skills immediately drops it!
    svc.toggle_skill(
        "user-a",
        custom.id,
        ToggleRegisteredSkillCommand {
            enabled: false,
            team_id: None,
            pinned_revision_id: None,
        },
    )
    .await
    .expect("disable skill at runtime");

    let while_disabled = svc
        .get_session_skills("user-a", "session-1")
        .await
        .expect("get session while disabled");
    assert_eq!(while_disabled.loaded_skills.len(), 1);
    assert!(!while_disabled.loaded_skills[0].runtime_enabled);
    assert!(while_disabled.effective_skills.is_empty());

    // Re-enable runtime toggle: effective_skills immediately restores the loaded revision!
    svc.toggle_skill(
        "user-a",
        custom.id,
        ToggleRegisteredSkillCommand {
            enabled: true,
            team_id: None,
            pinned_revision_id: None,
        },
    )
    .await
    .expect("re-enable skill at runtime");

    let while_reenabled = svc
        .get_session_skills("user-a", "session-1")
        .await
        .expect("get session while re-enabled");
    assert_eq!(while_reenabled.effective_skills.len(), 1);
    assert_eq!(while_reenabled.effective_skills[0].revision_number, 2);
}

#[tokio::test]
async fn imports_drive_skill_documents_once_keeping_their_ids() {
    let repo = InMemorySkillsRepo::default();
    let document_id = Uuid::now_v7();
    repo.add_legacy_document(
        "user-a",
        crate::models::LegacySkillDocument {
            document_id,
            title: "Weekly Report".to_string(),
            description: "Use for the Friday report".to_string(),
        },
    );
    let svc = SkillsRegistryServiceImpl::new(repo, FakeSkillSets::empty());

    let pending = svc
        .list_unimported_legacy_skills("user-a")
        .await
        .expect("list pending");
    assert_eq!(pending.len(), 1);
    assert!(
        svc.list_unimported_legacy_skills("user-b")
            .await
            .expect("other user")
            .is_empty()
    );

    for _ in 0..2 {
        svc.import_legacy_skill(
            "user-a",
            pending[0].clone(),
            "# Weekly\nSummarize.".to_string(),
        )
        .await
        .expect("import is idempotent");
    }
    assert!(
        svc.list_unimported_legacy_skills("user-a")
            .await
            .expect("none pending")
            .is_empty()
    );
    let runtime = svc
        .read_runtime_skill("user-a", document_id)
        .await
        .expect("imported skill reads by its document id");
    assert_eq!(runtime.markdown_body, "# Weekly\nSummarize.");
    assert!(matches!(
        svc.read_runtime_skill("user-b", document_id).await,
        Err(SkillRegistryError::NotFound)
    ));
}

#[tokio::test]
async fn a_bot_gets_nothing_of_a_skill_its_owner_turned_off() {
    let bot = BotId::TEST_A;
    let target = bot.as_uuid().to_string();
    let repo = InMemorySkillsRepo::default();
    repo.add_binding_target("user-a", SkillBindingTargetKind::Agent, &target);
    let sets = FakeSkillSets::owning(&[bot]);
    let owner = SkillsRegistryServiceImpl::new(repo, sets.clone());
    let create = |title: &str| CreateRegisteredSkillCommand {
        title: Some(title.to_owned()),
        markdown_body: Some(format!("# {title}\n")),
        ..Default::default()
    };
    let off = owner
        .create_skill("user-a", create("Deploy"))
        .await
        .unwrap()
        .id;
    let on = owner
        .create_skill("user-a", create("Review"))
        .await
        .unwrap()
        .id;
    for skill_id in [off, on] {
        owner
            .create_binding(
                "user-a",
                CreateSkillBindingCommand {
                    target_kind: SkillBindingTargetKind::Agent,
                    target_id: target.clone(),
                    skill_id,
                    pinned_revision_id: None,
                    expected_sha256: None,
                },
            )
            .await
            .unwrap();
    }
    // Both were loaded before the owner turned one off.
    owner
        .record_routed_session_skills("user-a", "session", 0, &[off, on])
        .await
        .unwrap();
    sets.store(bot, off, false);

    let acting = owner.for_bot(bot);
    let listed = acting
        .list_skills("user-a", ListRegisteredSkillsQuery::default())
        .await
        .unwrap();
    let routable = acting.list_routable_skills("user-a", 256).await.unwrap();
    let session = acting
        .get_session_skills("user-a", "session")
        .await
        .unwrap();
    let rerouted = acting
        .record_routed_session_skills("user-a", "session", 1, &[off])
        .await
        .unwrap();
    let bound = acting
        .resolve_bound_skills("user-a", SkillBindingTargetKind::Agent, &target)
        .await
        .unwrap();
    assert!(listed.items.iter().all(|skill| skill.id != off));
    assert!(listed.items.iter().any(|skill| skill.id == on));
    assert!(routable.iter().all(|skill| skill.id != off));
    for state in [session, rerouted] {
        assert_eq!(state.loaded_skills.len(), 1);
        assert_eq!(state.effective_skills[0].skill_id, on);
        assert!(state.journal.iter().all(|entry| entry.skill_id != off));
    }
    assert_eq!(bound.len(), 1);
    assert_eq!(bound[0].skill_id, on);

    // Neither its id, its slug nor a copy of it gives the bot its text.
    let load = |skill_id, slug: Option<&str>| SessionLoadSkillCommand {
        skill_id,
        slug: slug.map(str::to_owned),
        revision_id: None,
    };
    let refused = [
        acting.get_skill("user-a", off).await.err(),
        acting
            .get_skill_by_id_or_slug("user-a", "deploy")
            .await
            .err(),
        acting.read_runtime_skill("user-a", off).await.err(),
        acting
            .load_session_skill("user-a", "session", load(Some(off), None))
            .await
            .err(),
        acting
            .load_session_skill("user-a", "session", load(None, Some("deploy")))
            .await
            .err(),
        acting
            .create_skill(
                "user-a",
                CreateRegisteredSkillCommand {
                    fork_from_skill_id: Some(off),
                    ..Default::default()
                },
            )
            .await
            .err(),
    ];
    for refusal in refused {
        assert!(matches!(refusal, Some(SkillRegistryError::Forbidden(_))));
    }

    // The owner, their other bots and Rox itself keep it.
    for other in [
        owner.for_bot(BotId::TEST_B),
        owner.for_bot(bot_id::ROX_NEW_BOT_ID),
        owner,
    ] {
        assert!(other.get_skill("user-a", off).await.is_ok());
        let state = other.get_session_skills("user-a", "session").await.unwrap();
        assert_eq!(state.loaded_skills.len(), 2);
    }
}

#[tokio::test]
async fn an_unreadable_skill_set_gives_a_bot_no_skills() {
    let owner =
        SkillsRegistryServiceImpl::new(InMemorySkillsRepo::default(), FakeSkillSets::unavailable());
    let bot = owner.for_bot(BotId::TEST_A);

    assert!(matches!(
        bot.list_routable_skills("user-a", 256).await,
        Err(SkillRegistryError::Internal(_))
    ));
    assert!(matches!(
        bot.get_session_skills("user-a", "session").await,
        Err(SkillRegistryError::Internal(_))
    ));
    assert!(
        !owner
            .list_routable_skills("user-a", 256)
            .await
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn a_frontmatter_update_appends_a_revision_with_the_same_body() {
    let svc = SkillsRegistryServiceImpl::new(InMemorySkillsRepo::default(), FakeSkillSets::empty());
    let created = svc
        .create_skill(
            "user-a",
            CreateRegisteredSkillCommand {
                title: Some("Incident Review".to_string()),
                markdown_body: Some("# Incident Review".to_string()),
                ..Default::default()
            },
        )
        .await
        .expect("create skill");

    let updated = svc
        .update_skill(
            "user-a",
            created.id,
            UpdateRegisteredSkillCommand {
                frontmatter_json: Some(serde_json::json!({ "owner": "ops" })),
                ..Default::default()
            },
        )
        .await
        .expect("update frontmatter");

    assert_eq!(updated.latest_revision_number, 2);
    assert_eq!(updated.latest_markdown_body, created.latest_markdown_body);
    assert_eq!(updated.latest_content_sha256, created.latest_content_sha256);
    assert_eq!(updated.latest_frontmatter_json["owner"], "ops");
}
