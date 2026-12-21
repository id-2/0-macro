//! Runs due `scheduled` Knowledge Base Smart Rules until the service shuts down.

use std::{sync::Arc, time::Duration};

use kb_core::ports::KbService;
use tokio::time::MissedTickBehavior;
use tokio_util::sync::CancellationToken;

/// Shortest Smart Rule interval is 15 minutes, so a minute's delay is invisible
/// while keeping idle polls to one indexed query a minute per replica.
const POLL_INTERVAL: Duration = Duration::from_secs(60);

/// Poll for due scheduled Smart Rules and run each as its creator.
pub(crate) async fn run<S: KbService>(service: Arc<S>, cancellation: CancellationToken) {
    let mut interval = tokio::time::interval(POLL_INTERVAL);
    interval.set_missed_tick_behavior(MissedTickBehavior::Skip);

    loop {
        tokio::select! {
            biased;
            _ = cancellation.cancelled() => return,
            _ = interval.tick() => {}
        }

        tokio::select! {
            biased;
            _ = cancellation.cancelled() => return,
            result = service.run_due_scheduled_smart_rules() => {
                // The service records one span per pass and logs each failed rule.
                let _ = result.inspect_err(|error| {
                    tracing::warn!(error = %error, "scheduled kb smart rules pass failed");
                });
            }
        }
    }
}
