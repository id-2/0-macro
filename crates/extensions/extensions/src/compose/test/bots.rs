//! Installing and updating a bot template over the real stores, consent and agent tools.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use extension_manifest::BotTemplate;
use rox_db_migrator::ROX_DB_MIGRATIONS;
use sqlx::PgPool;
use uuid::Uuid;

use super::{
    TestCallerRights, authority_person, insert_user, person, pkg, tasks_release, uid, ver,
};
use crate::compose::{BuiltinCatalog, BundledRelease, PackageCatalogMeta, Platform};
use crate::domain::bot_template::fakes::{FakeBots, inbox_template};
use crate::domain::bot_template::{
    BotChanges, BotContents, BotPart, BotTemplateInstaller, CreateBotError, CreatedBot, NewBot,
};
use crate::domain::models::{
    Application, ApplyOutcome, Change, ChangeKind, ErrorCode, OperationId, PlanDigest, PortError,
    ProfileOwner, ReleaseFacts, UserId,
};
use crate::inbound::agent_tools::ports as agent_ports;

const PKG_INBOX_BOT: &str = "rox.bots.inbox";

/// The in-memory bot service, with a `bots` row per bot for the foreign key of its origin.
struct StoredBots {
    bots: FakeBots,
    pool: PgPool,
}

#[async_trait::async_trait]
impl BotTemplateInstaller for StoredBots {
    async fn has_room(&self, owner: &UserId) -> Result<bool, PortError> {
        self.bots.has_room(owner).await
    }

    async fn connected(
        &self,
        owner: &UserId,
        apps: &BTreeSet<String>,
    ) -> Result<BTreeSet<String>, PortError> {
        self.bots.connected(owner, apps).await
    }

    async fn create(&self, owner: &UserId, bot: &NewBot) -> Result<CreatedBot, CreateBotError> {
        let created = self.bots.create(owner, bot).await?;
        sqlx::query!(
            r#"INSERT INTO bots (id, kind, name, handle, has_agent, owner_user_id)
               VALUES ($1, 'owned', $2, $3, true, $4)"#,
            created.bot_id,
            bot.name,
            bot.handle,
            owner.as_str()
        )
        .execute(&self.pool)
        .await
        .map_err(PortError::new)?;
        Ok(created)
    }

    async fn discard(&self, owner: &UserId, bot_id: Uuid) -> Result<(), PortError> {
        self.bots.discard(owner, bot_id).await
    }

    async fn contents(
        &self,
        owner: &UserId,
        bot_id: Uuid,
    ) -> Result<Option<BotContents>, PortError> {
        self.bots.contents(owner, bot_id).await
    }

    async fn update(
        &self,
        owner: &UserId,
        bot_id: Uuid,
        changes: &BotChanges,
    ) -> Result<(), PortError> {
        self.bots.update(owner, bot_id, changes).await
    }
}

