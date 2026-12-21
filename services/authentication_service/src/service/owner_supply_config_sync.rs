//! Publish committed owner supply policy to Core, independently of usage.

use std::time::Duration;

use reqwest::{Method, StatusCode};
use serde::Deserialize;
use serde_json::Value;
use sqlx::PgPool;
use tokio::{task::JoinHandle, time::Instant};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use super::inference_keys::OmniRouteCoreClient;

const SNAPSHOT_PATH: &str = "/rox/owner/supply/config-snapshot";
const POLL_INTERVAL: Duration = Duration::from_secs(2);
const DB_WARN_INTERVAL: Duration = Duration::from_secs(60);

#[derive(sqlx::FromRow)]
struct Claim {
    version: i64,
    lease: Uuid,
    payload: Value,
}

async fn claim(db: &PgPool) -> Result<Option<Claim>, sqlx::Error> {
    let mut tx = db.begin().await?;
    let due: Option<bool> = sqlx::query_scalar(
        "SELECT singleton FROM owner_supply_config_sync
         WHERE singleton AND next_attempt_at <= statement_timestamp()
         FOR UPDATE SKIP LOCKED",
    )
    .fetch_optional(&mut *tx)
    .await?;
    if due.is_none() {
        tx.commit().await?;
        return Ok(None);
    }
    // Capture the configuration with a fresh statement snapshot after taking
    // the revision lock. A writer cannot commit changes to it before we finish.
    let claimed = sqlx::query_as(
        "UPDATE owner_supply_config_sync
         SET lease = $1, attempts = least(attempts + 1, 9),
             next_attempt_at = statement_timestamp() + interval '60 seconds'
         WHERE singleton
         RETURNING version, lease, owner_supply_config_payload(version) AS payload",
    )
    .bind(Uuid::now_v7())
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Some(claimed))
}

async fn finish(db: &PgPool, claim: &Claim, acknowledged: bool) -> Result<bool, sqlx::Error> {
    let result = sqlx::query(
        "UPDATE owner_supply_config_sync
         SET acknowledged_version = CASE WHEN $3 THEN version ELSE acknowledged_version END,
             next_attempt_at = CASE WHEN $3 THEN NULL ELSE
                 statement_timestamp() + make_interval(secs => least(300, (1 << attempts))) END,
             lease = NULL
         WHERE singleton AND version = $1 AND lease = $2",
    )
    .bind(claim.version)
    .bind(claim.lease)
    .bind(acknowledged)
    .execute(db)
    .await?;
    Ok(result.rows_affected() == 1)
}

#[derive(Deserialize)]
struct Reply {
    status: ReplyStatus,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum ReplyStatus {
    Applied,
    Unchanged,
    Stale,
}

#[derive(Debug)]
enum PublishError {
    Unconfigured,
    Transport,
    HttpStatus(StatusCode),
    InvalidReply,
    Stale,
}

async fn publish(core: &OmniRouteCoreClient, payload: &Value) -> Result<(), PublishError> {
    let mut response = core
        .authenticated_request(Method::POST, SNAPSHOT_PATH)
        .ok_or(PublishError::Unconfigured)?
        .json(payload)
        .send()
        .await
        .map_err(|_| PublishError::Transport)?;
    if response.status() != StatusCode::OK {
        return Err(PublishError::HttpStatus(response.status()));
    }
    let mut reply = [0; 1024];
    let mut len = 0;
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| PublishError::Transport)?
    {
        let end = len + chunk.len();
        reply
            .get_mut(len..end)
            .ok_or(PublishError::InvalidReply)?
            .copy_from_slice(&chunk);
        len = end;
    }
    match serde_json::from_slice::<Reply>(&reply[..len])
        .map_err(|_| PublishError::InvalidReply)?
        .status
    {
        ReplyStatus::Applied | ReplyStatus::Unchanged => Ok(()),
        ReplyStatus::Stale => Err(PublishError::Stale),
    }
}

