//! Measures delegated work against the fan-out cap while the number of
//! registered agent teammates grows, with stand-in turns that call no model.
//! How to run it and what the numbers mean:
//! `docs/development/agent-capacity.md`.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use agent_harness_core::fanout::MAX_LIVE_FANOUT;
use tokio::task::JoinSet;

use super::*;

/// How long a stand-in turn takes.
const TURN: Duration = Duration::from_secs(1);
/// How often the agent harness service wakes waiting sessions.
const SWEEP: Duration = Duration::from_secs(5);

/// Hands one teammate `delegated` sessions at once and runs them all. Returns
/// the most that held a slot at once and how long each waited for its own.
async fn delegate(
    pool: &PgPool,
    teammate: &RoxUserIdStr<'static>,
    delegated: usize,
) -> (usize, Vec<Duration>) {
    let slots = PgFanoutSlots::new(pool.clone(), MAX_LIVE_FANOUT);
    let mut due = Vec::new();
    for _ in 0..delegated {
        due.push(session(pool).await);
    }
    let mut started = HashSet::new();
    let mut waited = Vec::new();
    let mut most = 0;
    let mut turns = JoinSet::new();
    let asked = Instant::now();
    let mut sweep = tokio::time::interval(SWEEP);
    loop {
        for id in due.drain(..) {
            if slots.claim(teammate, id).await.unwrap() == SlotClaim::Running {
                assert!(started.insert(id), "a session started twice");
                waited.push(asked.elapsed());
                turns.spawn(async move {
                    tokio::time::sleep(TURN).await;
                    id
                });
            }
        }
        most = most.max(turns.len());
        if started.len() == delegated && turns.is_empty() {
            return (most, waited);
        }
        tokio::select! {
            Some(finished) = turns.join_next() => slots.release(finished.unwrap()).await.unwrap(),
            _ = sweep.tick() => due = slots.wakeable(teammate).await.unwrap(),
        }
    }
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
#[ignore = "a measurement of about 40 seconds; see docs/development/agent-capacity.md"]
async fn delegated_work_against_the_number_of_registered_teammates(pool: PgPool) {
    let mut registered = Vec::new();
    for (register, delegated) in [(10, 3), (100, 6), (1000, 12), (1000, 3)] {
        while registered.len() < register {
            let name = format!("agent-{}", registered.len());
            registered.push(teammate_account(&pool, &name).await);
        }
        let (most, mut waited) = delegate(&pool, &registered[0], delegated).await;
        waited.sort();
        assert_eq!(most, usize::from(MAX_LIVE_FANOUT.get()).min(delegated));

        let held = sqlx::query_scalar!(
            r#"
            SELECT COUNT(*) AS "held!" FROM agent_session_fanout_slot
            WHERE claimed_at IS NOT NULL OR waiting_since IS NOT NULL
            "#
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(held, 0, "a finished session still holds a slot");

        println!(
            "delegated work: registered={register} delegated={delegated} active_limit={} \
             most_active={most} queue_latency_median={:?} queue_latency_max={:?}",
            MAX_LIVE_FANOUT.get(),
            waited[waited.len() / 2],
            waited[waited.len() - 1],
        );
    }
}
