//! Measures how long a stop takes to reach runs in progress on another
//! instance. How to run it and what the numbers mean:
//! `docs/development/agent-capacity.md`.

use std::time::{Duration, Instant};

use super::*;

/// How many stops each level is measured with.
const ROUNDS: usize = 50;

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
#[ignore = "a measurement; see docs/development/agent-capacity.md"]
async fn time_for_a_stop_to_reach_runs_in_progress(pool: PgPool) {
    let tracker = TaskTracker::new();
    let shutdown = CancellationToken::new();
    let running = RunStops::default();
    listen_for_stops(pool.clone(), running.clone(), &tracker, shutdown.clone()).await;
    let sending = RunStops::new(Some(Arc::new(PgStopRelay::new(pool.clone()))));

    for active in [1, 2, 4] {
        let mut took: Vec<Duration> = Vec::new();
        for _ in 0..ROUNDS {
            let runs: Vec<_> = (0..active).map(|_| generate_uuid_v7()).collect();
            let watches: Vec<_> = runs.iter().map(|run| (running.watch(), *run)).collect();
            let asked = Instant::now();
            for run in runs {
                sending.request(run).await.unwrap();
            }
            for (watch, run) in watches {
                tokio::time::timeout(Duration::from_secs(5), watch.stopped(run))
                    .await
                    .unwrap();
            }
            took.push(asked.elapsed());
        }
        took.sort();
        println!(
            "stops: active_runs={active} all_heard_median={:?} all_heard_max={:?}",
            took[ROUNDS / 2],
            took[ROUNDS - 1],
        );
    }

    shutdown.cancel();
    tracker.close();
    tracker.wait().await;
    assert!(tracker.is_empty());
}
