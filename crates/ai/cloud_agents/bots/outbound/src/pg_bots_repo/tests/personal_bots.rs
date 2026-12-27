use super::*;
use bots_core::{
    models::{MAX_PERSONAL_BOTS, PERSONAL_BOT_MODEL},
    ports::{KeyedPersonalBots, PersonalBotRefusal},
    proposals::NewPersonalBot,
};

pub(super) fn personal_req(handle: &str) -> CreateAgentRequest {
    CreateAgentRequest {
        harness: "in-memory".to_string(),
        default_model: "claude-sonnet-5-5".to_string(),
        is_coding: false,
        ..create_agent_req(handle, AgentChannelScope::All)
    }
}

/// Personal bots as they could exist before the limit: written straight to the
/// tables, the way the previous release wrote them.
async fn insert_old_personal_bots(pool: &PgPool, count: usize) -> anyhow::Result<Vec<BotId>> {
    let mut ids = Vec::new();
    for number in 0..count {
        let id = rox_uuid::generate_uuid_v7();
        sqlx::query!(
            "INSERT INTO bots (id, kind, name, handle, has_agent, owner_user_id) VALUES ($1, 'owned', 'Old', $2, true, $3)",
            id,
            format!("old-{number}"),
            USER_OWNER,
        )
        .execute(pool)
        .await?;
        sqlx::query!(
            "INSERT INTO agent_configs (bot_id, instructions, harness, default_model, channel_scope, is_coding) VALUES ($1, '', 'in-memory', 'claude-opus-4-5', 'all', false)",
            id,
        )
        .execute(pool)
        .await?;
        ids.push(BotId::new_from_uuid(id));
    }
    Ok(ids)
}

async fn stored_model(pool: &PgPool, bot_id: BotId) -> anyhow::Result<String> {
    Ok(sqlx::query_scalar!(
        "SELECT default_model FROM agent_configs WHERE bot_id = $1",
        bot_id.as_uuid(),
    )
    .fetch_one(pool)
    .await?)
}

