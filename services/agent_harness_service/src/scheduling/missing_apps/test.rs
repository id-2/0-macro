use std::sync::Mutex;

use anyhow::Result;
use bot_id::BotId;
use rox_user_id::user_id::RoxUserIdStr;
use scheduled_action_core::block_reasons::RoutinePreferences;
use scheduled_action_core::ports::{RunEnd, RunTarget, RunTrigger};
use uuid::Uuid;

use super::*;

#[derive(Default)]
struct Held(Mutex<Vec<(BlockScope, BlockReason)>>);

#[async_trait::async_trait]
impl BotRoutineRepo for Held {
    async fn add_reason(&self, scope: &BlockScope, reason: BlockReason) -> Result<Vec<Uuid>> {
        self.0.lock().unwrap().push((scope.clone(), reason));
        Ok(Vec::new())
    }

    async fn clear_reason(&self, _: &BlockScope, _: BlockReason) -> Result<Vec<Uuid>> {
        unimplemented!()
    }

    async fn set_preferences(&self, _: Uuid, _: RoutinePreferences) -> Result<bool> {
        unimplemented!()
    }

    async fn routines_of_bot(&self, _: &RoxUserIdStr<'static>, _: BotId) -> Result<Vec<Uuid>> {
        unimplemented!()
    }
}

#[tokio::test]
async fn only_a_bots_routine_that_lacks_an_app_is_held() {
    let bots = Some(bot_id::ROX_NEW_BOT_ID);
    let lacks_an_app = Uuid::from_u128(1);
    let held = Arc::new(Held::default());
    let observer = HoldUntilConnected {
        routines: held.clone(),
        tracker: TaskTracker::new(),
    };

    for (routine_id, bot, apps_to_connect) in [
        (lacks_an_app, bots, vec!["Notion".to_owned()]),
        (Uuid::from_u128(2), bots, Vec::new()),
        (Uuid::from_u128(3), None, vec!["Notion".to_owned()]),
    ] {
        // A quiet routine is held as any other.
        observer.quiet_run_finished(FinishedRoutineRun {
            owner: RoxUserIdStr::parse_from_str("macro|owner@example.com").unwrap(),
            routine_id,
            run_id: Uuid::from_u128(7),
            bot,
            routine_name: "Morning brief".to_owned(),
            parent_name: None,
            trigger: RunTrigger::Scheduled,
            target: RunTarget::Agent,
            end: RunEnd::Failed,
            error: None,
            duration: chrono::Duration::seconds(3),
            apps_to_connect,
            dry_run: false,
        });
    }
    observer.tracker.close();
    observer.tracker.wait().await;

    assert_eq!(
        *held.0.lock().unwrap(),
        [(
            BlockScope::Routine(lacks_an_app),
            BlockReason::MissingConnection
        )]
    );
}
