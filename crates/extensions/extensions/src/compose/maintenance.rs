//! The lifecycle's periodic work: turn back temporary enables that ran out, settle operations whose apply was
//! lost, and purge old plans. Every replica runs it; each step is safe to run concurrently (`SKIP LOCKED` and
//! profile locks).

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use chrono::Utc;

use super::Platform;

/// How often the maintenance pass runs.
pub const MAINTENANCE_INTERVAL: Duration = Duration::from_secs(15);

/// A claimed operation older than this ended without a commit.
const RECOVER_AFTER: chrono::Duration = chrono::Duration::minutes(2);

/// Run one maintenance pass. Failures are logged; the next pass retries.
pub async fn run_maintenance_pass(platform: &Platform) {
    let lifecycle = platform.lifecycle();
    match lifecycle.expire_due().await {
        Ok(0) => {}
        Ok(count) => tracing::info!(count, "temporary extension enables turned back"),
        Err(error) => tracing::warn!(?error, "extension temporary-enable expiry failed"),
    }
    if let Err(error) = lifecycle.recover(RECOVER_AFTER).await {
        tracing::warn!(?error, "extension operation recovery failed");
    }
    if let Err(error) = lifecycle.purge_plans(Utc::now()).await {
        tracing::warn!(?error, "extension plan purge failed");
    }
    if let Err(error) = platform.leases().sweep().await {
        tracing::warn!(?error, "extension lease sweep failed");
    }
}

/// Run [`run_maintenance_pass`] every [`MAINTENANCE_INTERVAL`] until `shutdown` resolves.
pub async fn run_maintenance(platform: Arc<Platform>, shutdown: impl Future<Output = ()> + Send) {
    let mut shutdown = std::pin::pin!(shutdown);
    loop {
        run_maintenance_pass(&platform).await;
        if tokio::time::timeout(MAINTENANCE_INTERVAL, shutdown.as_mut())
            .await
            .is_ok()
        {
            break;
        }
    }
}