fn refusal(result: Result<impl std::fmt::Debug, BotError>) -> PersonalBotRefusal {
    match result {
        Err(BotError::PersonalBotRefused(refusal)) => refusal,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn only_a_users_agent_on_the_built_in_runtime_is_personal(
    pool: PgPool,
) -> anyhow::Result<()> {
    let team_id = Uuid::new_v4();
    insert_team_user(&pool, team_id, USER_OWNER, "owner").await?;
    let service = service(&pool);

    let personal = service
        .create_agent(user_id(USER_OWNER), personal_req("mine"))
        .await?;
    let external = service
        .create_agent(
            user_id(USER_OWNER),
            create_agent_req("on-cursor", AgentChannelScope::All),
        )
        .await?;
    let mut team = personal_req("ours");
    team.team_id = Some(team_id);
    let team = service.create_agent(user_id(USER_OWNER), team).await?;

    assert!(personal.personal);
    assert_eq!(personal.default_model, None);
    assert_eq!(personal.run_model(), PERSONAL_BOT_MODEL);
    assert!(!external.personal);
    assert_eq!(external.default_model.as_deref(), Some("cursor-small"));
    assert!(!team.personal);
    assert_eq!(team.default_model.as_deref(), Some("claude-sonnet-5-5"));

    // What was returned is what is stored, for a list and a single read.
    let repo = PgBotsRepo::new(pool);
    for created in [personal, external, team] {
        let read = repo.get_agent(created.bot.id).await?.expect("stored agent");
        assert_eq!(
            repo.personal_owner(created.bot.id).await?,
            created.personal.then(|| user_id(USER_OWNER))
        );
        assert_eq!(read.personal, created.personal);
        assert_eq!(read.default_model, created.default_model);
        let listed = service.list_agents(user_id(USER_OWNER)).await?;
        let listed = listed
            .iter()
            .find(|agent| agent.bot.id == created.bot.id)
            .expect("listed agent");
        assert_eq!(listed.personal, created.personal);
        assert_eq!(listed.default_model, created.default_model);

        // It is still known of a deleted one.
        repo.delete_bot(created.bot.id).await?.expect("live bot");
        assert_eq!(
            repo.is_personal(created.bot.id).await?,
            Some(created.personal)
        );
    }
    let unknown = BotId::new_from_uuid(Uuid::new_v4());
    assert_eq!(repo.is_personal(unknown).await?, None);
    Ok(())
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_personal_handle_is_lowercase_and_free_of_the_owners_and_teams_bots(
    pool: PgPool,
) -> anyhow::Result<()> {
    let team_id = Uuid::new_v4();
    insert_team_user(&pool, team_id, USER_OWNER, "owner").await?;
    let service = service(&pool);
    let mut team = create_agent_req("deploys", AgentChannelScope::All);
    team.team_id = Some(team_id);
    service.create_agent(user_id(USER_OWNER), team).await?;

    let mail = service
        .create_agent(user_id(USER_OWNER), personal_req("Mail"))
        .await?;
    assert_eq!(mail.bot.handle, "mail");

    for taken in ["mail", "MAIL", "Deploys"] {
        let refused = service
            .create_agent(user_id(USER_OWNER), personal_req(taken))
            .await;
        assert_eq!(refusal(refused), PersonalBotRefusal::HandleTaken, "{taken}");
    }
    let reserved = service
        .create_agent(user_id(USER_OWNER), personal_req("Cursor"))
        .await;
    assert!(matches!(reserved, Err(BotError::BadRequest(message)) if message.contains("@cursor")));

    // Someone else may have the same handle, and so may the owner's agent on
    // another runtime or their webhook bot.
    service
        .create_agent(user_id(USER_OTHER), personal_req("mail"))
        .await?;
    service
        .create_agent(
            user_id(USER_OWNER),
            create_agent_req("mail", AgentChannelScope::All),
        )
        .await?;
    service
        .create_bot(user_id(USER_OWNER), create_req("mail"))
        .await?;
    Ok(())
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn renaming_a_personal_bot_follows_the_same_handle_rules(pool: PgPool) -> anyhow::Result<()> {
    let service = service(&pool);
    service
        .create_agent(user_id(USER_OWNER), personal_req("mail"))
        .await?;
    let notes = service
        .create_agent(user_id(USER_OWNER), personal_req("notes"))
        .await?;
    let rename = |handle: &str| PatchBotRequest {
        name: None,
        handle: Some(handle.to_string()),
        description: None,
        avatar_url: None,
        has_agent: None,
    };

    let taken = service
        .patch_bot(user_id(USER_OWNER), notes.bot.id, rename("Mail"))
        .await;
    assert_eq!(refusal(taken), PersonalBotRefusal::HandleTaken);
    assert!(matches!(
        service
            .patch_bot(user_id(USER_OWNER), notes.bot.id, rename("codex"))
            .await,
        Err(BotError::BadRequest(_))
    ));

    let renamed = service
        .patch_bot(user_id(USER_OWNER), notes.bot.id, rename("Journal"))
        .await?;
    assert_eq!(renamed.handle, "journal");
    // The handle it gave up is free again.
    service
        .create_agent(user_id(USER_OWNER), personal_req("notes"))
        .await?;
    Ok(())
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn concurrent_creates_with_one_handle_make_one_bot(pool: PgPool) -> anyhow::Result<()> {
    let service = service(&pool);

    let (first, second) = tokio::join!(
        service.create_agent(user_id(USER_OWNER), personal_req("mail")),
        service.create_agent(user_id(USER_OWNER), personal_req("mail")),
    );

    let (created, refused): (Vec<_>, Vec<_>) = [first, second].into_iter().partition(Result::is_ok);
    assert_eq!(created.len(), 1);
    assert_eq!(
        refusal(refused.into_iter().next().expect("one is refused")),
        PersonalBotRefusal::HandleTaken
    );
    Ok(())
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_bot_is_created_once_under_a_chosen_id(pool: PgPool) -> anyhow::Result<()> {
    let service = service(&pool);
    let bot_id = BotId::new_from_uuid(Uuid::now_v7());
    let new_bot = || NewPersonalBot::from(&personal_req("mail"));
    let create = |user: &str| service.create_personal_bot(user_id(user), bot_id, new_bot());

    let (first, second) = tokio::join!(create(USER_OWNER), create(USER_OWNER));
    assert_eq!(first?.bot.id, bot_id);
    assert_eq!(second?.bot.id, bot_id);
    assert_eq!(service.list_agents(user_id(USER_OWNER)).await?.len(), 1);

    // The id gives away nobody else's bot, and brings no deleted one back.
    assert!(matches!(
        create(USER_OTHER).await,
        Err(BotError::NotFound(_))
    ));
    service.delete_bot(user_id(USER_OWNER), bot_id).await?;
    assert!(matches!(
        create(USER_OWNER).await,
        Err(BotError::NotFound(_))
    ));
    assert!(service.list_agents(user_id(USER_OWNER)).await?.is_empty());
    Ok(())
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn concurrent_creates_never_pass_the_limit(pool: PgPool) -> anyhow::Result<()> {
    let mut creates = tokio::task::JoinSet::new();
    for number in 0..10 {
        let service = service(&pool);
        creates.spawn(async move {
            service
                .create_agent(user_id(USER_OWNER), personal_req(&format!("bot-{number}")))
                .await
        });
    }

    let mut created = 0;
    for result in creates.join_all().await {
        match result {
            Ok(_) => created += 1,
            refused => assert_eq!(refusal(refused), PersonalBotRefusal::LimitReached),
        }
    }
    assert_eq!(created, MAX_PERSONAL_BOTS);
    assert_eq!(
        service(&pool).list_agents(user_id(USER_OWNER)).await?.len(),
        MAX_PERSONAL_BOTS
    );
    Ok(())
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn someone_with_eight_old_agents_keeps_and_edits_them_but_creates_none(
    pool: PgPool,
) -> anyhow::Result<()> {
    let old = insert_old_personal_bots(&pool, 8).await?;
    let service = service(&pool);

    let listed = service.list_agents(user_id(USER_OWNER)).await?;
    assert_eq!(listed.len(), 8);
    assert!(listed.iter().all(|agent| agent.personal));

    let refused = service
        .create_agent(user_id(USER_OWNER), personal_req("ninth"))
        .await;
    assert_eq!(refusal(refused), PersonalBotRefusal::LimitReached);
    let edited = service
        .patch_agent(
            user_id(USER_OWNER),
            old[0],
            PatchAgentRequest {
                instructions: Some("Answer briefly.".to_string()),
                ..PatchAgentRequest::default()
            },
        )
        .await?;
    assert_eq!(edited.instructions, "Answer briefly.");

    // An agent on another runtime does not count, until it moves to this one.
    let external = service
        .create_agent(
            user_id(USER_OWNER),
            create_agent_req("on-cursor", AgentChannelScope::All),
        )
        .await?;
    let moved = service
        .update_agent(
            user_id(USER_OWNER),
            external.bot.id,
            update_agent_req("on-cursor", AgentChannelScope::All),
        )
        .await;
    assert_eq!(refusal(moved), PersonalBotRefusal::LimitReached);
    let external = PgBotsRepo::new(pool)
        .get_agent(external.bot.id)
        .await?
        .expect("the refused move changed nothing");
    assert_eq!(external.harness, "cursor");
    assert!(!external.personal);
    Ok(())
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn nobody_chooses_a_personal_bots_model_or_runtime(pool: PgPool) -> anyhow::Result<()> {
    let bot_id = insert_old_personal_bots(&pool, 1).await?[0];
    let service = service(&pool);

    // The model saved before is kept and never used.
    let old = PgBotsRepo::new(pool.clone())
        .get_agent(bot_id)
        .await?
        .expect("old agent");
    assert_eq!(old.run_model(), PERSONAL_BOT_MODEL);

    for patch in [
        PatchAgentRequest {
            default_model: Some("claude-opus-4-5".to_string()),
            ..PatchAgentRequest::default()
        },
        PatchAgentRequest {
            harness: Some(AgentHarnessSelection {
                harness: "cursor".to_string(),
                harness_id: None,
            }),
            ..PatchAgentRequest::default()
        },
    ] {
        assert!(matches!(
            service
                .patch_agent(user_id(USER_OWNER), bot_id, patch)
                .await,
            Err(BotError::BadRequest(_))
        ));
    }

    // The settings form still sends both; they change nothing.
    let mut form = update_agent_req("old-0", AgentChannelScope::All);
    form.harness = "cursor".to_string();
    form.default_model = "cursor-small".to_string();
    let saved = service
        .update_agent(user_id(USER_OWNER), bot_id, form)
        .await?;
    assert_eq!(saved.bot.name, "Updated bug fixer");
    assert_eq!(saved.harness, "in-memory");
    assert_eq!(saved.default_model, None);
    assert_eq!(saved.run_model(), PERSONAL_BOT_MODEL);
    assert_eq!(stored_model(&pool, bot_id).await?, "claude-opus-4-5");
    Ok(())
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn an_agent_given_to_a_team_stops_being_personal(pool: PgPool) -> anyhow::Result<()> {
    let team_id = Uuid::new_v4();
    insert_team_user(&pool, team_id, USER_OWNER, "owner").await?;
    let service = service(&pool);
    let bot = service
        .create_agent(user_id(USER_OWNER), personal_req("mail"))
        .await?;

    let mut share = update_agent_req("mail", AgentChannelScope::All);
    share.team_id = Some(team_id);
    let shared = service
        .update_agent(user_id(USER_OWNER), bot.bot.id, share)
        .await?;
    assert!(!shared.personal);
    assert_eq!(shared.default_model.as_deref(), Some("claude-sonnet-5-5"));

    let taken_back = service
        .update_agent(
            user_id(USER_OWNER),
            bot.bot.id,
            update_agent_req("mail", AgentChannelScope::All),
        )
        .await?;
    assert!(taken_back.personal);
    assert_eq!(taken_back.default_model, None);
    Ok(())
}

/// The migration that precedes the unique index renames the later of two
/// personal bots with one handle, past every handle the owner already uses.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn duplicate_handles_are_renamed_before_they_must_be_unique(
    pool: PgPool,
) -> anyhow::Result<()> {
    let bots = insert_old_personal_bots(&pool, 3).await?;
    let external = service(&pool)
        .create_agent(
            user_id(USER_OWNER),
            create_agent_req("mail", AgentChannelScope::All),
        )
        .await?;
    sqlx::query("DROP INDEX bots_personal_handle_idx")
        .execute(&pool)
        .await?;
    for (bot_id, handle) in [(bots[0], "mail"), (bots[1], "mail"), (bots[2], "mail-2")] {
        sqlx::query!(
            "UPDATE bots SET handle = $2 WHERE id = $1",
            bot_id.as_uuid(),
            handle,
        )
        .execute(&pool)
        .await?;
    }

    let mut tx = pool.begin().await?;
    sqlx::raw_sql(include_str!(
        "../../../../../../../rox_db/rox_db_client/migrations/20261222230002_personal_bots_distinct_handles.sql"
    ))
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    let repo = PgBotsRepo::new(pool);
    let mut handles = Vec::new();
    for bot_id in [bots[0], bots[1], bots[2], external.bot.id] {
        handles.push(repo.get_bot(bot_id).await?.expect("live bot").handle);
    }
    assert_eq!(handles, ["mail", "mail-3", "mail-2", "mail"]);
    Ok(())
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_channels_list_says_which_bots_are_personal(pool: PgPool) -> anyhow::Result<()> {
    let service = service(&pool);
    let channel_id = Uuid::new_v4();
    insert_channel(&pool, channel_id).await?;
    let personal = service
        .create_agent(user_id(USER_OWNER), personal_req("mail"))
        .await?;
    let other = service
        .create_bot(user_id(USER_OWNER), create_req("webhook"))
        .await?;
    for bot in [personal.bot.id, other.id] {
        service
            .add_bot_to_channel(channel_member_receipt(USER_OWNER, channel_id), bot)
            .await?;
    }

    let listed: Vec<_> = service
        .list_channel_bots(channel_id)
        .await?
        .into_iter()
        .map(|listed| (listed.bot.id, listed.personal))
        .collect();

    assert_eq!(listed, [(personal.bot.id, true), (other.id, false)]);
    Ok(())
}
