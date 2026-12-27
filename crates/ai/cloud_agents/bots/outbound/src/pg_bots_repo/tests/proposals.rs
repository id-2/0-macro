use super::{personal_bots::personal_req, *};
use bots_core::{
    models::{AgentChannelSelection, MAX_PERSONAL_BOTS},
    ports::PersonalBotRefusal,
    proposals::{
        BotCaller, BotChangeGate, BotProposal, BotProposalService, BotProposals, BotRoutineChanges,
        BotRoutinePriority, BotSkillChanges, ProposalRefusal, ProposalStatus, ProposalSubject,
        ProposeBotChangeRequest, ProposedChange, RequestedChange, RoutineChange,
    },
};

const PROGRAM: BotCaller = BotCaller::Program { bot_id: None };

type Bots = BotServiceImpl<PgBotsRepo, NoopMacroEventBroker, TeamAgentHarnesses>;

/// Skills and routines whose version the test moves.
#[derive(Default)]
struct Abilities {
    version: Mutex<Option<String>>,
    enabled_skills: Mutex<Vec<Uuid>>,
    routine_changes: Mutex<Vec<RoutineChange>>,
}

impl Abilities {
    fn subject(&self) -> ProposalSubject {
        ProposalSubject {
            name: Some("Weekly report".to_owned()),
            version: self.version.lock().unwrap().clone(),
        }
    }
}

struct Shared(Arc<Abilities>);

#[async_trait::async_trait]
impl BotSkillChanges for Shared {
    async fn skill(
        &self,
        _: &RoxUserIdStr<'static>,
        _: BotId,
        _: Uuid,
    ) -> Result<ProposalSubject, BotError> {
        Ok(self.0.subject())
    }

    async fn enable_skill(
        &self,
        _: &RoxUserIdStr<'static>,
        _: BotId,
        skill_id: Uuid,
    ) -> Result<(), BotError> {
        self.0.enabled_skills.lock().unwrap().push(skill_id);
        Ok(())
    }
}

#[async_trait::async_trait]
impl BotRoutineChanges for Shared {
    async fn routine(
        &self,
        _: &RoxUserIdStr<'static>,
        _: BotId,
        _: Uuid,
    ) -> Result<ProposalSubject, BotError> {
        Ok(self.0.subject())
    }

    async fn change_routine(
        &self,
        _: &RoxUserIdStr<'static>,
        _: BotId,
        _: Uuid,
        change: RoutineChange,
    ) -> Result<(), BotError> {
        self.0.routine_changes.lock().unwrap().push(change);
        Ok(())
    }
}

fn proposals(pool: &PgPool, abilities: &Arc<Abilities>) -> BotProposalService<Bots, PgBotsRepo> {
    BotProposalService::new(
        service(pool),
        PgBotsRepo::new(pool.clone()),
        Arc::new(Shared(abilities.clone())),
        Arc::new(Shared(abilities.clone())),
    )
}

fn instructions(text: &str) -> PatchAgentRequest {
    PatchAgentRequest {
        instructions: Some(text.to_owned()),
        ..PatchAgentRequest::default()
    }
}

async fn propose_instructions(bots: &Bots, bot_id: BotId, text: &str) -> BotProposal {
    bots.hold_for_owner(
        user_id(USER_OWNER),
        PROGRAM,
        RequestedChange::Configure(bot_id, &instructions(text)),
    )
    .await
    .expect("the change is proposed")
    .expect("a program's change is held")
}

