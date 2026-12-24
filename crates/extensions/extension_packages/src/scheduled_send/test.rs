use super::*;
use serde_json::json;
use std::sync::atomic::{AtomicI64, Ordering};

struct FakeHost {
    now: AtomicI64,
    store: ScheduleStore,
}

impl FakeHost {
    fn new(now_epoch_secs: i64) -> Self {
        Self {
            now: AtomicI64::new(now_epoch_secs),
            store: ScheduleStore::default(),
        }
    }
}

impl ScheduledSendHost for FakeHost {
    fn now_epoch_secs(&self) -> i64 {
        self.now.load(Ordering::SeqCst)
    }

    fn store(&self) -> &ScheduleStore {
        &self.store
    }
}

#[test]
fn scheduled_send_rejects_past_timestamp_and_dispatches_due_messages() {
    let base = parse_utc_iso_secs("2026-12-21T12:00:00Z").unwrap();
    let host = FakeHost::new(base);

    let past = ScheduledSend::call_tool(
        &host,
        "schedule",
        &json!({
            "action": "schedule",
            "body": "Too late",
            "scheduledForIso": "2026-12-21T11:59:00Z"
        }),
    );
    assert_eq!(past.unwrap_err().code, "invalid_input");

    let created = ScheduledSend::call_tool(
        &host,
        "schedule",
        &json!({
            "action": "schedule",
            "id": "m1",
            "conversationId": "c1",
            "body": "Morning check",
            "scheduledForIso": "2026-12-21T12:05:00Z"
        }),
    )
    .unwrap();
    assert_eq!(created["item"]["id"], "m1");
    assert!(ScheduledSend::dispatch_due(&host).unwrap().is_empty());

    host.now.store(base + 300, Ordering::SeqCst);
    assert_eq!(ScheduledSend::dispatch_due(&host).unwrap(), vec!["m1"]);
    assert!(ScheduledSend::dispatch_due(&host).unwrap().is_empty());
}

#[test]
fn scheduled_send_cancels_and_validates_leap_day() {
    assert!(parse_utc_iso_secs("2024-02-29T00:00:00Z").is_ok());
    assert!(parse_utc_iso_secs("2026-02-29T00:00:00Z").is_err());

    let base = parse_utc_iso_secs("2026-12-21T12:00:00Z").unwrap();
    let host = FakeHost::new(base);
    ScheduledSend::call_tool(
        &host,
        "schedule",
        &json!({
            "action": "schedule",
            "id": "m2",
            "body": "Draft",
            "scheduledForIso": "2026-12-22T09:00:00Z"
        }),
    )
    .unwrap();
    let cancelled = ScheduledSend::call_tool(
        &host,
        "schedule",
        &json!({ "action": "cancel", "id": "m2" }),
    )
    .unwrap();
    assert_eq!(cancelled["status"], "cancelled");
    assert_eq!(ScheduledSend::delete_data(&host), 1);
}
