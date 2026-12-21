use std::{collections::HashSet, future::Future, pin::Pin};

use ai_toolset::action_policy::{ActionMode, ActionType};
use bots_core::{
    action_modes::{
        ActionModes,
        models::{ActionModeSetting, Caller},
        ports::{AutomationRuns, BotRun},
    },
    proposals::{NewProposal, PROPOSAL_LIFETIME, ProposedChange},
};
use chrono::Utc;
use rootcause::Report;
use rox_db_migrator::ROX_DB_MIGRATIONS;
use skills_core::model::{BotSkill, SkillSetError};
use uuid::Uuid;

use super::*;

const SKILL: Uuid = Uuid::from_u128(0x5e);

type Answer<'a, T> = Pin<Box<dyn Future<Output = Result<T, SkillSetError>> + Send + 'a>>;

/// Skill sets in which every bot has one skill turned off.
struct OneSkillOff;

impl BotSkillSetRepo for OneSkillOff {
    fn turned_off(&self, _: BotId) -> Answer<'_, HashSet<Uuid>> {
        unreachable!("the profile shows every entry")
    }

    fn any_skill<'a>(&'a self, _: &'a [Uuid]) -> Answer<'a, bool> {
        unreachable!("no action is taken")
    }

    fn owns_bot<'a>(&'a self, _: &'a RoxUserIdStr<'a>, _: BotId) -> Answer<'a, bool> {
        unreachable!("the caller has checked the owner")
    }

    fn entries(&self, _: BotId) -> Answer<'_, Vec<BotSkill>> {
        Box::pin(async {
            Ok(vec![BotSkill {
                skill_id: SKILL,
                enabled: false,
                updated_at: Utc::now(),
            }])
        })
    }

    fn set(&self, _: BotId, _: Uuid, _: bool) -> Answer<'_, BotSkill> {
        unreachable!("reading changes nothing")
    }

    fn delete_all_for_bot(&self, _: BotId) -> Answer<'_, u64> {
        unreachable!("reading changes nothing")
    }
}

struct NoRuns;

#[async_trait::async_trait]
impl AutomationRuns for NoRuns {
    async fn run_of(&self, _: Uuid) -> Result<BotRun, Report> {
        unreachable!("no action is taken")
    }

    async fn record_external_action(&self, _: Uuid, _: &str, _: &str) -> Result<(), Report> {
        unreachable!("no action is taken")
    }

    async fn set_waiting(&self, _: Uuid, _: bool) -> Result<(), Report> {
        unreachable!("no action is taken")
    }
}

/// Two bots of one owner: what one bot reads about itself is what the app's
/// profile reads, and nothing of the other bot.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_bot_reads_the_settings_its_profile_shows(pool: PgPool) {
    sqlx::raw_sql(
        r#"
        INSERT INTO rox_user (id, username, email, stripe_customer_id)
            VALUES ('00000000-0000-0000-0000-00000000a001', 'owner', 'owner@example.com', 'stripe');
        INSERT INTO "User" (id, email, rox_user_id)
            VALUES ('macro|owner@example.com', 'owner@example.com', '00000000-0000-0000-0000-00000000a001');
        INSERT INTO bots (id, kind, name, handle, has_agent, owner_user_id) VALUES
            ('00000000-0000-0000-0000-00000000b001', 'owned', 'Mail', 'mail', true, 'macro|owner@example.com'),
            ('00000000-0000-0000-0000-00000000b002', 'owned', 'Post', 'post', true, 'macro|owner@example.com');
        INSERT INTO agent_configs (bot_id, instructions, harness, default_model, channel_scope, is_coding) VALUES
            ('00000000-0000-0000-0000-00000000b001', '', 'in-memory', 'test', 'all', false),
            ('00000000-0000-0000-0000-00000000b002', '', 'in-memory', 'test', 'all', false);
        "#,
    )
    .execute(&pool)
    .await
    .unwrap();
    let owner = RoxUserIdStr::try_from("macro|owner@example.com".to_owned()).unwrap();
    let [bot, other] = [0xb001, 0xb002].map(|id| BotId::new_from_uuid(Uuid::from_u128(id)));

    let person = Caller {
        user: owner.clone(),
        is_program: false,
    };
    let tab = ActionModes::new(
        PgActionModes::new(pool.clone()),
        Arc::new(NoRuns),
        Arc::new(PgBotsRepo::new(pool.clone())),
    );
    let stricter = ActionModeSetting {
        action_type: ActionType::EditWorkspace,
        mode: ActionMode::HandOver,
    };
    tab.set_mode(&person, bot, stricter).await.unwrap();
    let proposal = PgBotsRepo::new(pool.clone())
        .save_proposal(NewProposal {
            user_id: owner.clone(),
            bot_id: Some(bot),
            proposed_by: Some(bot),
            change: ProposedChange::EnableSkill { skill_id: SKILL },
            previous: None,
            subject: Some("Weekly report".to_owned()),
            object_version: None,
            expires_at: Utc::now() + PROPOSAL_LIFETIME,
        })
        .await
        .unwrap();

    let reader = StoredBotSettings::new(pool, Arc::new(OneSkillOff));
    let own = reader.settings(&owner, bot).await.unwrap();
    assert_eq!(own.modes, tab.modes(&person, bot).await.unwrap());
    assert!(own.modes.contains(&stricter));
    assert_eq!(
        own.skills,
        [SkillSwitch {
            skill_id: SKILL,
            enabled: false
        }]
    );
    assert_eq!(own.proposals, [proposal]);

    let others = reader.settings(&owner, other).await.unwrap();
    assert_eq!(others.modes, tab.modes(&person, other).await.unwrap());
    assert!(!others.modes.contains(&stricter));
    assert!(others.proposals.is_empty());
}
