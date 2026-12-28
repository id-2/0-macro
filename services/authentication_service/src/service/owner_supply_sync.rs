//! Durably project committed owner allocations to Core. Only a validated
//! acknowledgment advances a claimed version; canceled or lost sends retry.

use std::time::Duration;

use reqwest::{Method, StatusCode};
use serde::Deserialize;
use serde_json::Value;
use sqlx::PgPool;
use tokio::{task::JoinSet, time::Instant};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use super::inference_keys::OmniRouteCoreClient;

const SNAPSHOT_PATH: &str = "/rox/owner/supply/allocation-snapshot";
const REPLY_LIMIT: usize = 1024;
const POLL_INTERVAL: Duration = Duration::from_secs(1);
const PRESET_SWEEP_INTERVAL: Duration = Duration::from_secs(60);
const PRESET_SWEEP_ACCOUNTS: i64 = 200;
const PRESET_SWEEP_BACKLOG: i64 = 100;
const WARN_INTERVAL: Duration = Duration::from_secs(60);

#[derive(sqlx::FromRow)]
struct Claim {
    account_id: Uuid,
    pool_id: String,
    version: i64,
    payload: Value,
    lease: Uuid,
}

async fn claim(db: &PgPool) -> Result<Option<Claim>, sqlx::Error> {
    let mut tx = db.begin().await?;
    let key: Option<(Uuid, String)> = sqlx::query_as(
        "SELECT account_id, pool_id
         FROM owner_supply_allocation_outbox
         WHERE next_attempt_at <= statement_timestamp()
         ORDER BY next_attempt_at, account_id, pool_id
         LIMIT 1 FOR UPDATE SKIP LOCKED",
    )
    .fetch_optional(&mut *tx)
    .await?;
    let Some((account, pool)) = key else {
        tx.commit().await?;
        return Ok(None);
    };
    // Read the source in a fresh statement after taking the lock. The locking
    // statement could see a newer queue row than its original MVCC snapshot.
    let claimed = sqlx::query_as(
        "WITH observed AS MATERIALIZED (
             SELECT CASE WHEN q.payload IS NULL THEN (
                 SELECT CASE WHEN count(*) = 1 THEN min(e.plan_tier) END
                 FROM owner_effective_entitlement(q.account_id, statement_timestamp()) e
             ) ELSE q.entitlement_tier END AS tier
             FROM owner_supply_allocation_outbox q WHERE (q.account_id, q.pool_id) = ($1, $2)
         )
         UPDATE owner_supply_allocation_outbox q SET
             payload = coalesce(q.payload, owner_supply_allocation_payload(
                 q.account_id, q.pool_id, q.version, c.tier)),
             entitlement_tier = c.tier,
             refresh_at = coalesce(q.refresh_at, statement_timestamp() + interval '1 minute'),
             next_attempt_at = statement_timestamp() + interval '30 seconds',
             lease = $3, attempts = least(q.attempts + 1, 9)
         FROM observed c WHERE (q.account_id, q.pool_id) = ($1, $2)
         RETURNING q.account_id, q.pool_id, q.version, q.payload, q.lease",
    )
    .bind(account)
    .bind(pool)
    .bind(Uuid::now_v7())
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Some(claimed))
}

async fn finish(db: &PgPool, claim: &Claim, acknowledged: bool) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE owner_supply_allocation_outbox
         SET next_attempt_at = CASE WHEN $5 THEN NULL ELSE
                 statement_timestamp() + make_interval(secs => least(300, (1 << attempts)))
             END,
             lease = NULL
         WHERE account_id = $1 AND pool_id = $2 AND version = $3 AND lease = $4",
    )
    .bind(claim.account_id)
    .bind(&claim.pool_id)
    .bind(claim.version)
    .bind(claim.lease)
    .bind(acknowledged)
    .execute(db)
    .await?;
    Ok(())
}

