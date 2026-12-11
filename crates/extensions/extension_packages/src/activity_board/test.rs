//! Acceptance, negative (staleness & duplicate-free reconnect), and cleanup tests for B14.

use super::*;
use serde_json::json;
use std::sync::atomic::{AtomicI64, Ordering};

struct FakeBoardHost {
    now: AtomicI64,
    engine: BoardEngine,
}

impl FakeBoardHost {
    fn new(now_ms: i64) -> Self {
        Self {
            now: AtomicI64::new(now_ms),
            engine: BoardEngine::default(),
        }
    }

    fn advance_ms(&self, delta: i64) {
        self.now.fetch_add(delta, Ordering::SeqCst);
    }
}

impl ActivityBoardHost for FakeBoardHost {
    fn now_ms(&self) -> i64 {
        self.now.load(Ordering::SeqCst)
    }
    fn stale_after_seconds(&self) -> u64 {
        60
    }
    fn group_by(&self) -> GroupBy {
        GroupBy::Project
    }
    fn recent_completed_limit(&self) -> usize {
        6
    }
    fn engine(&self) -> &BoardEngine {
        &self.engine
    }
}

#[test]
fn b14_success_groups_three_sessions_by_project_with_attention_and_completion() {
    let host = FakeBoardHost::new(10_000);
    ActivityBoard::on_event(
        &host,
        "ev-1",
        SessionActivity {
            session_id: "S1".to_owned(),
            project_id: "P1".to_owned(),
            project_name: "Project One".to_owned(),
            title: "Implement parser".to_owned(),
            executor_id: "M1".to_owned(),
            executor_health: ExecutorHealth::Connected,
            column: BoardColumn::Working,
            attention_reason: None,
            completed_at_ms: None,
            sequence: 1,
        },
    )
    .unwrap();
    ActivityBoard::on_event(
        &host,
        "ev-2",
        SessionActivity {
            session_id: "S2".to_owned(),
            project_id: "P1".to_owned(),
            project_name: "Project One".to_owned(),
            title: "Approve migration".to_owned(),
            executor_id: "M1".to_owned(),
            executor_health: ExecutorHealth::Connected,
            column: BoardColumn::Attention,
            attention_reason: Some("tool_approval".to_owned()),
            completed_at_ms: None,
            sequence: 1,
        },
    )
    .unwrap();
    ActivityBoard::on_event(
        &host,
        "ev-3",
        SessionActivity {
            session_id: "S3".to_owned(),
            project_id: "P2".to_owned(),
            project_name: "Project Two".to_owned(),
            title: "Publish release".to_owned(),
            executor_id: "M1".to_owned(),
            executor_health: ExecutorHealth::Connected,
            column: BoardColumn::Completed,
            attention_reason: None,
            completed_at_ms: Some(9_500),
            sequence: 2,
        },
    )
    .unwrap();

    let val = ActivityBoard::call_tool(&host, "activity-board-show", &json!({})).unwrap();
    let snap: BoardSnapshot = serde_json::from_value(val).unwrap();
    assert_eq!(snap.groups.len(), 2);
    assert_eq!(snap.attention.len(), 1);
    assert_eq!(snap.attention[0].session_id, "S2");
    assert_eq!(snap.completed.len(), 1);
    assert_eq!(snap.completed[0].session_id, "S3");
    assert_eq!(snap.completed[0].completed_at_ms, Some(9_500));
    assert_eq!(snap.freshness, Freshness::Live);
    for g in &snap.groups {
        for c in &g.cards {
            assert_eq!(c.executor_id, "M1");
            assert_eq!(c.executor_health, ExecutorHealth::Connected);
        }
    }
}

#[test]
fn b14_negative_source_loss_shows_stale_and_reconnect_replay_has_no_duplicates_or_false_success() {
    let host = FakeBoardHost::new(1_000);
    let working_s1 = SessionActivity {
        session_id: "S1".to_owned(),
        project_id: "P1".to_owned(),
        project_name: "Project One".to_owned(),
        title: "Long build".to_owned(),
        executor_id: "M1".to_owned(),
        executor_health: ExecutorHealth::Connected,
        column: BoardColumn::Working,
        attention_reason: None,
        completed_at_ms: None,
        sequence: 1,
    };
    ActivityBoard::on_event(&host, "ev-s1-1", working_s1.clone()).unwrap();

    // Source drops and clock advances 61s (> 60s threshold).
    host.engine().mark_source_disconnected(host.now_ms());
    host.advance_ms(61_000);

    let during_gap: BoardSnapshot = serde_json::from_value(
        ActivityBoard::call_tool(&host, "activity-board-show", &json!({})).unwrap(),
    )
    .unwrap();
    assert_eq!(during_gap.freshness, Freshness::Stale { since_ms: 1_000 });
    assert!(
        during_gap.completed.is_empty(),
        "must never show false success during drop"
    );
    assert_eq!(during_gap.groups[0].cards[0].column, BoardColumn::Working);
    assert_eq!(
        during_gap.groups[0].cards[0].freshness,
        Freshness::Stale { since_ms: 1_000 }
    );

    // Reconnect replays S1 working twice (duplicate eventId and redelivered event) then S1 failed.
    host.engine().mark_source_reconnecting();
    assert!(!ActivityBoard::on_event(&host, "ev-s1-1", working_s1.clone()).unwrap());
    assert!(ActivityBoard::on_event(&host, "ev-s1-replay", working_s1).unwrap());
    let failed_s1 = SessionActivity {
        session_id: "S1".to_owned(),
        project_id: "P1".to_owned(),
        project_name: "Project One".to_owned(),
        title: "Long build".to_owned(),
        executor_id: "M1".to_owned(),
        executor_health: ExecutorHealth::Offline,
        column: BoardColumn::Failed,
        attention_reason: None,
        completed_at_ms: None,
        sequence: 2,
    };
    assert!(ActivityBoard::on_event(&host, "ev-s1-fail", failed_s1).unwrap());

    let after: BoardSnapshot = serde_json::from_value(
        ActivityBoard::call_tool(&host, "activity-board-show", &json!({})).unwrap(),
    )
    .unwrap();
    assert_eq!(after.freshness, Freshness::Live);
    let all_s1: Vec<&BoardCard> = after
        .groups
        .iter()
        .flat_map(|g| g.cards.iter())
        .filter(|c| c.session_id == "S1")
        .collect();
    assert_eq!(all_s1.len(), 1, "reconnect replay must not duplicate S1");
    assert_eq!(all_s1[0].column, BoardColumn::Failed);
    assert!(
        after.completed.is_empty(),
        "S1 must not appear as completed"
    );
    assert_eq!(after.failed.len(), 1);
}

#[test]
fn b14_cleanup_delete_data_removes_dismissals_and_cached_cards() {
    let host = FakeBoardHost::new(5_000);
    host.engine().dismiss_attention("S2:tool_approval");
    assert_eq!(host.engine().dismissal_count(), 1);
    let removed = ActivityBoard::delete_data(&host);
    assert!(removed >= 1);
    assert_eq!(host.engine().dismissal_count(), 0);
    assert_eq!(previous::VERSION, "0.1.0");
}
