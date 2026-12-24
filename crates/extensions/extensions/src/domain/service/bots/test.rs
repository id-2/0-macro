use std::collections::BTreeSet;

use chrono::Duration;
use extension_manifest::{BotTemplate, LocalId, LocalizedText};
use uuid::Uuid;

use crate::domain::bot_template::fakes::inbox_template;
use crate::domain::bot_template::{
    AutomationBlock, BotInstall, BotLocale, BotPart, BotUpdateOffer, InstalledTrigger, TemplateBot,
    handles,
};
use crate::domain::models::{
    Actor, Admission, Application, ApplyOutcome, AuditAction, Change, ChangeKind, ConsentNeed,
    ErrorCode, LifecycleError, OperationPhase, Plan, ProfileAccess, ProfileOwner, TeamId, UserId,
};
use crate::domain::service::fakes::{Harness, change, package, person, program, release, version};

const INBOX: &str = "rox.bots.inbox";
const ALICE: &str = "macro|alice@example.com";
const BOB: &str = "macro|bob@example.com";

fn russian_install() -> Change {
    Change {
        bot: Some(BotInstall {
            locale: BotLocale::Ru,
            timezone: chrono_tz::Europe::Moscow,
        }),
        ..change(ChangeKind::Install, INBOX)
    }
}

fn harness() -> Harness {
    let h = Harness::new();
    h.catalog
        .publish_template(release(INBOX, "1.0.0", 1), inbox_template());
    h
}

