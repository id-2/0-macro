use std::sync::Mutex;

use scheduled_action_core::ports::{RunTarget, RunTrigger};

use super::super::readers::test::Reading;
use super::*;

struct Says(Option<&'static str>);

#[async_trait::async_trait]
impl RunAnswers for Says {
    async fn of_run(&self, run: Uuid) -> Result<Option<String>> {
        assert_eq!(run, Uuid::from_u128(7));
        Ok(self.0.map(str::to_owned))
    }
}

#[derive(Default)]
struct Posted(Mutex<Vec<(BotId, Uuid, String)>>);

#[async_trait::async_trait]
impl ResultChats for Posted {
    async fn post_quietly(
        &self,
        _: &RoxUserIdStr<'static>,
        bot: BotId,
        id: Uuid,
        text: String,
    ) -> Result<()> {
        self.0.lock().unwrap().push((bot, id, text));
        Ok(())
    }
}

fn run(end: RunEnd) -> FinishedRoutineRun {
    FinishedRoutineRun {
        owner: RoxUserIdStr::parse_from_str("macro|owner@example.com").unwrap(),
        routine_id: Uuid::from_u128(1),
        run_id: Uuid::from_u128(7),
        bot: Some(bot_id::ROX_NEW_BOT_ID),
        routine_name: "Morning brief".to_owned(),
        parent_name: None,
        trigger: RunTrigger::Scheduled,
        target: RunTarget::Agent,
        end,
        error: (end != RunEnd::Succeeded).then(|| "the mailbox is away".to_owned()),
        duration: chrono::Duration::seconds(3),
        apps_to_connect: Vec::new(),
        dry_run: false,
    }
}

/// What `tell` leads the bot to post when its agent `says` something last.
async fn posted(says: Option<&'static str>, tell: impl FnOnce(&RunResults)) -> Vec<String> {
    let chats = Arc::new(Posted::default());
    let results = RunResults {
        answers: Arc::new(Says(says)),
        readers: Arc::new(Reading(Wording::Russian)),
        chats: Arc::new(OnceLock::from(Arc::clone(&chats) as Arc<dyn ResultChats>)),
        tracker: TaskTracker::new(),
    };
    tell(&results);
    results.tracker.close();
    results.tracker.wait().await;
    let posted = chats.0.lock().unwrap();
    posted
        .iter()
        .map(|(bot, id, text)| {
            // Under the run's id, so telling it again posts nothing new.
            assert_eq!((*bot, *id), (bot_id::ROX_NEW_BOT_ID, Uuid::from_u128(7)));
            text.clone()
        })
        .collect()
}

#[tokio::test]
async fn a_bots_automation_reports_in_its_chat_and_a_quiet_one_only_failures() {
    let says = Some("Two letters need you.");
    let done = posted(says, |told| told.run_finished(run(RunEnd::Succeeded))).await;
    assert_eq!(done, ["**Morning brief**\n\nTwo letters need you."]);
    let failed = "**Morning brief**: запуск не удался. the mailbox is away";
    let told = posted(says, |told| told.run_finished(run(RunEnd::Failed))).await;
    assert_eq!(told, [failed]);

    let quietly = |end| posted(says, move |told| told.quiet_run_finished(run(end)));
    assert!(quietly(RunEnd::Succeeded).await.is_empty());
    assert_eq!(quietly(RunEnd::Failed).await, [failed]);
}

#[tokio::test]
async fn nothing_is_posted_without_a_result_a_bot_or_a_real_run() {
    let says = Some("Done.");
    let succeeded = || run(RunEnd::Succeeded);
    let unbound = FinishedRoutineRun {
        bot: None,
        ..succeeded()
    };
    let trial = FinishedRoutineRun {
        dry_run: true,
        ..succeeded()
    };
    for untold in [
        unbound,
        trial,
        run(RunEnd::Stopped),
        run(RunEnd::AiLimitReached),
    ] {
        let posts = posted(says, |told| told.run_finished(untold)).await;
        assert!(posts.is_empty(), "{posts:?}");
    }
    let silent = posted(None, |told| told.run_finished(succeeded())).await;
    assert!(silent.is_empty());
}

#[test]
fn a_long_answer_is_cut_between_characters() {
    assert_eq!(shortened("приветы", 6), "привет…");
    assert_eq!(shortened("привет", 6), "привет");
}
