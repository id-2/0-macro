use std::collections::{BTreeMap, HashSet};

use bot_id::BotId;
use futures::future::BoxFuture;
use uuid::Uuid;

use crate::model::{BotSkill, SkillSetCaller, SkillSetError};
use crate::ports::BotSkillSetService;

use super::*;

/// Skill sets in memory. [`user`] owns every bot in `owned`.
pub struct FakeSkillSets {
    owned: Vec<BotId>,
    entries: Mutex<BTreeMap<(Uuid, Uuid), bool>>,
    unavailable: bool,
}

impl FakeSkillSets {
    /// No bots and no entries.
    pub fn empty() -> Arc<Self> {
        Self::owning(&[])
    }

    /// [`user`]'s bots, with every skill as it is by default.
    pub fn owning(owned: &[BotId]) -> Arc<Self> {
        Arc::new(Self {
            owned: owned.to_vec(),
            entries: Mutex::default(),
            unavailable: false,
        })
    }

    /// Sets that cannot be read.
    pub fn unavailable() -> Arc<Self> {
        Arc::new(Self {
            owned: Vec::new(),
            entries: Mutex::default(),
            unavailable: true,
        })
    }

    /// Turn one skill on or off, as already stored.
    pub fn store(&self, bot: BotId, skill_id: Uuid, enabled: bool) {
        self.entries
            .lock()
            .unwrap()
            .insert((bot.as_uuid(), skill_id), enabled);
    }

    fn of(&self, bot: BotId) -> Result<Vec<BotSkill>, SkillSetError> {
        if self.unavailable {
            return Err(SkillSetError::Storage(anyhow::anyhow!("database down")));
        }
        Ok(self
            .entries
            .lock()
            .unwrap()
            .iter()
            .filter(|((of, _), _)| *of == bot.as_uuid())
            .map(|((_, skill_id), enabled)| entry(*skill_id, *enabled))
            .collect())
    }
}

fn entry(skill_id: Uuid, enabled: bool) -> BotSkill {
    BotSkill {
        skill_id,
        enabled,
        updated_at: Utc.timestamp_opt(1_000, 0).unwrap(),
    }
}

impl BotSkillSetRepo for FakeSkillSets {
    fn turned_off(&self, bot: BotId) -> BoxFuture<'_, Result<HashSet<Uuid>, SkillSetError>> {
        Box::pin(async move {
            Ok(self
                .of(bot)?
                .into_iter()
                .filter(|skill| !skill.enabled)
                .map(|skill| skill.skill_id)
                .collect())
        })
    }

    fn any_skill<'a>(&'a self, _: &'a [Uuid]) -> BoxFuture<'a, Result<bool, SkillSetError>> {
        unreachable!("the skill service knows its skills")
    }

    fn owns_bot<'a>(
        &'a self,
        owner: &'a RoxUserIdStr<'a>,
        bot: BotId,
    ) -> BoxFuture<'a, Result<bool, SkillSetError>> {
        Box::pin(async move { Ok(*owner == user() && self.owned.contains(&bot)) })
    }

    fn entries(&self, bot: BotId) -> BoxFuture<'_, Result<Vec<BotSkill>, SkillSetError>> {
        Box::pin(async move { self.of(bot) })
    }

    fn set(
        &self,
        bot: BotId,
        skill_id: Uuid,
        enabled: bool,
    ) -> BoxFuture<'_, Result<BotSkill, SkillSetError>> {
        self.store(bot, skill_id, enabled);
        Box::pin(async move { Ok(entry(skill_id, enabled)) })
    }

    fn delete_all_for_bot(&self, _: BotId) -> BoxFuture<'_, Result<u64, SkillSetError>> {
        unreachable!("the skill service never forgets a bot's skills")
    }
}

const SKILL: Uuid = Uuid::from_u128(1);

/// A service over registry skills 1 and 2.
fn service(sets: &Arc<FakeSkillSets>) -> SkillServiceImpl<FakeCatalog, FakeReader> {
    SkillServiceImpl::new(
        FakeCatalog::returning(vec![
            skill(1, "Review code", Some(100)),
            skill(2, "Review notes", Some(50)),
        ]),
        FakeReader::unused(),
        sets.clone(),
    )
}

fn ids(skills: &[SkillSummary]) -> Vec<u128> {
    skills
        .iter()
        .map(|skill| skill.document_id.as_u128())
        .filter(|id| [1, 2].contains(id))
        .collect()
}

#[tokio::test]
async fn a_bot_neither_finds_nor_reads_a_skill_turned_off_for_it() {
    let sets = FakeSkillSets::owning(&[BotId::TEST_A]);
    sets.store(BotId::TEST_A, SKILL, false);
    let for_bot = || service(&sets).for_bot(BotId::TEST_A);

    assert_eq!(ids(&for_bot().list_skills(&user()).await.unwrap()), [2]);
    assert_eq!(
        ids(&for_bot().list_routable_skills(&user()).await.unwrap()),
        [2]
    );
    let found = for_bot()
        .search_skills(&user(), "review", SkillMatchType::Partial)
        .await
        .unwrap();
    assert_eq!(ids(&found), [2]);

    let refused = for_bot();
    assert!(matches!(
        refused.read_skill(&user(), SKILL).await,
        Err(SkillError::TurnedOff)
    ));
}