fn refused(result: Result<impl std::fmt::Debug, LifecycleError>) -> ErrorCode {
    match result {
        Err(LifecycleError::Refused(code)) => code,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

impl Harness {
    async fn plan_bot(&self, actor: &Actor) -> Plan {
        self.service
            .plan(actor, None, vec![russian_install()])
            .await
            .unwrap()
    }

    async fn confirm(&self, actor: &Actor, plan: &Plan) -> ApplyOutcome {
        self.consent(plan.plan_id, &plan.digest);
        self.service
            .apply(actor, plan.plan_id, &plan.digest)
            .await
            .unwrap()
    }

    async fn install_bot(&self, actor: &Actor) -> Uuid {
        let plan = self.plan_bot(actor).await;
        let outcome = self.confirm(actor, &plan).await;
        assert_eq!(outcome.application, Application::Applied, "{outcome:?}");
        outcome.bot_id.expect("a bot")
    }

    /// Publish a changed template as `raw_version`.
    fn publish_change(&self, raw_version: &str, edit: impl FnOnce(&mut BotTemplate)) {
        let mut template = inbox_template();
        edit(&mut template);
        self.catalog
            .publish_template(release(INBOX, raw_version, 1), template);
    }

    async fn only_bot(&self, actor: &Actor) -> TemplateBot {
        let bots = self.service.template_bots(actor).await.unwrap();
        let [bot] = <[TemplateBot; 1]>::try_from(bots).expect("one bot");
        bot
    }

    async fn offer(&self, actor: &Actor) -> BotUpdateOffer {
        self.only_bot(actor).await.update.expect("an offer")
    }

    async fn update(
        &self,
        actor: &Actor,
        bot_id: Uuid,
        raw_version: &str,
        parts: &[BotPart],
    ) -> Result<(), LifecycleError> {
        self.service
            .update_template_bot(
                actor,
                bot_id,
                &version(raw_version),
                &parts.iter().cloned().collect(),
            )
            .await
    }
}

fn automation(id: &str) -> BotPart {
    BotPart::Automation { id: id.to_owned() }
}

/// `(part, changed by the owner, preselected)` of every offered part.
fn summary(offer: &BotUpdateOffer) -> Vec<(BotPart, bool, bool)> {
    offer
        .parts
        .iter()
        .map(|offer| {
            (
                offer.part.clone(),
                offer.changed_by_owner,
                offer.preselected,
            )
        })
        .collect()
}

#[test]
fn a_taken_handle_gets_a_suffix_within_the_limit() {
    let short: Vec<String> = handles("inbox").take(3).collect();
    assert_eq!(short, ["inbox", "inbox-2", "inbox-3"]);

    let longest = "a".repeat(64);
    let long: Vec<String> = handles(&longest).take(10).collect();
    assert_eq!(long[0], longest);
    assert_eq!(long[1], format!("{}-2", "a".repeat(62)));
    assert_eq!(long[9], format!("{}-10", "a".repeat(61)));
}

#[tokio::test]
async fn a_bot_takes_the_name_of_the_interface_language_and_a_free_handle() {
    let h = harness();
    let alice = person(ALICE);
    h.bots.add(&alice.user_id, "inbox");
    h.bots.connect("gmail");

    let bot_id = h.install_bot(&alice).await;

    let bot = h.bots.get(bot_id);
    assert_eq!(bot.owner, alice.user_id);
    assert_eq!(bot.name, "Помощник по почте");
    assert_eq!(bot.handle, "inbox-2");
    let mut names: Vec<&str> = bot
        .contents
        .automations
        .values()
        .map(|automation| automation.name.as_str())
        .collect();
    names.sort_unstable();
    assert_eq!(names, ["План на неделю", "Утренняя сводка"]);
    assert!(bot.contents.automations.values().all(|automation| matches!(
        automation.trigger,
        InstalledTrigger::Schedule {
            timezone: chrono_tz::Europe::Moscow,
            ..
        }
    )));

    // The template is not a package of the profile.
    let state = h.store.snapshot();
    assert!(state.installs.is_empty());
    let installs = state
        .audit
        .iter()
        .filter(|entry| entry.action == AuditAction::Install)
        .count();
    assert_eq!(installs, 1);
}

#[tokio::test]
async fn a_plan_shows_connections_and_automations_and_needs_consent() {
    let h = harness();
    let alice = person(ALICE);

    let plan = h.plan_bot(&alice).await;

    assert_eq!(plan.consent, ConsentNeed::Required);
    let preview = plan.effect.bot.clone().expect("a bot preview");
    assert_eq!(preview.connections[0].app, "gmail");
    assert!(!preview.connections[0].connected);
    assert_eq!(preview.automations[0].name, "Утренняя сводка");
    assert_eq!(preview.automations[0].missing_connections, ["gmail"]);
    assert!(preview.automations[1].missing_connections.is_empty());

    let unconfirmed = h
        .service
        .apply(&alice, plan.plan_id, &plan.digest)
        .await
        .unwrap();
    assert_eq!(unconfirmed.code, Some(ErrorCode::ConsentMissing));
    assert_eq!(h.bots.count(), 0);
}

#[tokio::test]
async fn a_double_click_makes_one_bot() {
    let h = harness();
    let alice = person(ALICE);
    let plan = h.plan_bot(&alice).await;

    let first = h.confirm(&alice, &plan).await;
    let second = h
        .service
        .apply(&alice, plan.plan_id, &plan.digest)
        .await
        .unwrap();

    assert_eq!(first, second);
    assert_eq!(h.bots.count(), 1);
}

#[tokio::test]
async fn installing_again_returns_the_same_bot_as_its_owner_left_it() {
    let h = harness();
    let alice = person(ALICE);
    let bot_id = h.install_bot(&alice).await;
    h.bots
        .edit(bot_id, |bot| bot.instructions = "Mine.".to_owned());
    // The bot takes no other slot, so a full list doesn't stand in the way.
    for number in 0..5 {
        h.bots.add(&alice.user_id, &format!("bot-{number}"));
    }

    let plan = h.plan_bot(&alice).await;
    assert_eq!(plan.effect.blocked_by, []);
    let again = h.confirm(&alice, &plan).await;

    assert_eq!(again.application, Application::Applied);
    assert_eq!(again.bot_id, Some(bot_id));
    assert!(!again.changed);
    assert_eq!(h.bots.count(), 6);
    assert_eq!(h.bots.get(bot_id).contents.instructions, "Mine.");

    // Another person's bot is their own.
    let bobs = h.install_bot(&person(BOB)).await;
    assert_ne!(bobs, bot_id);
    assert_eq!(h.only_bot(&alice).await.bot_id, bot_id);
    assert_eq!(h.only_bot(&person(BOB)).await.bot_id, bobs);
}

#[tokio::test]
async fn a_repeat_that_did_not_commit_keeps_the_bot() {
    let h = harness();
    let alice = person(ALICE);
    let bot_id = h.install_bot(&alice).await;
    let plan = h.plan_bot(&alice).await;
    h.consent(plan.plan_id, &plan.digest);

    // The first commit claims the plan, the second one ends the run.
    h.store.fail_commit_in(2);
    let failed = h.service.apply(&alice, plan.plan_id, &plan.digest).await;
    assert!(matches!(failed, Err(LifecycleError::Port(_))));
    h.clock.advance(Duration::minutes(5));
    assert_eq!(h.service.recover(Duration::minutes(2)).await.unwrap(), 1);

    assert_eq!(h.only_bot(&alice).await.bot_id, bot_id);
}

#[tokio::test]
async fn a_deleted_bot_can_be_installed_again() {
    let h = harness();
    let alice = person(ALICE);
    let deleted = h.install_bot(&alice).await;
    h.bots.state.lock().unwrap().bots.remove(&deleted);

    let bot_id = h.install_bot(&alice).await;

    assert_ne!(bot_id, deleted);
    assert_eq!(h.only_bot(&alice).await.bot_id, bot_id);
}

#[tokio::test]
async fn a_person_without_room_is_refused_before_consent() {
    let h = harness();
    let alice = person(ALICE);
    for number in 0..6 {
        h.bots.add(&alice.user_id, &format!("bot-{number}"));
    }

    let plan = h.plan_bot(&alice).await;

    let codes: Vec<ErrorCode> = plan
        .effect
        .blocked_by
        .iter()
        .map(|blocked| blocked.code)
        .collect();
    assert_eq!(codes, [ErrorCode::BotLimitReached]);
    let outcome = h.confirm(&alice, &plan).await;
    assert_eq!(outcome.code, Some(ErrorCode::BotLimitReached));
    assert_eq!(h.bots.count(), 6);
}

#[tokio::test]
async fn the_limit_is_checked_again_when_the_bot_is_created() {
    let h = harness();
    let alice = person(ALICE);
    let plan = h.plan_bot(&alice).await;
    assert!(plan.effect.blocked_by.is_empty());
    for number in 0..6 {
        h.bots.add(&alice.user_id, &format!("bot-{number}"));
    }

    let outcome = h.confirm(&alice, &plan).await;

    assert_eq!(outcome.code, Some(ErrorCode::BotLimitReached));
    assert_eq!(h.bots.count(), 6);
    assert!(h.store.snapshot().bot_origins.is_empty());
}

#[tokio::test]
async fn automations_wait_for_a_dry_run_and_for_their_connections() {
    let h = harness();
    let alice = person(ALICE);
    let bot = h.bots.get(h.install_bot(&alice).await);

    let blocks_of = |name: &str| {
        let (id, _) = bot
            .contents
            .automations
            .iter()
            .find(|(_, automation)| automation.name == name)
            .expect("an automation");
        bot.blocks[id].iter().map(|block| block.as_str()).collect()
    };
    let digest: Vec<&str> = blocks_of("Утренняя сводка");
    assert_eq!(digest, ["awaiting_dry_run", "missing_connection"]);
    let plan: Vec<&str> = blocks_of("План на неделю");
    assert_eq!(plan, ["awaiting_dry_run"]);
}

#[tokio::test]
async fn a_program_cannot_install_a_template_even_after_a_person_consented() {
    let h = harness();
    let alice = person(ALICE);
    let agent = program(ALICE);
    let plan = h.plan_bot(&agent).await;
    h.consent(plan.plan_id, &plan.digest);

    let refusal = h.service.apply(&agent, plan.plan_id, &plan.digest).await;

    assert_eq!(refused(refusal), ErrorCode::ProgramCannotConsent);
    assert_eq!(h.bots.count(), 0);
    // The person can still confirm what the agent prepared.
    assert_eq!(
        h.confirm(&alice, &plan).await.application,
        Application::Applied
    );
}

#[tokio::test]
async fn a_template_is_installed_alone_into_a_personal_profile() {
    let h = harness();
    let alice = person(ALICE);
    h.catalog.publish(release("rox.team-tasks", "1.0.0", 1));
    let tasks = change(ChangeKind::Install, "rox.team-tasks");
    let batch = h
        .service
        .plan(&alice, None, vec![russian_install(), tasks.clone()])
        .await;
    assert_eq!(refused(batch), ErrorCode::InvalidInput);

    let not_a_template = Change {
        bot: Some(BotInstall::default()),
        ..tasks
    };
    let package_as_bot = h.service.plan(&alice, None, vec![not_a_template]).await;
    assert_eq!(refused(package_as_bot), ErrorCode::InvalidInput);

    let team_id = TeamId(Uuid::from_u128(7));
    h.broker
        .config
        .lock()
        .unwrap()
        .team_access
        .insert((team_id, UserId::new(ALICE)), ProfileAccess::Manage);
    let team = h
        .service
        .create_profile(&alice, ProfileOwner::Team { team_id }, "Team")
        .await
        .unwrap();
    let in_team = h
        .service
        .plan(&alice, Some(team.id), vec![russian_install()])
        .await;
    assert_eq!(refused(in_team), ErrorCode::InvalidInput);
}

#[tokio::test]
async fn a_bot_whose_install_did_not_commit_is_deleted() {
    let h = harness();
    let alice = person(ALICE);
    let plan = h.plan_bot(&alice).await;
    h.consent(plan.plan_id, &plan.digest);

    // The first commit claims the plan, the second one ends the run.
    h.store.fail_commit_in(2);
    let failed = h.service.apply(&alice, plan.plan_id, &plan.digest).await;

    assert!(matches!(failed, Err(LifecycleError::Port(_))));
    assert_eq!(h.bots.count(), 0);
    assert!(h.store.snapshot().bot_origins.is_empty());
}

#[tokio::test]
async fn recovery_deletes_the_bot_of_a_lost_run() {
    let h = harness();
    let alice = person(ALICE);
    let plan = h.plan_bot(&alice).await;
    h.confirm(&alice, &plan).await;
    // The state a crash leaves between creating the bot and committing the run.
    {
        let mut state = h.store.state.lock().unwrap();
        let operation = state.operations.get_mut(&plan.plan_id).unwrap();
        operation.phase = OperationPhase::Confirmed;
        operation.outcome = None;
        state.bot_origins.clear();
    }
    assert_eq!(h.bots.count(), 1);
    h.clock.advance(Duration::minutes(5));

    assert_eq!(h.service.recover(Duration::minutes(2)).await.unwrap(), 1);

    assert_eq!(h.bots.count(), 0);
    let operation = h.service.get_operation(&alice, plan.plan_id).await.unwrap();
    assert_eq!(operation.phase, OperationPhase::Restored);
}

#[tokio::test]
async fn an_update_does_not_preselect_what_the_owner_rewrote() {
    let h = harness();
    let alice = person(ALICE);
    let bot_id = h.install_bot(&alice).await;
    assert_eq!(h.only_bot(&alice).await.update, None);
    h.bots.edit(bot_id, |bot| {
        bot.instructions = "Answer in one sentence.".to_owned();
    });

    h.publish_change("1.1.0", |template| {
        template.instructions = "Sort new mail by sender.".to_owned();
        template.automations[1].prompt = "List threads without an answer.".to_owned();
    });
    let offer = h.offer(&alice).await;

    assert_eq!(offer.version, "1.1.0");
    assert_eq!(
        summary(&offer),
        [
            (BotPart::Instructions {}, true, false),
            (automation("weekly-plan"), false, true),
        ]
    );

    // The owner accepts what is preselected.
    h.update(&alice, bot_id, "1.1.0", &[automation("weekly-plan")])
        .await
        .unwrap();
    let bot = h.bots.get(bot_id);
    assert_eq!(bot.contents.instructions, "Answer in one sentence.");
    assert!(
        bot.contents
            .automations
            .values()
            .any(|automation| automation.prompt == "List threads without an answer.")
    );
    assert!(
        bot.blocks
            .values()
            .all(|blocks| blocks.contains(&AutomationBlock::AwaitingDryRun))
    );

    // The part they left out is not offered again for this release, and still counts as theirs in the next one.
    let settled = h.only_bot(&alice).await;
    assert_eq!((settled.version.as_str(), settled.update), ("1.1.0", None));
    h.publish_change("1.2.0", |template| {
        template.instructions = "Sort new mail by topic.".to_owned();
        template.automations[1].prompt = "List threads without an answer.".to_owned();
    });
    assert_eq!(
        summary(&h.offer(&alice).await),
        [(BotPart::Instructions {}, true, false)]
    );
}

#[tokio::test]
async fn an_owner_can_take_the_new_text_over_their_own() {
    let h = harness();
    let alice = person(ALICE);
    let bot_id = h.install_bot(&alice).await;
    h.bots
        .edit(bot_id, |bot| bot.instructions = "Mine.".to_owned());
    h.publish_change("1.1.0", |template| {
        template.instructions = "Sort new mail by sender.".to_owned();
    });

    h.update(&alice, bot_id, "1.1.0", &[BotPart::Instructions {}])
        .await
        .unwrap();

    assert_eq!(
        h.bots.get(bot_id).contents.instructions,
        "Sort new mail by sender."
    );
}

#[tokio::test]
async fn a_deleted_automation_does_not_come_back_and_a_new_one_is_offered() {
    let h = harness();
    let alice = person(ALICE);
    let bot_id = h.install_bot(&alice).await;
    h.bots.edit(bot_id, |bot| {
        bot.automations
            .retain(|_, automation| automation.name != "Утренняя сводка");
    });

    h.publish_change("2.0.0", |template| {
        template.automations[0].prompt = "Summarize today's mail.".to_owned();
        let mut added = template.automations[1].clone();
        added.id = LocalId::parse("evening-digest").unwrap();
        added.name = LocalizedText {
            en: "Evening digest".to_owned(),
            ru: "Вечерняя сводка".to_owned(),
        };
        template.automations.push(added);
    });
    let offer = h.offer(&alice).await;
    assert_eq!(
        summary(&offer),
        [(automation("evening-digest"), false, true)]
    );
    assert!(offer.parts[0].added);

    // Naming the deleted automation does not bring it back either.
    h.update(
        &alice,
        bot_id,
        "2.0.0",
        &[automation("evening-digest"), automation("morning-digest")],
    )
    .await
    .unwrap();
    let mut names: Vec<String> = h
        .bots
        .get(bot_id)
        .contents
        .automations
        .into_values()
        .map(|automation| automation.name)
        .collect();
    names.sort_unstable();
    assert_eq!(names, ["Вечерняя сводка", "План на неделю"]);
}

#[tokio::test]
async fn an_update_whose_answer_was_lost_can_be_repeated() {
    let h = harness();
    let alice = person(ALICE);
    let bot_id = h.install_bot(&alice).await;
    h.publish_change("1.1.0", |template| {
        let mut added = template.automations[1].clone();
        added.id = LocalId::parse("evening-digest").unwrap();
        template.automations.push(added);
    });
    let parts = [automation("evening-digest")];

    h.store.fail_commit_in(1);
    let failed = h.update(&alice, bot_id, "1.1.0", &parts).await;
    assert!(matches!(failed, Err(LifecycleError::Port(_))));
    for _ in 0..2 {
        h.update(&alice, bot_id, "1.1.0", &parts).await.unwrap();
    }

    assert_eq!(h.bots.get(bot_id).contents.automations.len(), 3);
    assert_eq!(h.only_bot(&alice).await.version, "1.1.0");
}

#[tokio::test]
async fn an_update_is_the_owners_and_names_the_offered_release() {
    let h = harness();
    let alice = person(ALICE);
    let bot_id = h.install_bot(&alice).await;
    h.publish_change("1.1.0", |template| {
        template.instructions = "Sort new mail by sender.".to_owned();
    });
    let parts = [BotPart::Instructions {}];

    let by_program = h.update(&program(ALICE), bot_id, "1.1.0", &parts).await;
    assert_eq!(refused(by_program), ErrorCode::ProgramCannotConsent);
    let by_stranger = h.update(&person(BOB), bot_id, "1.1.0", &parts).await;
    assert_eq!(refused(by_stranger), ErrorCode::NotFound);
    let another_release = h.update(&alice, bot_id, "1.2.0", &parts).await;
    assert_eq!(refused(another_release), ErrorCode::PlanStale);
    let unknown_part = h
        .update(&alice, bot_id, "1.1.0", &[automation("no-such-part")])
        .await;
    assert_eq!(refused(unknown_part), ErrorCode::PlanStale);

    assert_eq!(
        h.bots.get(bot_id).contents.instructions,
        inbox_template().instructions
    );
}

#[tokio::test]
async fn a_bot_outlives_its_template_and_a_deleted_bot_is_forgotten() {
    let h = harness();
    let alice = person(ALICE);
    let bot_id = h.install_bot(&alice).await;
    h.catalog
        .set_admission(&package(INBOX), &version("1.0.0"), Admission::Revoked);

    let withdrawn = h.only_bot(&alice).await;
    assert!(withdrawn.withdrawn);
    assert_eq!(withdrawn.update, None);
    assert_eq!(h.bots.count(), 1);

    h.bots.state.lock().unwrap().bots.remove(&bot_id);
    assert_eq!(h.service.template_bots(&alice).await.unwrap(), []);
    assert!(h.store.snapshot().bot_origins.is_empty());
}

#[tokio::test]
async fn skills_are_one_part() {
    let h = harness();
    let alice = person(ALICE);
    let bot_id = h.install_bot(&alice).await;
    h.bots.edit(bot_id, |bot| bot.skills = BTreeSet::new());
    h.publish_change("1.1.0", |template| template.skills.clear());

    // The owner already has what the release brings.
    assert_eq!(h.only_bot(&alice).await.update, None);
}