async fn refresh_entitlements(db: &PgPool) -> Result<(), sqlx::Error> {
    // Existing projections also follow changes to the effective entitlement,
    // including an assignment ending without a table write.
    sqlx::query(
        "WITH candidates AS MATERIALIZED (
             SELECT account_id, pool_id, entitlement_tier
             FROM owner_supply_allocation_outbox
             WHERE refresh_at <= statement_timestamp()
             ORDER BY refresh_at, account_id, pool_id
             LIMIT 128 FOR UPDATE SKIP LOCKED
         ), changes AS MATERIALIZED (
             SELECT c.account_id, c.pool_id, c.entitlement_tier IS DISTINCT FROM (
                 SELECT CASE WHEN count(*) = 1 THEN min(e.plan_tier) END
                 FROM owner_effective_entitlement(c.account_id, statement_timestamp()) e
             ) AS changed
             FROM candidates c
         )
         UPDATE owner_supply_allocation_outbox q SET
             version = q.version + c.changed::int,
             payload = CASE WHEN c.changed THEN NULL ELSE q.payload END,
             refresh_at = CASE WHEN c.changed THEN NULL ELSE statement_timestamp() + interval '1 minute' END,
             next_attempt_at = CASE WHEN c.changed THEN statement_timestamp() ELSE q.next_attempt_at END,
             lease = CASE WHEN c.changed THEN NULL ELSE q.lease END,
             attempts = CASE WHEN c.changed THEN 0 ELSE q.attempts END
         FROM changes c WHERE (q.account_id, q.pool_id) = (c.account_id, c.pool_id)",
    )
    .execute(db)
    .await?;
    Ok(())
}

/// Walks all accounts in small pages and queues those whose tier has a preset
/// but which have no projection yet. Triggers cover accounts present when a
/// preset is written; one that signs up or changes tier later has no row to
/// refresh.
struct PresetSweep {
    after: Uuid,
    next_at: Instant,
}

impl PresetSweep {
    fn new(now: Instant) -> Self {
        Self {
            after: Uuid::nil(),
            next_at: now,
        }
    }

    /// Queues one page when it is due. Unsent rows postpone the page, so an
    /// owner's change waits behind about one page per running worker. Rows that
    /// were tried and failed do not count, or a few bad ones would end the sweep.
    async fn step(&mut self, db: &PgPool) -> Result<(), sqlx::Error> {
        if Instant::now() < self.next_at {
            return Ok(());
        }
        let backlog = sqlx::query_scalar!(
            r#"SELECT count(*) AS "count!" FROM (
                 SELECT 1 FROM owner_supply_allocation_outbox
                 WHERE next_attempt_at <= statement_timestamp() AND attempts = 0
                 LIMIT $1
             ) due"#,
            PRESET_SWEEP_BACKLOG,
        )
        .fetch_one(db)
        .await?;
        if backlog >= PRESET_SWEEP_BACKLOG {
            return Ok(());
        }
        match queue_new_preset_members(db, self.after).await? {
            Some(last) => self.after = last,
            None => *self = Self::new(Instant::now() + PRESET_SWEEP_INTERVAL),
        }
        Ok(())
    }
}

/// Returns the last account of a full page, or `None` after the final page.
#[tracing::instrument(
    name = "owner_supply.queue_new_preset_members",
    skip_all,
    fields(queued = tracing::field::Empty)
)]
async fn queue_new_preset_members(db: &PgPool, after: Uuid) -> Result<Option<Uuid>, sqlx::Error> {
    let page = sqlx::query!(
        r#"WITH page AS MATERIALIZED (
             SELECT id FROM accounts WHERE id > $1 ORDER BY id LIMIT $2
         ), queued AS (
             INSERT INTO owner_supply_allocation_outbox (account_id, pool_id)
             SELECT DISTINCT page.id, p.pool_id
             FROM page
             CROSS JOIN LATERAL owner_effective_entitlement(page.id, statement_timestamp()) e
             JOIN owner_pool_allocation_presets p ON p.tier = e.plan_tier
             WHERE NOT EXISTS (
                 SELECT 1 FROM owner_supply_allocation_outbox q
                 WHERE q.account_id = page.id AND q.pool_id = p.pool_id
             )
             ORDER BY page.id, p.pool_id
             ON CONFLICT (account_id, pool_id) DO NOTHING
             RETURNING 1
         )
         SELECT (SELECT id FROM page ORDER BY id DESC LIMIT 1) AS last,
                (SELECT count(*) FROM page) AS "accounts!",
                (SELECT count(*) FROM queued) AS "queued!""#,
        after,
        PRESET_SWEEP_ACCOUNTS,
    )
    .fetch_one(db)
    .await?;
    tracing::Span::current().record("queued", page.queued);
    Ok(page.last.filter(|_| page.accounts == PRESET_SWEEP_ACCOUNTS))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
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

