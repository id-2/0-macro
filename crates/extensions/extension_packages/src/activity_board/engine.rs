//! Activity board reconciliation, staleness tracking, and idempotent event handling.

use super::model::{
    BoardCard, BoardColumn, BoardSnapshot, Freshness, GroupBy, ProjectGroup, SessionActivity,
};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

#[derive(Clone, Debug)]
struct StoredSession {
    activity: SessionActivity,
    last_confirmed_at_ms: i64,
}

#[derive(Default)]
struct Inner {
    sessions: BTreeMap<String, StoredSession>,
    seen_event_ids: BTreeSet<String>,
    dismissals: BTreeSet<String>,
    source_connected: bool,
    disconnected_since_ms: Option<i64>,
    last_confirmed_at_ms: Option<i64>,
    recovering: bool,
}

pub struct BoardEngine {
    inner: Mutex<Inner>,
}

impl Default for BoardEngine {
    fn default() -> Self {
        Self {
            inner: Mutex::new(Inner {
                source_connected: true,
                ..Inner::default()
            }),
        }
    }
}

impl BoardEngine {
    /// Upserts one session event. Deduplicates by `event_id` and enforces
    /// monotonic sequence per `session_id` so reconnect replays NEVER create
    /// duplicates or overwrite a terminal failure with an older working state.
    pub fn upsert_event(&self, event_id: &str, activity: SessionActivity, now_ms: i64) -> bool {
        let mut inner = self.inner.lock().unwrap();
        if !inner.seen_event_ids.insert(event_id.to_owned()) {
            return false;
        }
        if let Some(existing) = inner.sessions.get(&activity.session_id)
            && activity.sequence < existing.activity.sequence
        {
            return false;
        }
        inner.source_connected = true;
        inner.disconnected_since_ms = None;
        inner.recovering = false;
        inner.last_confirmed_at_ms = Some(now_ms);
        inner.sessions.insert(
            activity.session_id.clone(),
            StoredSession {
                activity,
                last_confirmed_at_ms: now_ms,
            },
        );
        true
    }

    pub fn mark_source_disconnected(&self, now_ms: i64) {
        let mut inner = self.inner.lock().unwrap();
        if inner.source_connected {
            inner.source_connected = false;
            inner.recovering = false;
            inner.disconnected_since_ms = Some(inner.last_confirmed_at_ms.unwrap_or(now_ms));
        }
    }

    pub fn mark_source_reconnecting(&self) {
        let mut inner = self.inner.lock().unwrap();
        inner.recovering = true;
    }

    pub fn dismiss_attention(&self, dismissal_key: &str) {
        self.inner
            .lock()
            .unwrap()
            .dismissals
            .insert(dismissal_key.to_owned());
    }

    pub fn dismissal_count(&self) -> usize {
        self.inner.lock().unwrap().dismissals.len()
    }

    pub fn clear_all(&self) -> usize {
        let mut inner = self.inner.lock().unwrap();
        let count = inner.sessions.len() + inner.dismissals.len() + inner.seen_event_ids.len();
        inner.sessions.clear();
        inner.dismissals.clear();
        inner.seen_event_ids.clear();
        inner.disconnected_since_ms = None;
        inner.last_confirmed_at_ms = None;
        inner.source_connected = true;
        inner.recovering = false;
        count
    }

    pub fn build_snapshot(
        &self,
        group_by: GroupBy,
        recent_completed_limit: usize,
        now_ms: i64,
        stale_after_seconds: u64,
        project_filter: Option<&str>,
    ) -> BoardSnapshot {
        let inner = self.inner.lock().unwrap();
        let stale_threshold_ms = (stale_after_seconds as i64) * 1000;
        let board_freshness = if inner.recovering {
            Freshness::Recovering
        } else if !inner.source_connected {
            let since = inner.disconnected_since_ms.unwrap_or(now_ms);
            if now_ms - since >= stale_threshold_ms {
                Freshness::Stale { since_ms: since }
            } else {
                Freshness::Recovering
            }
        } else if let Some(last) = inner.last_confirmed_at_ms {
            if now_ms - last >= stale_threshold_ms {
                Freshness::Stale { since_ms: last }
            } else {
                Freshness::Live
            }
        } else {
            Freshness::Live
        };

        let mut all_cards: Vec<BoardCard> = inner
            .sessions
            .values()
            .filter(|s| project_filter.is_none_or(|p| s.activity.project_id == p))
            .map(|s| BoardCard {
                session_id: s.activity.session_id.clone(),
                project_id: s.activity.project_id.clone(),
                project_name: s.activity.project_name.clone(),
                title: s.activity.title.clone(),
                executor_id: s.activity.executor_id.clone(),
                executor_health: s.activity.executor_health,
                column: s.activity.column,
                attention_reason: s.activity.attention_reason.clone(),
                completed_at_ms: s.activity.completed_at_ms,
                last_confirmed_at_ms: s.last_confirmed_at_ms,
                freshness: board_freshness,
            })
            .collect();

        let attention: Vec<BoardCard> = all_cards
            .iter()
            .filter(|c| c.column == BoardColumn::Attention)
            .filter(|c| {
                let key = format!(
                    "{}:{}",
                    c.session_id,
                    c.attention_reason.as_deref().unwrap_or("")
                );
                !inner.dismissals.contains(&key)
            })
            .cloned()
            .collect();

        let mut completed: Vec<BoardCard> = all_cards
            .iter()
            .filter(|c| c.column == BoardColumn::Completed)
            .cloned()
            .collect();
        completed.sort_by_key(|a| std::cmp::Reverse(a.completed_at_ms));
        completed.truncate(recent_completed_limit);

        let failed: Vec<BoardCard> = all_cards
            .iter()
            .filter(|c| c.column == BoardColumn::Failed)
            .cloned()
            .collect();

        let mut grouped: BTreeMap<String, (String, Vec<BoardCard>)> = BTreeMap::new();
        for card in all_cards.drain(..) {
            let (gk, gl) = match group_by {
                GroupBy::Project => (card.project_id.clone(), card.project_name.clone()),
                GroupBy::Executor => (card.executor_id.clone(), card.executor_id.clone()),
                GroupBy::Status => {
                    let s = format!("{:?}", card.column).to_lowercase();
                    (s.clone(), s)
                }
            };
            grouped
                .entry(gk)
                .or_insert_with(|| (gl, Vec::new()))
                .1
                .push(card);
        }

        let groups = grouped
            .into_iter()
            .map(|(group_key, (group_label, cards))| ProjectGroup {
                group_key,
                group_label,
                cards,
            })
            .collect();

        BoardSnapshot {
            freshness: board_freshness,
            last_confirmed_at_ms: inner.last_confirmed_at_ms,
            groups,
            attention,
            completed,
            failed,
        }
    }
}