/// A platform whose catalog holds one release of the bot template.
fn bot_platform(
    pool: &PgPool,
    version_raw: &str,
    template: BotTemplate,
    bots: &FakeBots,
) -> Arc<Platform> {
    let release = ReleaseFacts {
        package_id: pkg(PKG_INBOX_BOT),
        ..tasks_release(version_raw, Vec::new())
    };
    let meta = PackageCatalogMeta {
        bot_templates: BTreeMap::from([(ver(version_raw), template)]),
        ..PackageCatalogMeta::default()
    };
    let catalog = BuiltinCatalog::with_metadata(
        1,
        vec![BundledRelease {
            facts: release,
            current: true,
        }],
        BTreeMap::from([(pkg(PKG_INBOX_BOT), meta)]),
    );
    Arc::new(
        Platform::postgres(pool.clone(), catalog, TestCallerRights::all()).with_bot_templates(
            Arc::new(StoredBots {
                bots: bots.clone(),
                pool: pool.clone(),
            }),
        ),
    )
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn an_agent_cannot_apply_a_bot_template_and_its_person_can(pool: PgPool) {
    const OWNER: &str = "macro|bot-owner@example.com";
    insert_user(&pool, OWNER, 71).await;
    let bots = FakeBots::default();
    let template = inbox_template();
    let platform = bot_platform(&pool, "1.0.0", template.clone(), &bots);
    let agent = agent_ports::Caller {
        user_id: uid(OWNER),
        kind: agent_ports::CallerKind::Program,
        session_id: None,
    };

    let plan = platform
        .management()
        .plan(
            &agent,
            agent_ports::PlanRequest {
                profile_id: None,
                changes: vec![agent_ports::Change {
                    kind: agent_ports::ChangeKind::Install,
                    package_id: PKG_INBOX_BOT.to_owned(),
                    version: None,
                    parts: None,
                    capabilities: None,
                    settings: None,
                    ttl: None,
                }],
            },
        )
        .await
        .unwrap();
    platform
        .consent()
        .consent(
            &authority_person(OWNER),
            OperationId(plan.plan_id),
            PlanDigest::from_hex(plan.digest.clone()),
        )
        .await
        .unwrap();

    let refusal = platform
        .management()
        .apply(
            &agent,
            agent_ports::ApplyRequest {
                plan_id: plan.plan_id,
                digest: plan.digest.clone(),
            },
        )
        .await
        .unwrap_err();
    assert_eq!(refusal.code, ErrorCode::ProgramCannotConsent);
    assert_eq!(bots.count(), 0);

    // The same plan, confirmed by the person.
    let outcome = platform
        .lifecycle()
        .apply(
            &person(OWNER),
            OperationId(plan.plan_id),
            &PlanDigest::from_hex(plan.digest),
        )
        .await
        .unwrap();
    assert_eq!(outcome.application, Application::Applied, "{outcome:?}");
    let bot_id = outcome.bot_id.expect("a bot");
    let installs = sqlx::query_scalar!(r#"SELECT count(*) AS "count!" FROM extension_installs"#)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(installs, 0);

    // A later build offers a newer template; what the owner decides survives in the row.
    let newer = BotTemplate {
        instructions: "Sort new mail by sender.".to_owned(),
        ..template
    };
    let platform = bot_platform(&pool, "1.1.0", newer, &bots);
    let listed = platform
        .lifecycle()
        .template_bots(&person(OWNER))
        .await
        .unwrap();
    assert_eq!(listed[0].version, "1.0.0");
    let offer = listed[0].update.as_ref().expect("an offer");
    assert_eq!(offer.parts.len(), 1);
    platform
        .lifecycle()
        .update_template_bot(
            &person(OWNER),
            bot_id,
            &ver("1.1.0"),
            &BTreeSet::from([BotPart::Instructions {}]),
        )
        .await
        .unwrap();
    let listed = platform
        .lifecycle()
        .template_bots(&person(OWNER))
        .await
        .unwrap();
    assert_eq!(listed[0].version, "1.1.0");
    assert_eq!(listed[0].update, None);
    assert_eq!(
        bots.get(bot_id).contents.instructions,
        "Sort new mail by sender."
    );
}

/// Two of a person's profiles have a lock each, so only the lock on the person keeps these installs apart.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn installs_confirmed_at_once_in_two_profiles_make_one_bot(pool: PgPool) {
    const OWNER: &str = "macro|bot-owner@example.com";
    insert_user(&pool, OWNER, 71).await;
    let bots = FakeBots::default();
    let platform = bot_platform(&pool, "1.0.0", inbox_template(), &bots);
    let owner = person(OWNER);
    let second = platform
        .lifecycle()
        .create_profile(
            &owner,
            ProfileOwner::Personal {
                user_id: UserId::new(OWNER),
            },
            "Second",
        )
        .await
        .unwrap();

    let install = async |profile_id| -> ApplyOutcome {
        let change = Change {
            kind: ChangeKind::Install,
            package_id: pkg(PKG_INBOX_BOT),
            version: None,
            parts: None,
            capabilities: None,
            settings: None,
            ttl: None,
            bot: None,
        };
        let plan = platform
            .lifecycle()
            .plan(&owner, profile_id, vec![change])
            .await
            .unwrap();
        platform
            .consent()
            .consent(&authority_person(OWNER), plan.plan_id, plan.digest.clone())
            .await
            .unwrap();
        platform
            .lifecycle()
            .apply(&owner, plan.plan_id, &plan.digest)
            .await
            .unwrap()
    };
    let (first, other) = tokio::join!(install(None), install(Some(second.id)));

    assert_eq!(first.application, Application::Applied, "{first:?}");
    assert_eq!(other.application, Application::Applied, "{other:?}");
    assert_eq!(first.bot_id, other.bot_id);
    assert_eq!(bots.count(), 1);
}