enum Failure {
    Database,
    Transport,
    Http(StatusCode),
    InvalidReply,
}

impl From<sqlx::Error> for Failure {
    fn from(_: sqlx::Error) -> Self {
        Self::Database
    }
}

impl Failure {
    fn category(&self) -> &'static str {
        match self {
            Self::Database => "database",
            Self::Transport => "transport",
            Self::Http(_) => "http",
            Self::InvalidReply => "invalid_reply",
        }
    }

    fn http_status(&self) -> Option<u16> {
        match self {
            Self::Http(status) => Some(status.as_u16()),
            _ => None,
        }
    }
}

async fn deliver(client: &OmniRouteCoreClient, payload: &Value) -> Result<(), Failure> {
    let mut response = client
        .authenticated_request(Method::POST, SNAPSHOT_PATH)
        .ok_or(Failure::Transport)?
        .json(payload)
        .send()
        .await
        .map_err(|_| Failure::Transport)?;
    if response.status() != StatusCode::OK {
        return Err(Failure::Http(response.status()));
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| Failure::Transport)? {
        if chunk.len() > REPLY_LIMIT - body.len() {
            return Err(Failure::InvalidReply);
        }
        body.extend_from_slice(&chunk);
    }
    let reply: Reply = serde_json::from_slice(&body).map_err(|_| Failure::InvalidReply)?;
    match reply.status {
        ReplyStatus::Applied | ReplyStatus::Unchanged | ReplyStatus::Stale => Ok(()),
    }
}

async fn sync_next(db: &PgPool, client: &OmniRouteCoreClient) -> Result<bool, Failure> {
    let Some(claim) = claim(db).await? else {
        return Ok(false);
    };
    let result = deliver(client, &claim.payload).await;
    finish(db, &claim, result.is_ok()).await?;
    result.map(|()| true)
}

async fn run(db: PgPool, client: OmniRouteCoreClient, stop: CancellationToken) {
    let mut refresh_at = Instant::now();
    let mut sweep = PresetSweep::new(refresh_at);
    let mut warn_at = refresh_at;
    loop {
        let result = tokio::select! {
            biased;
            () = stop.cancelled() => return,
            result = async {
                if Instant::now() >= refresh_at {
                    refresh_at = Instant::now() + POLL_INTERVAL;
                    refresh_entitlements(&db).await?;
                    // Delivery goes on when the sweep fails.
                    if let Err(error) = sweep.step(&db).await {
                        tracing::warn!(?error, "owner supply preset sweep postponed");
                        sweep.next_at = Instant::now() + PRESET_SWEEP_INTERVAL;
                    }
                }
                sync_next(&db, &client).await
            } => result,
        };
        match result {
            Ok(true) => continue,
            Ok(false) => {}
            Err(error) if Instant::now() >= warn_at => {
                tracing::warn!(
                    category = error.category(),
                    http_status = error.http_status(),
                    "owner supply allocation sync postponed"
                );
                warn_at = Instant::now() + WARN_INTERVAL;
            }
            Err(_) => {}
        }
        tokio::select! {
            () = stop.cancelled() => return,
            () = tokio::time::sleep(POLL_INTERVAL) => {}
        }
    }
}