#[tokio::test]
async fn an_extension_skill_can_be_turned_off_too() {
    let package = Uuid::from_u128(900);
    let sets = FakeSkillSets::owning(&[BotId::TEST_A]);
    sets.store(BotId::TEST_A, package, false);
    let service = service(&sets)
        .with_extension_skills(Arc::new(FakeExtensions(Some(vec![package_skill(
            900,
            "Work cost",
        )]))))
        .for_bot(BotId::TEST_A);

    let listed = service.list_skills(&user()).await.unwrap();

    assert_eq!(ids(&listed), [1, 2]);
    assert!(listed.iter().all(|skill| skill.document_id != package));
    assert!(matches!(
        service.read_skill(&user(), package).await,
        Err(SkillError::TurnedOff)
    ));
}

#[tokio::test]
async fn a_drive_skill_stays_off_once_it_is_imported() {
    let drive = Uuid::from_u128(5);
    let sets = FakeSkillSets::owning(&[BotId::TEST_A]);
    let service = SkillServiceImpl::new(
        FakeCatalog::default().with_legacy(legacy(5, "Review code")),
        FakeReader::skill(),
        sets,
    );
    service
        .set_skill(&user(), SkillSetCaller::Owner, BotId::TEST_A, drive, false)
        .await
        .unwrap();

    let bot = service.for_bot(BotId::TEST_A);

    assert!(bot.list_skills(&user()).await.unwrap().is_empty());
    assert!(matches!(
        bot.read_skill(&user(), drive).await,
        Err(SkillError::TurnedOff)
    ));
    assert_eq!(service.list_skills(&user()).await.unwrap().len(), 1);
}

#[tokio::test]
async fn the_owner_and_their_other_bots_keep_a_skill_one_bot_has_off() {
    let sets = FakeSkillSets::owning(&[BotId::TEST_A, BotId::TEST_B]);
    sets.store(BotId::TEST_A, SKILL, false);
    sets.store(BotId::TEST_B, SKILL, true);

    for other in [service(&sets), service(&sets).for_bot(BotId::TEST_B)] {
        assert_eq!(ids(&other.list_skills(&user()).await.unwrap()), [1, 2]);
        assert_eq!(
            other.read_skill(&user(), SKILL).await.unwrap().name,
            "Review code"
        );
    }
}

#[tokio::test]
async fn a_bot_without_entries_uses_skills_as_before() {
    let service = service(&FakeSkillSets::owning(&[BotId::TEST_A])).for_bot(BotId::TEST_A);

    assert_eq!(ids(&service.list_skills(&user()).await.unwrap()), [1, 2]);
    assert!(service.read_skill(&user(), SKILL).await.is_ok());
}

#[tokio::test]
async fn an_unreadable_skill_set_offers_a_bot_nothing() {
    let sets = FakeSkillSets::unavailable();
    let bot = service(&sets).for_bot(BotId::TEST_A);

    assert!(matches!(
        bot.list_routable_skills(&user()).await,
        Err(SkillError::SkillSetUnavailable(_))
    ));
    assert!(matches!(
        bot.read_skill(&user(), SKILL).await,
        Err(SkillError::SkillSetUnavailable(_))
    ));

    // First-party bots have no set to read.
    let rox = service(&sets).for_bot(bot_id::ROX_NEW_BOT_ID);
    assert!(rox.read_skill(&user(), SKILL).await.is_ok());
}

#[tokio::test]
async fn the_owner_turns_a_skill_off_and_on_again() {
    let sets = FakeSkillSets::owning(&[BotId::TEST_A]);
    let service = service(&sets);

    for enabled in [false, true] {
        service
            .set_skill(
                &user(),
                SkillSetCaller::Owner,
                BotId::TEST_A,
                SKILL,
                enabled,
            )
            .await
            .unwrap();
        let set = service.skill_set(&user(), BotId::TEST_A).await.unwrap();
        assert_eq!(set, [entry(SKILL, enabled)]);
    }
}

#[tokio::test]
async fn a_program_may_turn_a_skill_off_but_not_on() {
    let sets = FakeSkillSets::owning(&[BotId::TEST_A]);
    let service = service(&sets);
    let owner = user();
    let program = |enabled| {
        service.set_skill(
            &owner,
            SkillSetCaller::Program,
            BotId::TEST_A,
            SKILL,
            enabled,
        )
    };

    program(false).await.unwrap();
    let refused = program(true).await;

    assert!(matches!(
        refused,
        Err(SkillSetError::EnableNeedsOwner { bot_id, skill_id })
            if bot_id == BotId::TEST_A && skill_id == SKILL
    ));
    assert_eq!(
        service.skill_set(&user(), BotId::TEST_A).await.unwrap(),
        [entry(SKILL, false)]
    );
}

#[tokio::test]
async fn nobody_sees_or_changes_the_skills_of_a_bot_they_do_not_own() {
    let sets = FakeSkillSets::owning(&[BotId::TEST_A]);
    let service = service(&sets);

    assert!(matches!(
        service.skill_set(&user(), BotId::TEST_B).await,
        Err(SkillSetError::BotNotFound)
    ));
    assert!(matches!(
        service
            .set_skill(&user(), SkillSetCaller::Owner, BotId::TEST_B, SKILL, false)
            .await,
        Err(SkillSetError::BotNotFound)
    ));
    assert!(sets.entries.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_skill_the_owner_cannot_read_is_not_recorded() {
    let sets = FakeSkillSets::owning(&[BotId::TEST_A]);
    let service = SkillServiceImpl::new(FakeCatalog::default(), FakeReader::unused(), sets.clone());

    let refused = service
        .set_skill(&user(), SkillSetCaller::Owner, BotId::TEST_A, SKILL, false)
        .await;

    assert!(matches!(
        refused,
        Err(SkillSetError::Skill(SkillError::NotASkill))
    ));
    assert!(sets.entries.lock().unwrap().is_empty());
}
