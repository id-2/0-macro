//! Owner supply pools: API keys with hard caps (OpenAI, Anthropic, Gemini),
//! subscription accounts (Google AI Ultra, ChatGPT Pro $200, Claude Max, OpenCode Go)
//! in pooled overcommit mode, and a dedicated free-model fallback pool (`pool_free_models`).
//!
//! Security invariant: plaintext API keys or OAuth tokens are never stored in
//! `owner_upstream_sources` or returned by read endpoints; only a masked `secret_hint`
//! and a SHA-256 digest live in Postgres.

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::{PgConnection, Row};
use uuid::Uuid;

use super::owner_change::{Change, ChangeError};

pub const FREE_FALLBACK_POOL_ID: &str = "pool_free_models";

const ALLOWED_PROVIDERS: &[&str] = &[
    "openai_api",
    "anthropic_api",
    "gemini_api",
    "google_ultra",
    "chatgpt_pro_200",
    "claude_max",
    "opencode_go",
    "openrouter_free",
    "gemini_free",
    "custom_openai",
];

const ALLOWED_SOURCE_KINDS: &[&str] = &["api_key", "subscription", "free_upstream"];
const ALLOWED_STATUSES: &[&str] = &[
    "healthy",
    "degraded",
    "cooldown",
    "exhausted",
    "auth_expired",
    "paused",
];
const ALLOWED_POOL_ROLES: &[&str] = &["primary", "fallback_free"];
const ALLOWED_POOL_UNITS: &[&str] = &["ru", "usd", "rpm"];
const ALLOWED_WINDOW_KINDS: &[&str] = &["5h", "24h", "7d", "30d", "unlimited"];
const ALLOWED_ROUTING_STRATEGIES: &[&str] =
    &["least_used", "fill_first", "priority_order", "round_robin"];

// ---------------------------------------------------------------------------
// Pure domain math (unit-tested without database)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PoolCapacitySummary {
    pub raw_cap: f64,
    pub effective_cap: f64,
    pub used: f64,
    pub remaining: f64,
    pub allocated: f64,
    pub overcommit_pct: u32,
    pub overcommit_state: &'static str,
}

/// Computes effective pool capacity after subtracting the owner safety buffer,
/// remaining live capacity, and overcommit ratio relative to allocated user caps.
pub fn compute_pool_capacity(
    raw_cap: f64,
    safe_buffer_pct: i32,
    used: f64,
    allocated: f64,
    target_overcommit_pct: i32,
) -> PoolCapacitySummary {
    let raw = raw_cap.max(0.0);
    let buffer = safe_buffer_pct.clamp(0, 50) as f64 / 100.0;
    let effective = round2(raw * (1.0 - buffer));
    let used_clean = round2(used.max(0.0));
    let remaining = round2((effective - used_clean).max(0.0));
    let alloc_clean = round2(allocated.max(0.0));
    let overcommit_pct = if effective > 0.0 {
        ((alloc_clean / effective) * 100.0).round() as u32
    } else if alloc_clean > 0.0 {
        999
    } else {
        0
    };
    let target = target_overcommit_pct.max(100) as u32;
    let overcommit_state = if overcommit_pct <= 100 {
        "guaranteed"
    } else if overcommit_pct <= target {
        "pooled_ok"
    } else {
        "over_target"
    };
    PoolCapacitySummary {
        raw_cap: round2(raw),
        effective_cap: effective,
        used: used_clean,
        remaining,
        allocated: alloc_clean,
        overcommit_pct,
        overcommit_state,
    }
}

/// Masks a raw API key or OAuth reference into a display-safe hint.
/// Plaintext secrets must never be persisted in Postgres or returned to the UI.
pub fn mask_secret_hint(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return "unset".to_owned();
    }
    if trimmed.starts_with("oauth:") || trimmed.starts_with("free:") {
        return trimmed.chars().take(24).collect();
    }
    let chars: Vec<char> = trimmed.chars().collect();
    if chars.len() <= 10 {
        return "***".to_owned();
    }
    let prefix: String = chars.iter().take(6).collect();
    let suffix: String = chars.iter().skip(chars.len() - 4).collect();
    format!("{prefix}...{suffix}")
}