pub(crate) fn spawn(db: PgPool, stop: CancellationToken) -> JoinSet<()> {
    let mut tasks = JoinSet::new();
    match OmniRouteCoreClient::from_env() {
        Ok(Some(client))
            if client
                .authenticated_request(Method::POST, SNAPSHOT_PATH)
                .is_some() =>
        {
            tasks.spawn(run(db, client, stop));
        }
        Ok(Some(_)) | Err(_) => tracing::warn!("owner supply sync Core client is not configured"),
        Ok(None) => {}
    }
    tasks
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::service::inference_keys::OmniRouteCoreConfig;
    use serde_json::json;
    use wiremock::{Mock, MockServer, ResponseTemplate, matchers};

    #[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
    async fn captures_committed_policy_and_retries_the_same_snapshot(db: PgPool) {
        let account = Uuid::now_v7();
        let pool = "pool_claude_max";
        sqlx::query("INSERT INTO accounts(id,status,activated_at) VALUES ($1,'active',now())")
            .bind(account)
            .execute(&db)
            .await
            .unwrap();

        let mut tx = db.begin().await.unwrap();
        sqlx::query("INSERT INTO owner_account_pool_allocations(account_id,pool_id,mode) VALUES ($1,$2,'inherit_preset')")
            .bind(account)
            .bind(pool)
            .execute(&mut *tx)
            .await
            .unwrap();
        assert!(claim(&db).await.unwrap().is_none());
        tx.rollback().await.unwrap();
        assert!(claim(&db).await.unwrap().is_none());

        let boost = Uuid::now_v7();
        sqlx::query("INSERT INTO owner_account_quota_boosts (boost_id,account_id,pool_id,extra_amount,expires_at,command_id,reason) VALUES ($1,$2,$3,5,now()+interval '1 hour',$1,'private owner reason')")
            .bind(boost)
            .bind(account)
            .bind(pool)
            .execute(&db)
            .await
            .unwrap();
        let first = claim(&db).await.unwrap().unwrap();
        assert!(claim(&db).await.unwrap().is_none());
        assert_eq!(first.payload["mode"], "blocked");
        assert_eq!(first.payload["allowFreeFallback"], false);
        assert_eq!(first.payload["boosts"][0]["boostId"], json!(boost));
        assert_eq!(
            first.payload["boosts"][0]["extraAmount"].as_f64(),
            Some(5.0)
        );
        assert!(first.payload["boosts"][0].get("reason").is_none());

        finish(&db, &first, false).await.unwrap();
        assert!(claim(&db).await.unwrap().is_none());
        sqlx::query("UPDATE owner_supply_allocation_outbox SET next_attempt_at=now()")
            .execute(&db)
            .await
            .unwrap();
        let retry = claim(&db).await.unwrap().unwrap();
        assert_eq!(first.payload, retry.payload);
        assert_eq!(first.version, retry.version);
        assert_ne!(first.lease, retry.lease);

        sqlx::query("INSERT INTO owner_pool_allocation_presets(tier,pool_id,limit_amount) VALUES ('rox_pilot',$1,40)")
            .bind(pool)
            .execute(&db)
            .await
            .unwrap();
        finish(&db, &retry, true).await.unwrap();
        let updated = claim(&db).await.unwrap().unwrap();
        assert!(updated.version > retry.version);
        assert_eq!(updated.payload["mode"], "pooled_cap");
        assert_eq!(updated.payload["limitAmount"].as_f64(), Some(40.0));
        finish(&db, &updated, true).await.unwrap();
        assert!(claim(&db).await.unwrap().is_none());

        sqlx::query("UPDATE accounts SET plan_tier='premium' WHERE id=$1")
            .bind(account)
            .execute(&db)
            .await
            .unwrap();
        sqlx::query("UPDATE owner_supply_allocation_outbox SET refresh_at=now()")
            .execute(&db)
            .await
            .unwrap();
        refresh_entitlements(&db).await.unwrap();
        let revoked = claim(&db).await.unwrap().unwrap();
        assert!(revoked.version > updated.version);
        assert_eq!(revoked.payload["mode"], "blocked");
        assert_eq!(revoked.payload["limitAmount"], 0);
    }

    #[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
    async fn queues_accounts_that_join_a_preset_tier_later(db: PgPool) {
        let pool = "pool_claude_max";
        sqlx::query("INSERT INTO owner_pool_allocation_presets(tier,pool_id,limit_amount) VALUES ('premium',$1,40)")
            .bind(pool)
            .execute(&db)
            .await
            .unwrap();
        let account = Uuid::now_v7();
        sqlx::query("INSERT INTO accounts(id,status,activated_at) VALUES ($1,'active',now())")
            .bind(account)
            .execute(&db)
            .await
            .unwrap();
        PresetSweep::new(Instant::now()).step(&db).await.unwrap();
        assert!(claim(&db).await.unwrap().is_none());

        sqlx::query("UPDATE accounts SET plan_tier='premium' WHERE id=$1")
            .bind(account)
            .execute(&db)
            .await
            .unwrap();
        PresetSweep::new(Instant::now()).step(&db).await.unwrap();
        let joined = claim(&db).await.unwrap().unwrap();
        assert_eq!(
            (joined.account_id, joined.pool_id.as_str()),
            (account, pool)
        );
        assert_eq!(joined.payload["mode"], "pooled_cap");
        assert_eq!(joined.payload["limitAmount"].as_f64(), Some(40.0));
        finish(&db, &joined, true).await.unwrap();

        PresetSweep::new(Instant::now()).step(&db).await.unwrap();
        assert!(claim(&db).await.unwrap().is_none());
    }

    #[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
    async fn sweeps_every_page_and_waits_for_the_backlog(db: PgPool) {
        sqlx::query("INSERT INTO owner_pool_allocation_presets(tier,pool_id,limit_amount) VALUES ('premium','pool_claude_max',40)")
            .execute(&db)
            .await
            .unwrap();
        let total = PRESET_SWEEP_ACCOUNTS + 1;
        sqlx::query("INSERT INTO accounts(id,status,activated_at,plan_tier) SELECT gen_random_uuid(),'active',now(),'premium' FROM generate_series(1,$1)")
            .bind(total)
            .execute(&db)
            .await
            .unwrap();
        let queued = async || {
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM owner_supply_allocation_outbox")
                .fetch_one(&db)
                .await
                .unwrap()
        };

        let mut sweep = PresetSweep::new(Instant::now());
        sweep.step(&db).await.unwrap();
        assert_eq!(queued().await, PRESET_SWEEP_ACCOUNTS);
        sweep.step(&db).await.unwrap();
        assert_eq!(queued().await, PRESET_SWEEP_ACCOUNTS);

        sqlx::query("UPDATE owner_supply_allocation_outbox SET next_attempt_at=NULL")
            .execute(&db)
            .await
            .unwrap();
        sweep.step(&db).await.unwrap();
        assert_eq!(queued().await, total);
        assert_eq!(sweep.after, Uuid::nil());
        assert!(sweep.next_at > Instant::now());
    }

    #[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
    async fn projects_dollar_limits_and_boosts_in_core_microunits(db: PgPool) {
        let account = Uuid::now_v7();
        sqlx::query("INSERT INTO accounts(id,status,activated_at) VALUES ($1,'active',now())")
            .bind(account)
            .execute(&db)
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO owner_account_pool_allocations(account_id,pool_id,mode,limit_amount)
             VALUES ($1,'pool_paid_api','pooled_cap',1.25)",
        )
        .bind(account)
        .execute(&db)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO owner_account_quota_boosts(account_id,pool_id,extra_amount,expires_at,command_id)
             VALUES ($1,'pool_paid_api',0.005,now()+interval '1 hour',$1)",
        )
        .bind(account)
        .execute(&db)
        .await
        .unwrap();
        let claimed = claim(&db).await.unwrap().unwrap();
        assert_eq!(claimed.payload["limitAmount"], 1_250_000);
        assert_eq!(claimed.payload["boosts"][0]["extraAmount"], 5_000);
    }

    #[tokio::test]
    async fn requires_an_authenticated_valid_terminal_acknowledgment() {
        let core = MockServer::start().await;
        let client =
            OmniRouteCoreClient::new(OmniRouteCoreConfig::new(core.uri(), "management")).unwrap();
        let snapshot = json!({"accountId":Uuid::nil(),"poolId":"test","version":1});

        for (reply, expected) in [
            (
                ResponseTemplate::new(200).set_body_json(json!({"status":"unchanged"})),
                true,
            ),
            (
                ResponseTemplate::new(200).set_body_json(json!({"status":"stale"})),
                true,
            ),
            (
                ResponseTemplate::new(200).set_body_json(json!({"status":"applied"})),
                true,
            ),
            (
                ResponseTemplate::new(200).set_body_json(json!({"status":"queued"})),
                false,
            ),
            (
                ResponseTemplate::new(200).set_body_string("not json"),
                false,
            ),
            (
                ResponseTemplate::new(409).set_body_json(json!({"status":"applied"})),
                false,
            ),
            (
                ResponseTemplate::new(307)
                    .insert_header("location", format!("{}/do-not-follow", core.uri())),
                false,
            ),
        ] {
            Mock::given(matchers::method("POST"))
                .and(matchers::path(SNAPSHOT_PATH))
                .and(matchers::header("authorization", "Bearer management"))
                .and(matchers::body_json(snapshot.clone()))
                .respond_with(reply)
                .expect(1)
                .mount(&core)
                .await;
            assert_eq!(deliver(&client, &snapshot).await.is_ok(), expected);
            core.verify().await;
            assert_eq!(core.received_requests().await.unwrap().len(), 1);
            core.reset().await;
        }
    }
}