fn owner_only(result: Result<Option<BotProposal>, BotError>) -> bool {
    matches!(result, Err(BotError::OwnerOnly(_)))
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_programs_edit_waits_for_the_owner(pool: PgPool) -> anyhow::Result<()> {
    insert_user(&pool, USER_OWNER).await?;
    let bots = service(&pool);
    let proposals = proposals(&pool, &Arc::default());
    let owner = user_id(USER_OWNER);
    let bot = bots
        .create_agent(owner.clone(), personal_req("mail"))
        .await?;
    let bot_id = bot.bot.id;

    let proposed = propose_instructions(&bots, bot_id, "Sort my mail.").await;
    let unchanged = bots.manageable_agent(owner.clone(), bot_id).await?;
    assert_eq!(unchanged.instructions, bot.instructions);
    let previous = proposed.previous.clone().expect("the text it replaces");
    assert_eq!(previous.instructions, Some(bot.instructions));
    assert_eq!(previous.name, None);

    // Asking again keeps one card.
    let again = propose_instructions(&bots, bot_id, "Sort my mail.").await;
    assert_eq!(again.id, proposed.id);
    assert_eq!(
        proposals.pending(owner.clone(), Some(bot_id)).await?.len(),
        1
    );

    // A program can answer no proposal, its own included.
    for refused in [
        proposals.apply(owner.clone(), PROGRAM, proposed.id).await,
        proposals.reject(owner.clone(), PROGRAM, proposed.id).await,
    ] {
        assert!(matches!(refused, Err(BotError::OwnerOnly(_))));
    }

    let applied = proposals
        .apply(owner.clone(), BotCaller::Owner, proposed.id)
        .await?;
    assert_eq!(applied.status, ProposalStatus::Applied);
    let changed = bots.manageable_agent(owner.clone(), bot_id).await?;
    assert_eq!(changed.instructions, "Sort my mail.");
    assert_eq!(changed.bot.name, bot.bot.name);
    assert!(proposals.pending(owner.clone(), None).await?.is_empty());

    // A second tap changes nothing and is no error.
    let repeated = proposals
        .apply(owner.clone(), BotCaller::Owner, proposed.id)
        .await?;
    assert_eq!(repeated.status, ProposalStatus::Applied);
    let same = bots.manageable_agent(owner, bot_id).await?;
    assert_eq!(same.bot.updated_at, changed.bot.updated_at);
    Ok(())
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_proposal_made_before_the_owners_own_edit_is_refused(pool: PgPool) -> anyhow::Result<()> {
    insert_user(&pool, USER_OWNER).await?;
    let bots = service(&pool);
    let proposals = proposals(&pool, &Arc::default());
    let owner = user_id(USER_OWNER);
    let bot_id = bots
        .create_agent(owner.clone(), personal_req("mail"))
        .await?
        .bot
        .id;
    let proposed = propose_instructions(&bots, bot_id, "Sort my mail.").await;

    bots.patch_agent(owner.clone(), bot_id, instructions("Mine."))
        .await?;
    let refused = proposals
        .apply(owner.clone(), BotCaller::Owner, proposed.id)
        .await;

    let Err(BotError::Proposal(refusal)) = refused else {
        panic!("expected a refusal, got {refused:?}");
    };
    let ProposalRefusal::Stale { current } = *refusal else {
        panic!("expected a stale proposal, got {refusal:?}");
    };
    assert_eq!(current.unwrap().instructions.as_deref(), Some("Mine."));
    let kept = bots.manageable_agent(owner.clone(), bot_id).await?;
    assert_eq!(kept.instructions, "Mine.");
    assert!(proposals.pending(owner, None).await?.is_empty());
    Ok(())
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_rejected_or_expired_proposal_never_applies(pool: PgPool) -> anyhow::Result<()> {
    insert_user(&pool, USER_OWNER).await?;
    insert_user(&pool, USER_OTHER).await?;
    let bots = service(&pool);
    let proposals = proposals(&pool, &Arc::default());
    let owner = user_id(USER_OWNER);
    let bot = bots
        .create_agent(owner.clone(), personal_req("mail"))
        .await?;
    let rejected = propose_instructions(&bots, bot.bot.id, "One.").await;
    let expired = propose_instructions(&bots, bot.bot.id, "Two.").await;

    let someone_else = proposals
        .apply(user_id(USER_OTHER), BotCaller::Owner, rejected.id)
        .await;
    assert!(matches!(someone_else, Err(BotError::NotFound(_))));

    proposals
        .reject(owner.clone(), BotCaller::Owner, rejected.id)
        .await?;
    sqlx::query!(
        "UPDATE bot_change_proposals SET expires_at = now() - interval '1 second' WHERE id = $1",
        expired.id,
    )
    .execute(&pool)
    .await?;

    for (id, status) in [
        (rejected.id, ProposalStatus::Rejected),
        (expired.id, ProposalStatus::Expired),
    ] {
        let refused = proposals.apply(owner.clone(), BotCaller::Owner, id).await;
        assert!(
            matches!(&refused, Err(BotError::Proposal(refusal)) if **refusal == ProposalRefusal::Closed(status)),
            "{refused:?}"
        );
    }
    let kept = bots.manageable_agent(owner, bot.bot.id).await?;
    assert_eq!(kept.instructions, bot.instructions);
    Ok(())
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_new_bot_is_checked_against_the_limit_and_handles_when_approved(
    pool: PgPool,
) -> anyhow::Result<()> {
    insert_user(&pool, USER_OWNER).await?;
    let bots = service(&pool);
    let proposals = proposals(&pool, &Arc::default());
    let owner = user_id(USER_OWNER);
    let mut last = None;
    for number in 0..MAX_PERSONAL_BOTS {
        let created = bots
            .create_agent(owner.clone(), personal_req(&format!("bot-{number}")))
            .await?;
        last = Some(created.bot.id);
    }
    let last = last.expect("a bot was created");

    let mut request = create_req("BOT-0");
    request.has_agent = Some(true);
    let proposed = bots
        .hold_for_owner(
            owner.clone(),
            BotCaller::Program { bot_id: Some(last) },
            RequestedChange::CreateBot(&request),
        )
        .await?
        .expect("a new bot is held");
    // It waits in the chat of the bot that asked for it.
    assert_eq!(
        proposals.pending(owner.clone(), Some(last)).await?,
        vec![proposed.clone()]
    );

    let full = proposals
        .apply(owner.clone(), BotCaller::Owner, proposed.id)
        .await;
    assert!(matches!(
        full,
        Err(BotError::PersonalBotRefused(
            PersonalBotRefusal::LimitReached
        ))
    ));

    // Room alone is not enough while the handle is taken.
    bots.delete_bot(owner.clone(), last).await?;
    let taken = proposals
        .apply(owner.clone(), BotCaller::Owner, proposed.id)
        .await;
    assert!(matches!(
        taken,
        Err(BotError::PersonalBotRefused(
            PersonalBotRefusal::HandleTaken
        ))
    ));

    let first = bots.list_agents(owner.clone()).await?[0].bot.id;
    bots.delete_bot(owner.clone(), first).await?;
    let applied = proposals
        .apply(owner.clone(), BotCaller::Owner, proposed.id)
        .await?;
    let created = bots
        .manageable_agent(owner, applied.bot_id.expect("the created bot"))
        .await?;
    assert!(created.personal);
    assert_eq!(created.bot.handle, "bot-0");
    Ok(())
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn programs_cannot_go_around_the_owner(pool: PgPool) -> anyhow::Result<()> {
    let team_id = Uuid::new_v4();
    insert_team_user(&pool, team_id, USER_OWNER, "owner").await?;
    let bots = service(&pool);
    let owner = user_id(USER_OWNER);
    let hold = |change| bots.hold_for_owner(user_id(USER_OWNER), PROGRAM, change);
    let bot = bots
        .create_agent(owner.clone(), personal_req("mail"))
        .await?;
    let external = bots
        .create_agent(
            owner.clone(),
            create_agent_req("on-cursor", AgentChannelScope::All),
        )
        .await?;
    let webhook = bots.create_bot(owner.clone(), create_req("alerts")).await?;

    // Deleting it, or giving it away.
    assert!(owner_only(hold(RequestedChange::Delete(bot.bot.id)).await));
    let mut give_away = update_agent_req("mail", AgentChannelScope::All);
    give_away.team_id = Some(team_id);
    assert!(owner_only(
        hold(RequestedChange::Replace(bot.bot.id, &give_away)).await
    ));

    // Making a personal bot out of something that is not held back.
    let to_built_in = PatchAgentRequest {
        harness: Some(AgentHarnessSelection {
            harness: "in-memory".to_owned(),
            harness_id: None,
        }),
        ..PatchAgentRequest::default()
    };
    assert!(owner_only(
        hold(RequestedChange::Configure(external.bot.id, &to_built_in)).await
    ));
    let to_built_in = update_agent_req("on-cursor", AgentChannelScope::All);
    assert!(owner_only(
        hold(RequestedChange::Replace(external.bot.id, &to_built_in)).await
    ));
    let to_agent = PatchBotRequest {
        name: None,
        handle: None,
        description: None,
        avatar_url: None,
        has_agent: Some(true),
    };
    assert!(owner_only(
        hold(RequestedChange::Profile(webhook.id, &to_agent)).await
    ));

    // A whole replacement proposes only what differs.
    let mut replacement = update_agent_req("Mail", AgentChannelScope::All);
    replacement.name = bot.bot.name.clone();
    replacement.description = bot.bot.description.clone();
    replacement.avatar_url = bot.bot.avatar_url.clone();
    let proposed = hold(RequestedChange::Replace(bot.bot.id, &replacement))
        .await?
        .expect("a replacement is held");
    let ProposedChange::EditBot(edit) = proposed.change else {
        panic!("expected an edit, got {:?}", proposed.change);
    };
    assert_eq!(edit.instructions, Some(replacement.instructions));
    assert_eq!(edit.name, None);
    assert_eq!(edit.channels, None);
    assert_eq!(edit.is_coding, None);

    // The person making the same change is not held back.
    let person = bots
        .hold_for_owner(
            owner,
            BotCaller::Owner,
            RequestedChange::Configure(bot.bot.id, &instructions("Mine.")),
        )
        .await?;
    assert_eq!(person, None);
    Ok(())
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn team_agents_are_never_held_back(pool: PgPool) -> anyhow::Result<()> {
    let team_id = Uuid::new_v4();
    insert_team_user(&pool, team_id, USER_OWNER, "owner").await?;
    let bots = service(&pool);
    let mut request = personal_req("ours");
    request.team_id = Some(team_id);
    let agent = bots
        .create_agent(user_id(USER_OWNER), request.clone())
        .await?;
    let id = agent.bot.id;
    let mut replacement = update_agent_req("ours", AgentChannelScope::All);
    replacement.team_id = Some(team_id);
    let mut bot = create_req("ours-too");
    bot.team_id = Some(team_id);
    bot.has_agent = Some(true);
    let rename = PatchBotRequest {
        name: Some("Ours".to_owned()),
        handle: None,
        description: None,
        avatar_url: None,
        has_agent: None,
    };

    for change in [
        RequestedChange::Configure(id, &instructions("Together.")),
        RequestedChange::Replace(id, &replacement),
        RequestedChange::Profile(id, &rename),
        RequestedChange::CreateAgent(&request),
        RequestedChange::CreateBot(&bot),
        RequestedChange::Delete(id),
    ] {
        let held = bots
            .hold_for_owner(user_id(USER_OWNER), PROGRAM, change)
            .await?;
        assert_eq!(held, None, "{change:?}");
    }
    Ok(())
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn joining_a_channel_waits_for_the_owner(pool: PgPool) -> anyhow::Result<()> {
    insert_user(&pool, USER_OWNER).await?;
    let (home, other) = (Uuid::new_v4(), Uuid::new_v4());
    for channel in [home, other] {
        insert_channel_member(&pool, channel, USER_OWNER).await?;
    }
    let bots = service(&pool);
    let proposals = proposals(&pool, &Arc::default());
    let owner = user_id(USER_OWNER);
    let mut request = personal_req("mail");
    request.channel_scope = AgentChannelScope::Selected;
    request.channel_ids = vec![home];
    let bot_id = bots.create_agent(owner.clone(), request).await?.bot.id;

    let proposed = bots
        .hold_for_owner(
            owner.clone(),
            PROGRAM,
            RequestedChange::JoinChannel(bot_id, other),
        )
        .await?
        .expect("joining is held");
    let before = bots.manageable_agent(owner.clone(), bot_id).await?;
    assert_eq!(before.channel_ids, vec![home]);

    proposals
        .apply(owner.clone(), BotCaller::Owner, proposed.id)
        .await?;
    let mut after = bots.manageable_agent(owner, bot_id).await?.channel_ids;
    after.sort_unstable();
    let mut both = vec![home, other];
    both.sort_unstable();
    assert_eq!(after, both);
    Ok(())
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn an_approved_skill_or_routine_change_reaches_its_owner_domain(
    pool: PgPool,
) -> anyhow::Result<()> {
    insert_user(&pool, USER_OWNER).await?;
    let bots = service(&pool);
    let abilities = Arc::new(Abilities::default());
    let proposals = proposals(&pool, &abilities);
    let owner = user_id(USER_OWNER);
    let bot_id = bots
        .create_agent(owner.clone(), personal_req("mail"))
        .await?
        .bot
        .id;
    let (skill_id, routine_id) = (Uuid::new_v4(), Uuid::new_v4());
    let propose = |request| proposals.propose(user_id(USER_OWNER), Some(bot_id), bot_id, request);

    let skill = propose(ProposeBotChangeRequest::EnableSkill { skill_id }).await?;
    assert_eq!(skill.subject.as_deref(), Some("Weekly report"));
    let priority = propose(ProposeBotChangeRequest::SetRoutinePriority {
        routine_id,
        priority: BotRoutinePriority::Important,
    })
    .await?;
    let enable = propose(ProposeBotChangeRequest::EnableRoutine { routine_id }).await?;
    assert!(abilities.enabled_skills.lock().unwrap().is_empty());

    for proposal in [&skill, &priority] {
        proposals
            .apply(owner.clone(), BotCaller::Owner, proposal.id)
            .await?;
    }
    assert_eq!(*abilities.enabled_skills.lock().unwrap(), vec![skill_id]);

    // The routine was edited after the proposal to turn it on.
    *abilities.version.lock().unwrap() = Some("2".to_owned());
    let stale = proposals.apply(owner, BotCaller::Owner, enable.id).await;
    assert!(
        matches!(&stale, Err(BotError::Proposal(refusal)) if **refusal == ProposalRefusal::Stale { current: None }),
        "{stale:?}"
    );
    assert_eq!(
        *abilities.routine_changes.lock().unwrap(),
        vec![RoutineChange::SetPriority(BotRoutinePriority::Important)]
    );
    Ok(())
}

#[test]
fn a_selection_survives_storage() {
    let change = ProposedChange::EditBot(bots_core::proposals::BotEdit {
        channels: Some(AgentChannelSelection {
            channel_scope: AgentChannelScope::Selected,
            channel_ids: vec![Uuid::nil()],
        }),
        ..Default::default()
    });
    let stored = serde_json::to_value(&change).unwrap();
    assert_eq!(
        stored,
        json!({
            "kind": "edit_bot",
            "channels": {
                "channel_scope": "selected",
                "channel_ids": ["00000000-0000-0000-0000-000000000000"],
            },
        })
    );
    assert_eq!(
        serde_json::from_value::<ProposedChange>(stored).unwrap(),
        change
    );
}