async fn sync_once(db: &PgPool, core: &OmniRouteCoreClient) -> Result<(), sqlx::Error> {
    let Some(claim) = claim(db).await? else {
        return Ok(());
    };
    let delivery = publish(core, &claim.payload).await;
    if finish(db, &claim, delivery.is_ok()).await?
        && let Err(error) = delivery
    {
        // Don't log payloads, response bodies, URLs, bearer headers or raw errors.
        let (reason, http_status) = match error {
            PublishError::Unconfigured => ("unconfigured", None),
            PublishError::Transport => ("transport", None),
            PublishError::HttpStatus(status) => ("http_status", Some(status.as_u16())),
            PublishError::InvalidReply => ("invalid_reply", None),
            PublishError::Stale => ("stale_revision", None),
        };
        tracing::warn!(
            version = claim.version,
            reason,
            ?http_status,
            "owner supply config sync postponed"
        );
    }
    Ok(())
}

/// Start the configuration publisher with the server's management client.
/// The caller owns rollout gating and the shutdown token.
#[must_use]
pub(crate) fn spawn_owner_supply_config_sync(
    db: PgPool,
    core: OmniRouteCoreClient,
    stop: CancellationToken,
) -> JoinHandle<()> {
    tokio::spawn(async move {
        let mut warn_at = Instant::now();
        let mut ticks = tokio::time::interval(POLL_INTERVAL);
        ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tokio::select! {
                biased;
                () = stop.cancelled() => return,
                _ = ticks.tick() => {}
            }
            let result = tokio::select! {
                biased;
                () = stop.cancelled() => return,
                result = sync_once(&db, &core) => result,
            };
            if result.is_err() && Instant::now() >= warn_at {
                tracing::warn!("owner supply config sync database operation postponed");
                warn_at = Instant::now() + DB_WARN_INTERVAL;
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::service::inference_keys::OmniRouteCoreConfig;
    use serde_json::json;
    use wiremock::{Mock, MockServer, ResponseTemplate, matchers};

    #[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
    async fn retries_unacknowledged_snapshots_and_clears_a_confirmed_revision(db: PgPool) {
        let server = MockServer::start().await;
        let client =
            OmniRouteCoreClient::new(OmniRouteCoreConfig::new(server.uri(), "test-token")).unwrap();
        let (version, initial_acknowledged): (i64, i64) =
            sqlx::query_as("SELECT version, acknowledged_version FROM owner_supply_config_sync")
                .fetch_one(&db)
                .await
                .unwrap();
        assert!(version > initial_acknowledged);

        for (status, body) in [
            (503, json!({"status": "applied"})),
            (200, json!({"status": "stale"})),
            (200, json!({"status": "unknown"})),
            (200, json!({"status": "unchanged"})),
        ] {
            let _response = Mock::given(matchers::method("POST"))
                .and(matchers::path(SNAPSHOT_PATH))
                .and(matchers::header("authorization", "Bearer test-token"))
                .respond_with(ResponseTemplate::new(status).set_body_json(&body))
                .expect(1)
                .mount_as_scoped(&server)
                .await;
            sync_once(&db, &client).await.unwrap();
            let (acknowledged, pending): (i64, bool) = sqlx::query_as(
                "SELECT acknowledged_version, next_attempt_at IS NOT NULL
                 FROM owner_supply_config_sync",
            )
            .fetch_one(&db)
            .await
            .unwrap();
            let confirmed = body["status"] == "unchanged";
            let expected_acknowledged = if confirmed {
                version
            } else {
                initial_acknowledged
            };
            assert_eq!((acknowledged, pending), (expected_acknowledged, !confirmed));
            if !confirmed {
                sqlx::query("UPDATE owner_supply_config_sync SET next_attempt_at = now()")
                    .execute(&db)
                    .await
                    .unwrap();
            }
        }
        let requests = server.received_requests().await.unwrap();
        let sent = &requests[0].body;
        for request in &requests[1..] {
            assert_eq!(&request.body, sent);
        }
    }

    #[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
    async fn concurrent_publish_cannot_acknowledge_newer_config(db: PgPool) {
        let original = claim(&db).await.unwrap().unwrap();
        assert!(claim(&db).await.unwrap().is_none());
        sqlx::query(
            "UPDATE owner_capacity_pools SET enabled = false WHERE pool_id = 'pool_paid_api'",
        )
        .execute(&db)
        .await
        .unwrap();
        assert!(!finish(&db, &original, true).await.unwrap());
        let new = claim(&db).await.unwrap().unwrap();
        assert!(new.version > original.version);
        let paid_pool = new.payload["pools"]
            .as_array()
            .unwrap()
            .iter()
            .find(|pool| pool["poolId"] == "pool_paid_api")
            .unwrap();
        assert_eq!(paid_pool["enabled"], false);
    }
}
