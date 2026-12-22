use super::{personal_bots::personal_req, *};
use bots_core::{
    lifecycle::{
        BotCleanupStep, BotLifecycle, BotLifecycleService, BotPausedBy, BotPauses,
        BotRoutineBlocks, BotRuns, RunsToStop,
    },
    proposals::{BotCaller, BotChangeGate, RequestedChange},
};

const PROGRAM: BotCaller = BotCaller::Program { bot_id: None };

type Bots = BotServiceImpl<PgBotsRepo, NoopMacroEventBroker, TeamAgentHarnesses>;

/// Records what the lifecycle asked of the other domains, in order. The names
/// in `failing` fail.
#[derive(Clone, Default)]
struct Domains {
    calls: Arc<Mutex<Vec<String>>>,
    failing: Arc<Mutex<Vec<&'static str>>>,
}

impl Domains {
    fn call(&self, name: &'static str, detail: &str) -> Result<(), anyhow::Error> {
        if self.failing.lock().unwrap().contains(&name) {
            anyhow::bail!("{name} is down");
        }
        self.calls.lock().unwrap().push(format!("{name}{detail}"));
        Ok(())
    }

    fn take(&self) -> Vec<String> {
        std::mem::take(&mut *self.calls.lock().unwrap())
    }

    fn fail(&self, names: &[&'static str]) {
        *self.failing.lock().unwrap() = names.to_vec();
    }
}

#[async_trait::async_trait]
impl BotRuns for Domains {
    async fn stop(
        &self,
        _: &RoxUserIdStr<'static>,
        _: BotId,
        runs: RunsToStop,
    ) -> Result<(), anyhow::Error> {
        self.call("stop", &format!(" {runs:?}"))
    }

    async fn close_chats(&self, _: &RoxUserIdStr<'static>, _: BotId) -> Result<(), anyhow::Error> {
        self.call("close chats", "")
    }
}

#[async_trait::async_trait]
impl BotRoutineBlocks for Domains {
    async fn set_bot_paused(
        &self,
        _: &RoxUserIdStr<'static>,
        _: BotId,
    ) -> Result<(), anyhow::Error> {
        self.call("block routines", "")
    }