pub fn sha256_hex(raw: &str) -> String {
    let digest = Sha256::digest(raw.as_bytes());
    let mut out = String::with_capacity(digest.len() * 2);
    for byte in digest {
        use std::fmt::Write;
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}

pub fn deterministic_target_uuid(namespace: &str, key: &str) -> Uuid {
    let mut hasher = Sha256::new();
    hasher.update(namespace.as_bytes());
    hasher.update(b":");
    hasher.update(key.as_bytes());
    let digest = hasher.finalize();
    let mut bytes = [0u8; 16];
    bytes.copy_from_slice(&digest[..16]);
    Uuid::from_bytes(bytes)
}

#[derive(Debug, Clone)]
pub struct AdmissionInput {
    pub user_ai_paused: bool,
    pub user_limit: f64,
    pub user_active_boost: f64,
    pub user_used: f64,
    pub pool_remaining: f64,
    pub pool_has_healthy_source: bool,
    pub requested_amount: f64,
    pub fallback_to_free_enabled: bool,
    pub free_pool_has_active_model: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum AdmissionDecision {
    AllowPrimary,
    FallbackFree { reason: &'static str },
    Deny { reason: &'static str },
}

/// Dual-barrier admission check: enforces BOTH the user's window allocation (+ boosts)
/// AND the upstream pool's remaining hard cap, falling back to `pool_free_models`
/// when configured rather than over-spending or failing closed on window exhaustion.
pub fn evaluate_admission(input: &AdmissionInput) -> AdmissionDecision {
    if input.user_ai_paused {
        return AdmissionDecision::Deny {
            reason: "user_ai_paused",
        };
    }
    let need = input.requested_amount.max(0.0);
    let user_rem = (input.user_limit + input.user_active_boost - input.user_used).max(0.0);
    let fallback_reason = if user_rem + f64::EPSILON < need {
        Some("user_window_exhausted")
    } else if !input.pool_has_healthy_source {
        Some("upstream_cooldown")
    } else if input.pool_remaining + f64::EPSILON < need {
        Some("pool_exhausted")
    } else {
        None
    };

    match fallback_reason {
        None => AdmissionDecision::AllowPrimary,
        Some(reason) if input.fallback_to_free_enabled && input.free_pool_has_active_model => {
            AdmissionDecision::FallbackFree { reason }
        }
        Some(reason) => AdmissionDecision::Deny { reason },
    }
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

// ---------------------------------------------------------------------------
// Read projections (`POST /owner/read` with `domain: "supply"`)
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SupplyQuery {
    #[serde(default)]
    view: Option<String>,
    #[serde(default)]
    pool_id: Option<String>,
}

pub(crate) async fn read(conn: &mut PgConnection, query: Value) -> Result<Value, ChangeError> {
    let q = SupplyQuery::deserialize(query).map_err(|_| ChangeError::Invalid)?;
    let view = q.view.as_deref().unwrap_or("dashboard");
    match view {
        "dashboard" | "pools" => read_pools_and_sources(conn, q.pool_id.as_deref()).await,
        "sources" => read_sources_flat(conn, q.pool_id.as_deref()).await,
        _ => Err(ChangeError::Invalid),
    }
}

async fn read_pools_and_sources(
    conn: &mut PgConnection,
    pool_filter: Option<&str>,
) -> Result<Value, ChangeError> {
    let pool_rows = sqlx::query(
        "SELECT pool_id, name, pool_role, pool_kind, unit, window_kind, routing_strategy,
                target_overcommit_pct, safe_buffer_pct, fallback_pool_id,
                fallback_on_user_quota, fallback_on_pool_exhausted, fallback_on_429,
                soft_rpm_per_user, enabled, updated_at
         FROM owner_capacity_pools
         WHERE ($1::text IS NULL OR pool_id = $1)
         ORDER BY CASE WHEN pool_role = 'fallback_free' THEN 1 ELSE 0 END, pool_id ASC",
    )
    .bind(pool_filter)
    .fetch_all(&mut *conn)
    .await
    .map_err(ChangeError::Database)?;

    let source_rows = sqlx::query(
        "SELECT source_id, pool_id, provider, source_kind, display_name, secret_hint,
                models_json, hard_cap_amount, observed_cap_amount, used_in_window,
                hard_cap_rpm, max_concurrency, priority, status, cooldown_until,
                last_429_at, window_reset_at, updated_at
         FROM owner_upstream_sources
         WHERE ($1::text IS NULL OR pool_id = $1)
         ORDER BY priority ASC, created_at ASC",
    )
    .bind(pool_filter)
    .fetch_all(&mut *conn)
    .await
    .map_err(ChangeError::Database)?;

    let alloc_rows = sqlx::query(
        "SELECT pool_id,
                COALESCE(SUM(limit_amount), 0)::double precision AS total_allocated,
                COALESCE(SUM(fallback_requests_24h), 0)::bigint AS fallback_24h,
                COUNT(*)::bigint AS assigned_accounts
         FROM owner_account_pool_allocations
         WHERE mode <> 'blocked'
         GROUP BY pool_id",
    )
    .fetch_all(&mut *conn)
    .await
    .map_err(ChangeError::Database)?;

    let mut alloc_map = std::collections::HashMap::<String, (f64, i64, i64)>::new();
    for row in alloc_rows {
        let pid: String = row.try_get("pool_id").map_err(ChangeError::Database)?;
        let total: f64 = row
            .try_get("total_allocated")
            .map_err(ChangeError::Database)?;
        let fb: i64 = row.try_get("fallback_24h").map_err(ChangeError::Database)?;
        let cnt: i64 = row
            .try_get("assigned_accounts")
            .map_err(ChangeError::Database)?;
        alloc_map.insert(pid, (total, fb, cnt));
    }

    let mut pools_out = Vec::with_capacity(pool_rows.len());
    let mut total_fallback_24h: i64 = 0;

    for prow in pool_rows {
        let pool_id: String = prow.try_get("pool_id").map_err(ChangeError::Database)?;
        let pool_role: String = prow.try_get("pool_role").map_err(ChangeError::Database)?;
        let target_overcommit_pct: i32 = prow
            .try_get("target_overcommit_pct")
            .map_err(ChangeError::Database)?;
        let safe_buffer_pct: i32 = prow
            .try_get("safe_buffer_pct")
            .map_err(ChangeError::Database)?;

        let mut sources_json = Vec::new();
        let mut raw_cap = 0.0_f64;
        let mut used_sum = 0.0_f64;
        let mut healthy_count = 0_u32;

        for srow in &source_rows {
            let spid: String = srow.try_get("pool_id").map_err(ChangeError::Database)?;
            if spid != pool_id {
                continue;
            }
            let status: String = srow.try_get("status").map_err(ChangeError::Database)?;
            let hard_cap: f64 = srow
                .try_get("hard_cap_amount")
                .map_err(ChangeError::Database)?;
            let observed_cap: Option<f64> = srow
                .try_get("observed_cap_amount")
                .map_err(ChangeError::Database)?;
            let used: f64 = srow
                .try_get("used_in_window")
                .map_err(ChangeError::Database)?;

            if status != "paused" {
                raw_cap += observed_cap.unwrap_or(hard_cap);
            }
            if status == "healthy" {
                healthy_count += 1;
            }
            used_sum += used;

            sources_json.push(json!({
                "source_id": srow.try_get::<Uuid, _>("source_id").map_err(ChangeError::Database)?,
                "pool_id": spid,
                "provider": srow.try_get::<String, _>("provider").map_err(ChangeError::Database)?,
                "source_kind": srow.try_get::<String, _>("source_kind").map_err(ChangeError::Database)?,
                "display_name": srow.try_get::<String, _>("display_name").map_err(ChangeError::Database)?,
                "secret_hint": srow.try_get::<String, _>("secret_hint").map_err(ChangeError::Database)?,
                "models": srow.try_get::<Value, _>("models_json").map_err(ChangeError::Database)?,
                "hard_cap_amount": hard_cap,
                "observed_cap_amount": observed_cap,
                "used_in_window": used,
                "hard_cap_rpm": srow.try_get::<Option<i32>, _>("hard_cap_rpm").map_err(ChangeError::Database)?,
                "max_concurrency": srow.try_get::<i32, _>("max_concurrency").map_err(ChangeError::Database)?,
                "priority": srow.try_get::<i32, _>("priority").map_err(ChangeError::Database)?,
                "status": status,
                "cooldown_until": srow.try_get::<Option<DateTime<Utc>>, _>("cooldown_until").map_err(ChangeError::Database)?,
                "last_429_at": srow.try_get::<Option<DateTime<Utc>>, _>("last_429_at").map_err(ChangeError::Database)?,
                "window_reset_at": srow.try_get::<Option<DateTime<Utc>>, _>("window_reset_at").map_err(ChangeError::Database)?,
            }));
        }

        let (allocated, fb_24h, assigned_accounts) =
            alloc_map.get(&pool_id).copied().unwrap_or((0.0, 0, 0));
        total_fallback_24h += fb_24h;

        let capacity = compute_pool_capacity(
            raw_cap,
            safe_buffer_pct,
            used_sum,
            allocated,
            target_overcommit_pct,
        );

        pools_out.push(json!({
            "pool_id": pool_id,
            "name": prow.try_get::<String, _>("name").map_err(ChangeError::Database)?,
            "pool_role": pool_role,
            "pool_kind": prow.try_get::<String, _>("pool_kind").map_err(ChangeError::Database)?,
            "unit": prow.try_get::<String, _>("unit").map_err(ChangeError::Database)?,
            "window_kind": prow.try_get::<String, _>("window_kind").map_err(ChangeError::Database)?,
            "routing_strategy": prow.try_get::<String, _>("routing_strategy").map_err(ChangeError::Database)?,
            "target_overcommit_pct": target_overcommit_pct,
            "safe_buffer_pct": safe_buffer_pct,
            "fallback_pool_id": prow.try_get::<Option<String>, _>("fallback_pool_id").map_err(ChangeError::Database)?,
            "fallback_on_user_quota": prow.try_get::<bool, _>("fallback_on_user_quota").map_err(ChangeError::Database)?,
            "fallback_on_pool_exhausted": prow.try_get::<bool, _>("fallback_on_pool_exhausted").map_err(ChangeError::Database)?,
            "fallback_on_429": prow.try_get::<bool, _>("fallback_on_429").map_err(ChangeError::Database)?,
            "soft_rpm_per_user": prow.try_get::<Option<i32>, _>("soft_rpm_per_user").map_err(ChangeError::Database)?,
            "enabled": prow.try_get::<bool, _>("enabled").map_err(ChangeError::Database)?,
            "healthy_sources": healthy_count,
            "assigned_accounts": assigned_accounts,
            "fallback_requests_24h": fb_24h,
            "capacity": capacity,
            "sources": sources_json,
        }));
    }

    Ok(json!({
        "pools": pools_out,
        "total_fallback_requests_24h": total_fallback_24h,
        "free_fallback_pool_id": FREE_FALLBACK_POOL_ID,
        "generated_at": Utc::now(),
    }))
}

async fn read_sources_flat(
    conn: &mut PgConnection,
    pool_filter: Option<&str>,
) -> Result<Value, ChangeError> {
    let data = read_pools_and_sources(conn, pool_filter).await?;
    let mut items = Vec::new();
    if let Some(pools) = data.get("pools").and_then(Value::as_array) {
        for pool in pools {
            if let Some(sources) = pool.get("sources").and_then(Value::as_array) {
                items.extend(sources.iter().cloned());
            }
        }
    }
    Ok(json!({ "items": items, "generated_at": Utc::now() }))
}

// ---------------------------------------------------------------------------
// Mutations (`POST /owner/commands/preview` & `/execute`, `domain: "supply"`)
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
enum SupplyCommand {
    UpsertSource {
        #[serde(default)]
        source_id: Option<Uuid>,
        pool_id: String,
        provider: String,
        source_kind: String,
        display_name: String,
        /// Optional raw API key or OAuth label; immediately masked and hashed.
        #[serde(default)]
        secret_input: Option<String>,
        #[serde(default)]
        models: Vec<String>,
        hard_cap_amount: f64,
        #[serde(default)]
        hard_cap_rpm: Option<i32>,
        #[serde(default = "default_concurrency")]
        max_concurrency: i32,
        #[serde(default = "default_priority")]
        priority: i32,
    },
    SetSourceStatus {
        source_id: Uuid,
        status: String,
        #[serde(default)]
        cooldown_minutes: Option<i64>,
        #[serde(default)]
        observed_cap_amount: Option<f64>,
    },
    DeleteSource {
        source_id: Uuid,
    },
    UpsertPool {
        pool_id: String,
        name: String,
        pool_role: String,
        pool_kind: String,
        unit: String,
        window_kind: String,
        #[serde(default = "default_strategy")]
        routing_strategy: String,
        #[serde(default = "default_overcommit")]
        target_overcommit_pct: i32,
        #[serde(default = "default_buffer")]
        safe_buffer_pct: i32,
        #[serde(default)]
        fallback_pool_id: Option<String>,
        #[serde(default = "default_true")]
        fallback_on_user_quota: bool,
        #[serde(default = "default_true")]
        fallback_on_pool_exhausted: bool,
        #[serde(default = "default_true")]
        fallback_on_429: bool,
        #[serde(default)]
        soft_rpm_per_user: Option<i32>,
        #[serde(default = "default_true")]
        enabled: bool,
    },
}

fn default_concurrency() -> i32 {
    2
}
fn default_priority() -> i32 {
    100
}
fn default_strategy() -> String {
    "least_used".to_owned()
}
fn default_overcommit() -> i32 {
    140
}
fn default_buffer() -> i32 {
    10
}
fn default_true() -> bool {
    true
}

pub(crate) enum Prepared {
    UpsertSource {
        source_id: Uuid,
        pool_id: String,
        provider: String,
        source_kind: String,
        display_name: String,
        secret_hint: String,
        secret_digest: Option<String>,
        models: Value,
        hard_cap_amount: f64,
        hard_cap_rpm: Option<i32>,
        max_concurrency: i32,
        priority: i32,
    },
    SetSourceStatus {
        source_id: Uuid,
        status: String,
        cooldown_until: Option<DateTime<Utc>>,
        last_429_at: Option<DateTime<Utc>>,
        observed_cap_amount: Option<f64>,
    },
    DeleteSource {
        source_id: Uuid,
    },
    UpsertPool {
        pool_id: String,
        name: String,
        pool_role: String,
        pool_kind: String,
        unit: String,
        window_kind: String,
        routing_strategy: String,
        target_overcommit_pct: i32,
        safe_buffer_pct: i32,
        fallback_pool_id: Option<String>,
        fallback_on_user_quota: bool,
        fallback_on_pool_exhausted: bool,
        fallback_on_429: bool,
        soft_rpm_per_user: Option<i32>,
        enabled: bool,
    },
}

pub(crate) async fn prepare(
    conn: &mut PgConnection,
    input: &Value,
) -> Result<(Change, Prepared), ChangeError> {
    let cmd = SupplyCommand::deserialize(input).map_err(|_| ChangeError::Invalid)?;
    match cmd {
        SupplyCommand::UpsertSource {
            source_id,
            pool_id,
            provider,
            source_kind,
            display_name,
            secret_input,
            models,
            hard_cap_amount,
            hard_cap_rpm,
            max_concurrency,
            priority,
        } => {
            let pool_id = pool_id.trim().to_owned();
            let display_name = display_name.trim().to_owned();
            if pool_id.is_empty()
                || display_name.is_empty()
                || !ALLOWED_PROVIDERS.contains(&provider.as_str())
                || !ALLOWED_SOURCE_KINDS.contains(&source_kind.as_str())
                || !hard_cap_amount.is_finite()
                || hard_cap_amount < 0.0
                || !(1..=200).contains(&max_concurrency)
                || hard_cap_rpm.is_some_and(|r| r <= 0)
            {
                return Err(ChangeError::Invalid);
            }

            let pool_exists: bool = sqlx::query(
                "SELECT EXISTS(SELECT 1 FROM owner_capacity_pools WHERE pool_id = $1) AS present",
            )
            .bind(&pool_id)
            .fetch_one(&mut *conn)
            .await
            .map_err(ChangeError::Database)?
            .try_get("present")
            .map_err(ChangeError::Database)?;
            if !pool_exists {
                return Err(ChangeError::Missing);
            }

            let resolved_id = source_id.unwrap_or_else(|| {
                deterministic_target_uuid("owner_source", &format!("{pool_id}:{display_name}"))
            });
            let existing = sqlx::query(
                "SELECT display_name, secret_hint, hard_cap_amount, max_concurrency, status
                 FROM owner_upstream_sources WHERE source_id = $1 FOR UPDATE",
            )
            .bind(resolved_id)
            .fetch_optional(&mut *conn)
            .await
            .map_err(ChangeError::Database)?;

            let (secret_hint, secret_digest) = match secret_input
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                Some(raw) => (mask_secret_hint(raw), Some(sha256_hex(raw))),
                None => match &existing {
                    Some(row) => (
                        row.try_get::<String, _>("secret_hint")
                            .map_err(ChangeError::Database)?,
                        None,
                    ),
                    None => (format!("oauth:{provider}"), None),
                },
            };

            let before = match existing {
                Some(row) => json!({
                    "source_id": resolved_id,
                    "display_name": row.try_get::<String, _>("display_name").map_err(ChangeError::Database)?,
                    "secret_hint": row.try_get::<String, _>("secret_hint").map_err(ChangeError::Database)?,
                    "hard_cap_amount": row.try_get::<f64, _>("hard_cap_amount").map_err(ChangeError::Database)?,
                    "max_concurrency": row.try_get::<i32, _>("max_concurrency").map_err(ChangeError::Database)?,
                    "status": row.try_get::<String, _>("status").map_err(ChangeError::Database)?,
                }),
                None => json!(null),
            };
            let models_val = json!(models);
            let after = json!({
                "source_id": resolved_id,
                "pool_id": pool_id,
                "provider": provider,
                "source_kind": source_kind,
                "display_name": display_name,
                "secret_hint": secret_hint,
                "hard_cap_amount": hard_cap_amount,
                "hard_cap_rpm": hard_cap_rpm,
                "max_concurrency": max_concurrency,
                "priority": priority,
                "models": models_val,
            });
            Ok((
                Change {
                    target: resolved_id,
                    before,
                    after,
                },
                Prepared::UpsertSource {
                    source_id: resolved_id,
                    pool_id,
                    provider,
                    source_kind,
                    display_name,
                    secret_hint,
                    secret_digest,
                    models: models_val,
                    hard_cap_amount,
                    hard_cap_rpm,
                    max_concurrency,
                    priority,
                },
            ))
        }
        SupplyCommand::SetSourceStatus {
            source_id,
            status,
            cooldown_minutes,
            observed_cap_amount,
        } => {
            if source_id.is_nil()
                || !ALLOWED_STATUSES.contains(&status.as_str())
                || observed_cap_amount.is_some_and(|c| !c.is_finite() || c < 0.0)
                || cooldown_minutes.is_some_and(|m| !(0..=10_080).contains(&m))
            {
                return Err(ChangeError::Invalid);
            }
            let row = sqlx::query(
                "SELECT display_name, status, hard_cap_amount, observed_cap_amount, cooldown_until
                 FROM owner_upstream_sources WHERE source_id = $1 FOR UPDATE",
            )
            .bind(source_id)
            .fetch_optional(&mut *conn)
            .await
            .map_err(ChangeError::Database)?
            .ok_or(ChangeError::Missing)?;

            let now = Utc::now();
            let cooldown_until = if status == "cooldown" {
                Some(now + Duration::minutes(cooldown_minutes.unwrap_or(45).max(1)))
            } else {
                None
            };
            let last_429_at = if status == "cooldown" {
                Some(now)
            } else {
                None
            };
            let before = json!({
                "source_id": source_id,
                "display_name": row.try_get::<String, _>("display_name").map_err(ChangeError::Database)?,
                "status": row.try_get::<String, _>("status").map_err(ChangeError::Database)?,
                "observed_cap_amount": row.try_get::<Option<f64>, _>("observed_cap_amount").map_err(ChangeError::Database)?,
                "cooldown_until": row.try_get::<Option<DateTime<Utc>>, _>("cooldown_until").map_err(ChangeError::Database)?,
            });
            let after = json!({
                "source_id": source_id,
                "status": status,
                "observed_cap_amount": observed_cap_amount,
                "cooldown_until": cooldown_until,
            });
            Ok((
                Change {
                    target: source_id,
                    before,
                    after,
                },
                Prepared::SetSourceStatus {
                    source_id,
                    status,
                    cooldown_until,
                    last_429_at,
                    observed_cap_amount,
                },
            ))
        }
        SupplyCommand::DeleteSource { source_id } => {
            if source_id.is_nil() {
                return Err(ChangeError::Invalid);
            }
            let row = sqlx::query(
                "SELECT pool_id, display_name, secret_hint, hard_cap_amount
                 FROM owner_upstream_sources WHERE source_id = $1 FOR UPDATE",
            )
            .bind(source_id)
            .fetch_optional(&mut *conn)
            .await
            .map_err(ChangeError::Database)?
            .ok_or(ChangeError::Missing)?;
            let before = json!({
                "source_id": source_id,
                "pool_id": row.try_get::<String, _>("pool_id").map_err(ChangeError::Database)?,
                "display_name": row.try_get::<String, _>("display_name").map_err(ChangeError::Database)?,
                "secret_hint": row.try_get::<String, _>("secret_hint").map_err(ChangeError::Database)?,
                "hard_cap_amount": row.try_get::<f64, _>("hard_cap_amount").map_err(ChangeError::Database)?,
            });
            Ok((
                Change {
                    target: source_id,
                    before,
                    after: json!({"deleted": true, "source_id": source_id}),
                },
                Prepared::DeleteSource { source_id },
            ))
        }
        SupplyCommand::UpsertPool {
            pool_id,
            name,
            pool_role,
            pool_kind,
            unit,
            window_kind,
            routing_strategy,
            target_overcommit_pct,
            safe_buffer_pct,
            fallback_pool_id,
            fallback_on_user_quota,
            fallback_on_pool_exhausted,
            fallback_on_429,
            soft_rpm_per_user,
            enabled,
        } => {
            let pool_id = pool_id.trim().to_owned();
            let name = name.trim().to_owned();
            if pool_id.is_empty()
                || name.is_empty()
                || !ALLOWED_POOL_ROLES.contains(&pool_role.as_str())
                || !ALLOWED_SOURCE_KINDS.contains(&pool_kind.as_str())
                || !ALLOWED_POOL_UNITS.contains(&unit.as_str())
                || !ALLOWED_WINDOW_KINDS.contains(&window_kind.as_str())
                || !ALLOWED_ROUTING_STRATEGIES.contains(&routing_strategy.as_str())
                || !(100..=500).contains(&target_overcommit_pct)
                || !(0..=50).contains(&safe_buffer_pct)
                || soft_rpm_per_user.is_some_and(|r| r <= 0)
            {
                return Err(ChangeError::Invalid);
            }
            if let Some(ref fb) = fallback_pool_id
                && fb == &pool_id
            {
                return Err(ChangeError::Invalid);
            }
            let existing = sqlx::query(
                "SELECT name, target_overcommit_pct, safe_buffer_pct, fallback_pool_id, enabled
                 FROM owner_capacity_pools WHERE pool_id = $1 FOR UPDATE",
            )
            .bind(&pool_id)
            .fetch_optional(&mut *conn)
            .await
            .map_err(ChangeError::Database)?;
            let target = deterministic_target_uuid("owner_pool", &pool_id);
            let before = match existing {
                Some(row) => json!({
                    "pool_id": pool_id,
                    "name": row.try_get::<String, _>("name").map_err(ChangeError::Database)?,
                    "target_overcommit_pct": row.try_get::<i32, _>("target_overcommit_pct").map_err(ChangeError::Database)?,
                    "safe_buffer_pct": row.try_get::<i32, _>("safe_buffer_pct").map_err(ChangeError::Database)?,
                    "fallback_pool_id": row.try_get::<Option<String>, _>("fallback_pool_id").map_err(ChangeError::Database)?,
                    "enabled": row.try_get::<bool, _>("enabled").map_err(ChangeError::Database)?,
                }),
                None => json!(null),
            };
            let after = json!({
                "pool_id": pool_id,
                "name": name,
                "pool_role": pool_role,
                "pool_kind": pool_kind,
                "unit": unit,
                "window_kind": window_kind,
                "routing_strategy": routing_strategy,
                "target_overcommit_pct": target_overcommit_pct,
                "safe_buffer_pct": safe_buffer_pct,
                "fallback_pool_id": fallback_pool_id,
                "fallback_on_user_quota": fallback_on_user_quota,
                "fallback_on_pool_exhausted": fallback_on_pool_exhausted,
                "fallback_on_429": fallback_on_429,
                "soft_rpm_per_user": soft_rpm_per_user,
                "enabled": enabled,
            });
            Ok((
                Change {
                    target,
                    before,
                    after,
                },
                Prepared::UpsertPool {
                    pool_id,
                    name,
                    pool_role,
                    pool_kind,
                    unit,
                    window_kind,
                    routing_strategy,
                    target_overcommit_pct,
                    safe_buffer_pct,
                    fallback_pool_id,
                    fallback_on_user_quota,
                    fallback_on_pool_exhausted,
                    fallback_on_429,
                    soft_rpm_per_user,
                    enabled,
                },
            ))
        }
    }
}

impl Prepared {
    pub(crate) async fn apply(
        self,
        conn: &mut PgConnection,
        owner: Uuid,
        command_id: Uuid,
    ) -> Result<Value, ChangeError> {
        match self {
            Prepared::UpsertSource {
                source_id,
                pool_id,
                provider,
                source_kind,
                display_name,
                secret_hint,
                secret_digest,
                models,
                hard_cap_amount,
                hard_cap_rpm,
                max_concurrency,
                priority,
            } => {
                sqlx::query(
                    "INSERT INTO owner_upstream_sources (
                        source_id, pool_id, provider, source_kind, display_name,
                        secret_hint, secret_digest_sha256, models_json, hard_cap_amount,
                        hard_cap_rpm, max_concurrency, priority, updated_by_command_id, updated_at
                    ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,now())
                    ON CONFLICT (source_id) DO UPDATE SET
                        pool_id = EXCLUDED.pool_id,
                        provider = EXCLUDED.provider,
                        source_kind = EXCLUDED.source_kind,
                        display_name = EXCLUDED.display_name,
                        secret_hint = EXCLUDED.secret_hint,
                        secret_digest_sha256 = COALESCE(EXCLUDED.secret_digest_sha256, owner_upstream_sources.secret_digest_sha256),
                        models_json = EXCLUDED.models_json,
                        hard_cap_amount = EXCLUDED.hard_cap_amount,
                        hard_cap_rpm = EXCLUDED.hard_cap_rpm,
                        max_concurrency = EXCLUDED.max_concurrency,
                        priority = EXCLUDED.priority,
                        updated_by_command_id = EXCLUDED.updated_by_command_id,
                        updated_at = now()",
                )
                .bind(source_id)
                .bind(&pool_id)
                .bind(&provider)
                .bind(&source_kind)
                .bind(&display_name)
                .bind(&secret_hint)
                .bind(&secret_digest)
                .bind(&models)
                .bind(hard_cap_amount)
                .bind(hard_cap_rpm)
                .bind(max_concurrency)
                .bind(priority)
                .bind(command_id)
                .execute(&mut *conn)
                .await
                .map_err(ChangeError::Database)?;

                Ok(json!({
                    "source_id": source_id,
                    "pool_id": pool_id,
                    "display_name": display_name,
                    "secret_hint": secret_hint,
                    "hard_cap_amount": hard_cap_amount,
                    "owner_account_id": owner,
                    "command_id": command_id,
                }))
            }
            Prepared::SetSourceStatus {
                source_id,
                status,
                cooldown_until,
                last_429_at,
                observed_cap_amount,
            } => {
                sqlx::query(
                    "UPDATE owner_upstream_sources
                     SET status = $2,
                         cooldown_until = $3,
                         last_429_at = COALESCE($4, last_429_at),
                         observed_cap_amount = CASE
                             WHEN $2 = 'healthy' THEN NULL
                             ELSE COALESCE($5, observed_cap_amount)
                         END,
                         updated_by_command_id = $6,
                         updated_at = now()
                     WHERE source_id = $1",
                )
                .bind(source_id)
                .bind(&status)
                .bind(cooldown_until)
                .bind(last_429_at)
                .bind(observed_cap_amount)
                .bind(command_id)
                .execute(&mut *conn)
                .await
                .map_err(ChangeError::Database)?;

                Ok(json!({
                    "source_id": source_id,
                    "status": status,
                    "cooldown_until": cooldown_until,
                    "observed_cap_amount": observed_cap_amount,
                    "owner_account_id": owner,
                    "command_id": command_id,
                }))
            }
            Prepared::DeleteSource { source_id } => {
                sqlx::query("DELETE FROM owner_upstream_sources WHERE source_id = $1")
                    .bind(source_id)
                    .execute(&mut *conn)
                    .await
                    .map_err(ChangeError::Database)?;
                Ok(json!({
                    "deleted": true,
                    "source_id": source_id,
                    "owner_account_id": owner,
                    "command_id": command_id,
                }))
            }
            Prepared::UpsertPool {
                pool_id,
                name,
                pool_role,
                pool_kind,
                unit,
                window_kind,
                routing_strategy,
                target_overcommit_pct,
                safe_buffer_pct,
                fallback_pool_id,
                fallback_on_user_quota,
                fallback_on_pool_exhausted,
                fallback_on_429,
                soft_rpm_per_user,
                enabled,
            } => {
                sqlx::query(
                    "INSERT INTO owner_capacity_pools (
                        pool_id, name, pool_role, pool_kind, unit, window_kind,
                        routing_strategy, target_overcommit_pct, safe_buffer_pct,
                        fallback_pool_id, fallback_on_user_quota, fallback_on_pool_exhausted,
                        fallback_on_429, soft_rpm_per_user, enabled, updated_by_command_id, updated_at
                    ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,now())
                    ON CONFLICT (pool_id) DO UPDATE SET
                        name = EXCLUDED.name,
                        pool_role = EXCLUDED.pool_role,
                        pool_kind = EXCLUDED.pool_kind,
                        unit = EXCLUDED.unit,
                        window_kind = EXCLUDED.window_kind,
                        routing_strategy = EXCLUDED.routing_strategy,
                        target_overcommit_pct = EXCLUDED.target_overcommit_pct,
                        safe_buffer_pct = EXCLUDED.safe_buffer_pct,
                        fallback_pool_id = EXCLUDED.fallback_pool_id,
                        fallback_on_user_quota = EXCLUDED.fallback_on_user_quota,
                        fallback_on_pool_exhausted = EXCLUDED.fallback_on_pool_exhausted,
                        fallback_on_429 = EXCLUDED.fallback_on_429,
                        soft_rpm_per_user = EXCLUDED.soft_rpm_per_user,
                        enabled = EXCLUDED.enabled,
                        updated_by_command_id = EXCLUDED.updated_by_command_id,
                        updated_at = now()",
                )
                .bind(&pool_id)
                .bind(&name)
                .bind(&pool_role)
                .bind(&pool_kind)
                .bind(&unit)
                .bind(&window_kind)
                .bind(&routing_strategy)
                .bind(target_overcommit_pct)
                .bind(safe_buffer_pct)
                .bind(&fallback_pool_id)
                .bind(fallback_on_user_quota)
                .bind(fallback_on_pool_exhausted)
                .bind(fallback_on_429)
                .bind(soft_rpm_per_user)
                .bind(enabled)
                .bind(command_id)
                .execute(&mut *conn)
                .await
                .map_err(ChangeError::Database)?;

                Ok(json!({
                    "pool_id": pool_id,
                    "name": name,
                    "target_overcommit_pct": target_overcommit_pct,
                    "fallback_pool_id": fallback_pool_id,
                    "enabled": enabled,
                    "owner_account_id": owner,
                    "command_id": command_id,
                }))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_api_keys_without_exposing_secret() {
        assert_eq!(
            mask_secret_hint("sk-ant-api03-secret-token-9f2a"),
            "sk-ant...9f2a"
        );
        assert_eq!(mask_secret_hint("oauth:claude-max-1"), "oauth:claude-max-1");
        assert_eq!(mask_secret_hint("short"), "***");
        assert_eq!(mask_secret_hint(""), "unset");
    }

    #[test]
    fn computes_pooled_overcommit_states_accurately() {
        let guaranteed = compute_pool_capacity(100.0, 10, 20.0, 80.0, 140);
        assert_eq!(guaranteed.effective_cap, 90.0);
        assert_eq!(guaranteed.remaining, 70.0);
        assert_eq!(guaranteed.overcommit_pct, 89);
        assert_eq!(guaranteed.overcommit_state, "guaranteed");

        let pooled = compute_pool_capacity(180.0, 10, 60.0, 210.0, 140);
        assert_eq!(pooled.effective_cap, 162.0);
        assert_eq!(pooled.overcommit_pct, 130);
        assert_eq!(pooled.overcommit_state, "pooled_ok");

        let over = compute_pool_capacity(180.0, 10, 60.0, 260.0, 140);
        assert_eq!(over.overcommit_pct, 160);
        assert_eq!(over.overcommit_state, "over_target");
    }

    #[test]
    fn dual_barrier_falls_back_to_free_pool_on_user_exhaustion_or_cooldown() {
        let ok = evaluate_admission(&AdmissionInput {
            user_ai_paused: false,
            user_limit: 40.0,
            user_active_boost: 0.0,
            user_used: 10.0,
            pool_remaining: 80.0,
            pool_has_healthy_source: true,
            requested_amount: 5.0,
            fallback_to_free_enabled: true,
            free_pool_has_active_model: true,
        });
        assert_eq!(ok, AdmissionDecision::AllowPrimary);

        // User exhausted window -> free pool fallback
        let user_out = evaluate_admission(&AdmissionInput {
            user_ai_paused: false,
            user_limit: 40.0,
            user_active_boost: 0.0,
            user_used: 40.0,
            pool_remaining: 80.0,
            pool_has_healthy_source: true,
            requested_amount: 1.0,
            fallback_to_free_enabled: true,
            free_pool_has_active_model: true,
        });
        assert_eq!(
            user_out,
            AdmissionDecision::FallbackFree {
                reason: "user_window_exhausted"
            }
        );

        // Boost rescues user back to primary
        let boosted = evaluate_admission(&AdmissionInput {
            user_ai_paused: false,
            user_limit: 40.0,
            user_active_boost: 10.0,
            user_used: 40.0,
            pool_remaining: 80.0,
            pool_has_healthy_source: true,
            requested_amount: 5.0,
            fallback_to_free_enabled: true,
            free_pool_has_active_model: true,
        });
        assert_eq!(boosted, AdmissionDecision::AllowPrimary);

        // Upstream 429 cooldown -> free pool fallback even when user has remaining quota
        let cooldown = evaluate_admission(&AdmissionInput {
            user_ai_paused: false,
            user_limit: 40.0,
            user_active_boost: 0.0,
            user_used: 5.0,
            pool_remaining: 80.0,
            pool_has_healthy_source: false,
            requested_amount: 1.0,
            fallback_to_free_enabled: true,
            free_pool_has_active_model: true,
        });
        assert_eq!(
            cooldown,
            AdmissionDecision::FallbackFree {
                reason: "upstream_cooldown"
            }
        );

        // Paused AI never falls back
        let paused = evaluate_admission(&AdmissionInput {
            user_ai_paused: true,
            user_limit: 40.0,
            user_active_boost: 10.0,
            user_used: 0.0,
            pool_remaining: 80.0,
            pool_has_healthy_source: true,
            requested_amount: 1.0,
            fallback_to_free_enabled: true,
            free_pool_has_active_model: true,
        });
        assert_eq!(
            paused,
            AdmissionDecision::Deny {
                reason: "user_ai_paused"
            }
        );
    }
}
