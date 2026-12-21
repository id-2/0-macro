use std::sync::Mutex;

use bot_id::BotId;
use serde_json::json;

use super::*;
use crate::block_reasons::RoutinePreferences;

const ANN: &str = "macro|ann@example.com";
const BOB: &str = "macro|bob@example.com";

fn waiting(id: u128, owner: &'static str, apps: &[&str]) -> WaitingForApps {
    let apps: Vec<Value> = apps
        .iter()
        .map(|app| json!({ "app_slug": app, "server_name": app }))
        .collect();
    WaitingForApps {
        id: Uuid::from_u128(id),
        owner: RoxUserIdStr::parse_from_str(owner).unwrap(),
        task: json!({
            "steps": [{
                "type": "agent",
                "agent": { "bot_id": Uuid::from_u128(8) },
                "instructions": "Summarize",
            }],
            "mcp_servers": apps,
        }),
    }
}

/// The routines that wait, and the ones a reason was lifted from.
struct Routines {
    waiting: Vec<WaitingForApps>,
    lifted: Mutex<Vec<(BlockScope, BlockReason)>>,
}

#[async_trait::async_trait]
impl RoutinesWaitingForApps for Routines {
    async fn waiting_for_apps(&self) -> Result<Vec<WaitingForApps>> {
        Ok(self.waiting.clone())
    }
}

#[async_trait::async_trait]
impl BotRoutineRepo for Routines {
    async fn add_reason(&self, _: &BlockScope, _: BlockReason) -> Result<Vec<Uuid>> {
        unimplemented!()
    }

    async fn clear_reason(&self, scope: &BlockScope, reason: BlockReason) -> Result<Vec<Uuid>> {
        self.lifted.lock().unwrap().push((scope.clone(), reason));
        Ok(Vec::new())
    }

    async fn set_preferences(&self, _: Uuid, _: RoutinePreferences) -> Result<bool> {
        unimplemented!()
    }

    async fn routines_of_bot(&self, _: &RoxUserIdStr<'static>, _: BotId) -> Result<Vec<Uuid>> {
        unimplemented!()
    }
}

/// Ann connected Linear. Bob's connections can't be read.
struct Connections;

impl ConnectedApps for Connections {
    async fn all_connected(
        &self,
        user: &RoxUserIdStr<'static>,
        apps: &[&str],
    ) -> anyhow::Result<bool> {
        anyhow::ensure!(user.as_ref() == ANN, "connections are down");
        Ok(apps.iter().all(|app| *app == "linear"))
    }
}

#[tokio::test]
async fn only_a_routine_whose_owner_connected_all_its_apps_goes_on() {
    let routines = Routines {
        waiting: vec![
            waiting(1, BOB, &["linear"]),
            waiting(2, ANN, &["linear", "notion"]),
            waiting(3, ANN, &[]),
            waiting(4, ANN, &["linear"]),
        ],
        lifted: Mutex::default(),
    };

    resume_connected(&routines, &routines, &Connections)
        .await
        .unwrap();

    assert_eq!(
        *routines.lifted.lock().unwrap(),
        [(
            BlockScope::Routine(Uuid::from_u128(4)),
            BlockReason::MissingConnection
        )]
    );
}