    async fn clear_bot_paused(
        &self,
        _: &RoxUserIdStr<'static>,
        _: BotId,
    ) -> Result<(), anyhow::Error> {
        self.call("unblock routines", "")
    }
}

struct Step(&'static str, Domains);

#[async_trait::async_trait]
impl BotCleanupStep for Step {
    fn name(&self) -> &'static str {
        self.0
    }

    async fn run(&self, _: &RoxUserIdStr<'static>, _: BotId) -> Result<(), anyhow::Error> {
        self.1.call(self.0, "")
    }
}

fn lifecycle(pool: &PgPool, domains: &Domains) -> BotLifecycleService<Bots, PgBotsRepo> {
    BotLifecycleService::new(
        service(pool),
        PgBotsRepo::new(pool.clone()),
        Arc::new(domains.clone()),
        Arc::new(domains.clone()),
        vec![
            Arc::new(Step("memory", domains.clone())),
            Arc::new(Step("skills", domains.clone())),
        ],
    )
}

async fn deletion_finished(pool: &PgPool, bot_id: BotId) -> anyhow::Result<Option<bool>> {
    Ok(sqlx::query_scalar!(
        r#"SELECT finished_at IS NOT NULL AS "finished!" FROM bot_deletions WHERE bot_id = $1"#,
        bot_id.as_uuid(),
    )
    .fetch_optional(pool)
    .await?)
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_program_may_pause_a_bot_and_only_its_owner_resumes_it(
    pool: PgPool,
) -> anyhow::Result<()> {
    insert_user(&pool, USER_OWNER).await?;
    let bots = service(&pool);
    let domains = Domains::default();
    let lifecycle = lifecycle(&pool, &domains);
    let repo = PgBotsRepo::new(pool.clone());
    let owner = user_id(USER_OWNER);
    let bot_id = bots
        .create_agent(owner.clone(), personal_req("mail"))
        .await?
        .bot
        .id;
    let itself = BotCaller::Program {
        bot_id: Some(bot_id),
    };
    assert!(!repo.is_paused(bot_id).await?);

    let paused = lifecycle.pause(owner.clone(), itself, bot_id).await?;
    assert_eq!(
        paused.by,
        BotPausedBy::Program {
            bot_id: Some(bot_id)
        }
    );
    assert!(repo.is_paused(bot_id).await?);
    // It still answers the chat it paused itself from.
    assert_eq!(domains.take(), ["block routines", "stop Unattended"]);

    let refused = lifecycle.resume(owner.clone(), itself, bot_id).await;
    assert!(matches!(refused, Err(BotError::OwnerOnly(_))));
    assert!(repo.is_paused(bot_id).await?);
    assert!(domains.take().is_empty());

    // The owner pausing it too stops everything and keeps the first pause.
    let again = lifecycle
        .pause(owner.clone(), BotCaller::Owner, bot_id)
        .await?;
    assert_eq!(again, paused);
    assert_eq!(domains.take(), ["block routines", "stop All"]);
    let listed = bots.list_agents(owner.clone()).await?;
    assert_eq!(listed[0].paused, Some(paused.clone()));
    let edited = bots
        .patch_agent(
            owner.clone(),
            bot_id,
            PatchAgentRequest {
                instructions: Some("Mine.".to_owned()),
                ..PatchAgentRequest::default()
            },
        )
        .await?;
    assert_eq!(edited.paused, Some(paused));

    lifecycle
        .resume(owner.clone(), BotCaller::Owner, bot_id)
        .await?;
    assert!(!repo.is_paused(bot_id).await?);
    assert_eq!(domains.take(), ["unblock routines"]);
    assert_eq!(bots.manageable_agent(owner, bot_id).await?.paused, None);
    Ok(())
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_pause_holds_even_when_its_runs_could_not_be_stopped(pool: PgPool) -> anyhow::Result<()> {
    insert_user(&pool, USER_OWNER).await?;
    let domains = Domains::default();
    let lifecycle = lifecycle(&pool, &domains);
    let owner = user_id(USER_OWNER);
    let bot_id = service(&pool)
        .create_agent(owner.clone(), personal_req("mail"))
        .await?
        .bot
        .id;

    domains.fail(&["stop"]);
    let unfinished = lifecycle
        .pause(owner.clone(), BotCaller::Owner, bot_id)
        .await;
    assert!(matches!(unfinished, Err(BotError::Unavailable(_))));
    assert!(PgBotsRepo::new(pool.clone()).is_paused(bot_id).await?);

    domains.fail(&[]);
    domains.take();
    lifecycle.pause(owner, BotCaller::Owner, bot_id).await?;
    assert_eq!(domains.take(), ["block routines", "stop All"]);
    Ok(())
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn deleting_again_finishes_a_deletion_that_failed_part_way(
    pool: PgPool,
) -> anyhow::Result<()> {
    insert_user(&pool, USER_OWNER).await?;
    insert_user(&pool, USER_OTHER).await?;
    let bots = service(&pool);
    let domains = Domains::default();
    let lifecycle = lifecycle(&pool, &domains);
    let owner = user_id(USER_OWNER);
    let bot_id = bots
        .create_agent(owner.clone(), personal_req("mail"))
        .await?
        .bot
        .id;
    let rename = PatchBotRequest {
        name: Some("Post".to_owned()),
        handle: None,
        description: None,
        avatar_url: None,
        has_agent: None,
    };
    bots.hold_for_owner(
        owner.clone(),
        PROGRAM,
        RequestedChange::Profile(bot_id, &rename),
    )
    .await?
    .expect("a proposal waits");

    let program = lifecycle.delete(owner.clone(), PROGRAM, bot_id).await;
    assert!(matches!(program, Err(BotError::OwnerOnly(_))));
    assert_eq!(deletion_finished(&pool, bot_id).await?, None);

    // Nothing the bot kept is removed under a run that still goes on.
    domains.fail(&["stop"]);
    let failed = lifecycle
        .delete(owner.clone(), BotCaller::Owner, bot_id)
        .await;
    assert!(matches!(failed, Err(BotError::Unavailable(_))));
    assert!(domains.take().is_empty());

    // The bot is out of use at once, and its handle is free.
    assert!(PgBotsRepo::new(pool.clone()).is_paused(bot_id).await?);
    assert_eq!(deletion_finished(&pool, bot_id).await?, Some(false));
    let waiting = sqlx::query_scalar!(r#"SELECT count(*) AS "count!" FROM bot_change_proposals"#)
        .fetch_one(&pool)
        .await?;
    assert_eq!(waiting, 0);
    bots.create_agent(owner.clone(), personal_req("mail"))
        .await?;

    domains.fail(&["memory"]);
    let failed = lifecycle
        .delete(owner.clone(), BotCaller::Owner, bot_id)
        .await;
    assert!(matches!(failed, Err(BotError::Unavailable(_))));
    assert_eq!(domains.take(), ["stop All", "close chats", "skills"]);
    assert_eq!(deletion_finished(&pool, bot_id).await?, Some(false));

    let stranger = lifecycle
        .delete(user_id(USER_OTHER), BotCaller::Owner, bot_id)
        .await;
    assert!(matches!(stranger, Err(BotError::NotFound(_))));

    domains.fail(&[]);
    lifecycle
        .delete(owner.clone(), BotCaller::Owner, bot_id)
        .await?;
    assert_eq!(
        domains.take(),
        ["stop All", "close chats", "memory", "skills"]
    );
    assert_eq!(deletion_finished(&pool, bot_id).await?, Some(true));

    // Once done, asking again is fine and does nothing.
    lifecycle.delete(owner, BotCaller::Owner, bot_id).await?;
    assert!(domains.take().is_empty());
    Ok(())
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn the_sweep_finishes_deletions_begun_elsewhere(pool: PgPool) -> anyhow::Result<()> {
    let team_id = Uuid::new_v4();
    insert_team_user(&pool, team_id, USER_OWNER, "owner").await?;
    let bots = service(&pool);
    let domains = Domains::default();
    let lifecycle = lifecycle(&pool, &domains);
    let owner = user_id(USER_OWNER);
    let mut team = personal_req("ours");
    team.team_id = Some(team_id);
    let team = bots.create_agent(owner.clone(), team).await?.bot.id;
    let mine = bots
        .create_agent(owner.clone(), personal_req("mail"))
        .await?
        .bot
        .id;

    // Hosts without the other domains only take the bot out of use.
    for bot_id in [team, mine] {
        bots.delete_bot(owner.clone(), bot_id).await?;
    }
    assert_eq!(deletion_finished(&pool, team).await?, None);
    assert_eq!(lifecycle.finish_deletions().await?, 0);

    sqlx::query!("UPDATE bot_deletions SET started_at = now() - interval '2 minutes'")
        .execute(&pool)
        .await?;
    assert_eq!(lifecycle.finish_deletions().await?, 1);
    assert_eq!(deletion_finished(&pool, mine).await?, Some(true));
    assert_eq!(lifecycle.finish_deletions().await?, 0);
    Ok(())
}
