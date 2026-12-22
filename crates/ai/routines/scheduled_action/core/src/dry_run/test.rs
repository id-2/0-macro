use std::sync::Mutex;

use super::*;
use crate::event_runs::EventAccessCapability;
use crate::program_runner::test::{OWNER, action, email_run};

fn digest(task: Value, trigger: Value) -> DefinitionDigest {
    DefinitionDigest::of(&task, &serde_json::from_value(trigger).unwrap()).unwrap()
}

#[test]
fn a_definition_is_the_task_and_the_trigger_and_nothing_else() {
    let task = json!({ "agent": { "bot_id": "b" }, "prompt": "", "user_prompt": "Report" });
    let daily = json!({ "type": "cron", "schedule": "0 0 9 * * *", "timezone": "UTC" });
    let tried = digest(task.clone(), daily.clone());

    // As it comes back from the store, and checked against another SDK.
    let mut stored = json!({ "user_prompt": "Report", "prompt": "", "agent": { "bot_id": "b" } });
    stored["sdk"] = json!("next");
    assert_eq!(digest(stored, daily.clone()), tried);

    let mut retasked = task.clone();
    retasked["user_prompt"] = json!("Report to everyone");
    assert_ne!(digest(retasked, daily), tried);
    let hourly = json!({ "type": "cron", "schedule": "0 0 * * * *", "timezone": "UTC" });
    assert_ne!(digest(task, hourly), tried);
}

struct Events {
    recent: Vec<EventReference>,
    /// The events the owner may no longer read.
    denied: Mutex<Vec<EventReference>>,
}

impl RecentEvents for Events {
    async fn recent_events(
        &self,
        _: &RoxUserIdStr<'static>,
    ) -> Result<Vec<EventReference>, rootcause::Report> {
        Ok(self.recent.clone())
    }
}

impl CurrentOwnerAccess for Events {
    async fn authorize(
        &self,
        owner: &RoxUserIdStr<'static>,
        event: &EventReference,
    ) -> Result<Option<EventAccessCapability>, rootcause::Report> {
        assert_eq!(owner.as_ref(), OWNER);
        if self.denied.lock().unwrap().contains(event) {
            return Ok(None);
        }
        Ok(Some(crate::event_runs::test_support::capability(
            owner.clone(),
            event,
        )))
    }
}

#[tokio::test]
async fn a_trial_runs_on_the_last_event_its_routine_would_and_its_owner_may_read() {
    let routine = action(json!({ "model": "m", "prompt": "", "user_prompt": "Summarize it" }));
    let mail = || email_run(&routine).pending.event;
    let other: EventReference = serde_json::from_value(json!({
        "event_id": rox_uuid::generate_uuid_v7(), "event_name": "document.updated",
        "entity_id": rox_uuid::generate_uuid_v7(), "message_id": null,
    }))
    .unwrap();
    let (unreadable, last, older) = (mail(), mail(), mail());
    let events = Arc::new(Events {
        recent: vec![other, unreadable.clone(), last.clone(), older.clone()],
        denied: Mutex::new(vec![unreadable]),
    });
    let finder = RecordedEvents {
        events: Arc::clone(&events),
        access: Arc::clone(&events),
    };

    let found = finder.last_matching(&routine).await.unwrap().unwrap();
    assert_eq!(found.pending.event, last);
    assert_eq!(Some(found.pending.action_id), routine.id);

    events.denied.lock().unwrap().extend([last, older]);
    assert!(finder.last_matching(&routine).await.unwrap().is_none());
}
