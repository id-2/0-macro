//! Owner quota allocations (pooled overcommit matrix, per-user caps, temporary boosts,
//! tier presets) and the anonymized user-facing `/account/quotas` projection.
//!
//! Security invariant: `read_account_quotas` exposes ONLY anonymized model-family labels,
//! remaining amounts, window reset timers, and whether free-model fallback is active.
//! Upstream subscription names, API key hints, and owner overcommit ratios never leak.

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool, Row};
use std::collections::HashMap;
use uuid::Uuid;

use super::owner_change::{Change, ChangeError};
use super::owner_supply::{FREE_FALLBACK_POOL_ID, compute_pool_capacity, deterministic_target_uuid};

const ALLOWED_MODES: &[&str] = &["inherit_preset", "pooled_cap", "percent_of_pool", "blocked"];

// ---------------------------------------------------------------------------
// Anonymized public labels for `/account/quotas`
// ---------------------------------------------------------------------------

pub fn public_pool_label(pool_id: &str) -> &'static str {
    match pool_id {
        "pool_claude_max" => "Семейство Claude",
        "pool_chatgpt_pro" => "Семейство ChatGPT / Reasoning",
        "pool_google_ultra" => "Семейство Gemini",
        "pool_opencode_go" => "Модели для кода",
        "pool_paid_api" => "Расширенный API-баланс",
        _ => "Модели ИИ",
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PublicPoolQuotaItem {
    pub family_label: String,
    pub unit: String,
    pub window_kind: String,
    pub limit_amount: f64,
    pub used_amount: f64,
    pub remaining_amount: f64,
    pub reset_at: Option<DateTime<Utc>>,
    pub fallback_active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AccountQuotasSnapshot {
    pub ai_paused: bool,
    pub free_fallback_enabled: bool,
    pub free_fallback_models: Vec<String>,
    pub any_fallback_active: bool,
    pub pools: Vec<PublicPoolQuotaItem>,
}

/// Safe user-facing projection for `GET /account/quotas`.
/// Gracefully returns an empty snapshot when the supply tables have not been migrated yet.
pub async fn read_account_quotas(
    db: &PgPool,
    account_id: Uuid,
) -> Result<AccountQuotasSnapshot, sqlx::Error> {
    let table_exists: bool = sqlx::query(
        "SELECT EXISTS(
            SELECT 1 FROM information_schema.tables
            WHERE table_schema = 'public' AND table_name = 'owner_capacity_pools'
        ) AS present",
    )
    .fetch_one(db)
    .await?
    .try_get("present")?;

    if !table_exists {
        return Ok(AccountQuotasSnapshot {
            ai_paused: false,
            free_fallback_enabled: false,
            free_fallback_models: Vec::new(),
            any_fallback_active: false,
            pools: Vec::new(),
        });
    }

    let free_rows = sqlx::query(
        "SELECT models_json
         FROM owner_upstream_sources
         WHERE pool_id = $1 AND status = 'healthy'
         ORDER BY priority ASC, created_at ASC",
    )
    .bind(FREE_FALLBACK_POOL_ID)
    .fetch_all(db)
    .await?;

    let mut free_models = Vec::new();
    for row in free_rows {
        let models_val: Value = row.try_get("models_json")?;
        if let Some(arr) = models_val.as_array() {
            for item in arr {
                if let Some(name) = item.as_str() {
                    let short = name.rsplit('/').next().unwrap_or(name).to_owned();
                    if !free_models.contains(&short) {
                        free_models.push(short);
                    }
                }
            }
        }
    }

    let rows = sqlx::query(
        "SELECT p.pool_id, p.unit, p.window_kind, p.fallback_pool_id,
                a.mode, a.limit_amount, a.used_in_window, a.ai_paused, a.window_reset_at,
                COALESCE((
                    SELECT SUM(b.extra_amount)
                    FROM owner_account_quota_boosts b
                    WHERE b.account_id = a.account_id
                      AND b.pool_id = a.pool_id
                      AND b.expires_at > now()
                ), 0)::double precision AS active_boost
         FROM owner_account_pool_allocations a
         JOIN owner_capacity_pools p ON p.pool_id = a.pool_id
         WHERE a.account_id = $1
           AND p.pool_role = 'primary'
           AND p.enabled = true
           AND a.mode <> 'blocked'
         ORDER BY p.pool_id ASC",
    )
    .bind(account_id)
    .fetch_all(db)
    .await?;

    let mut items = Vec::with_capacity(rows.len());
    let mut ai_paused = false;
    let mut any_fallback_active = false;
    let free_fallback_enabled = !free_models.is_empty();

    for row in rows {
        let pool_id: String = row.try_get("pool_id")?;
        let unit: String = row.try_get("unit")?;
        let window_kind: String = row.try_get("window_kind")?;
        let fallback_pool_id: Option<String> = row.try_get("fallback_pool_id")?;
        let limit: f64 = row.try_get("limit_amount")?;
        let boost: f64 = row.try_get("active_boost")?;
        let used: f64 = row.try_get("used_in_window")?;
        let paused: bool = row.try_get("ai_paused")?;
        let reset_at: Option<DateTime<Utc>> = row.try_get("window_reset_at")?;

        if paused {
            ai_paused = true;
        }
        let total_limit = ((limit + boost) * 100.0).round() / 100.0;
        let used_clean = (used * 100.0).round() / 100.0;
        let remaining = ((total_limit - used_clean).max(0.0) * 100.0).round() / 100.0;
        let fallback_active =
            total_limit > 0.0 && remaining <= 0.0 && fallback_pool_id.is_some() && !paused;
        if fallback_active {
            any_fallback_active = true;
        }

        items.push(PublicPoolQuotaItem {
            family_label: public_pool_label(&pool_id).to_owned(),
            unit,
            window_kind,
            limit_amount: total_limit,
            used_amount: used_clean,
            remaining_amount: remaining,
            reset_at,
            fallback_active,
        });
    }

    Ok(AccountQuotasSnapshot {
        ai_paused,
        free_fallback_enabled,
        free_fallback_models: free_models,
        any_fallback_active,
        pools: items,
    })
}

// ---------------------------------------------------------------------------
// Owner read side (`POST /owner/read` with `domain: "allocations"`)
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AllocationsQuery {
    #[serde(default)]
    view: Option<String>,
    #[serde(default)]
    pool_id: Option<String>,
    #[serde(default)]
    search: Option<String>,
    #[serde(default)]
    limit: Option<i64>,
}

pub(crate) async fn read(conn: &mut PgConnection, query: Value) -> Result<Value, ChangeError> {
    let q = AllocationsQuery::deserialize(query).map_err(|_| ChangeError::Invalid)?;
    let view = q.view.as_deref().unwrap_or("matrix");
    match view {
        "matrix" => read_matrix(conn, q.pool_id.as_deref(), q.search.as_deref(), q.limit).await,
        "presets" => read_presets(conn).await,
        _ => Err(ChangeError::Invalid),
    }
}

async fn read_presets(conn: &mut PgConnection) -> Result<Value, ChangeError> {
    let rows = sqlx::query(
        "SELECT tier, pool_id, limit_amount, allow_free_fallback, updated_at
         FROM owner_pool_allocation_presets
         ORDER BY tier ASC, pool_id ASC",
    )
    .fetch_all(&mut *conn)
    .await
    .map_err(ChangeError::Database)?;

    let mut items = Vec::with_capacity(rows.len());
    for row in rows {
        items.push(json!({
            "tier": row.try_get::<String, _>("tier").map_err(ChangeError::Database)?,
            "pool_id": row.try_get::<String, _>("pool_id").map_err(ChangeError::Database)?,
            "limit_amount": row.try_get::<f64, _>("limit_amount").map_err(ChangeError::Database)?,
            "allow_free_fallback": row.try_get::<bool, _>("allow_free_fallback").map_err(ChangeError::Database)?,
            "updated_at": row.try_get::<DateTime<Utc>, _>("updated_at").map_err(ChangeError::Database)?,
        }));
    }
    Ok(json!({ "presets": items, "generated_at": Utc::now() }))
}

async fn read_matrix(
    conn: &mut PgConnection,
    pool_filter: Option<&str>,
    search: Option<&str>,
    limit: Option<i64>,
) -> Result<Value, ChangeError> {
    let lim = limit.unwrap_or(50).clamp(1, 200);
    let needle = search.map(str::trim).filter(|s| !s.is_empty());

    let pool_rows = sqlx::query(
        "SELECT p.pool_id, p.name, p.pool_role, p.pool_kind, p.unit, p.window_kind,
                p.target_overcommit_pct, p.safe_buffer_pct, p.fallback_pool_id, p.enabled,
                COALESCE((
                    SELECT SUM(COALESCE(s.observed_cap_amount, s.hard_cap_amount))
                    FROM owner_upstream_sources s
                    WHERE s.pool_id = p.pool_id AND s.status <> 'paused'
                ), 0)::double precision AS raw_cap,
                COALESCE((
                    SELECT SUM(s.used_in_window)
                    FROM owner_upstream_sources s
                    WHERE s.pool_id = p.pool_id
                ), 0)::double precision AS source_used,
                COALESCE((
                    SELECT SUM(a.limit_amount)
                    FROM owner_account_pool_allocations a
                    WHERE a.pool_id = p.pool_id AND a.mode <> 'blocked'
                ), 0)::double precision AS total_allocated
         FROM owner_capacity_pools p
         WHERE p.pool_role = 'primary'
           AND ($1::text IS NULL OR p.pool_id = $1)
         ORDER BY p.pool_id ASC",
    )
    .bind(pool_filter)
    .fetch_all(&mut *conn)
    .await
    .map_err(ChangeError::Database)?;

    let mut pools = Vec::with_capacity(pool_rows.len());
    for row in pool_rows {
        let raw_cap: f64 = row.try_get("raw_cap").map_err(ChangeError::Database)?;
        let safe_buffer_pct: i32 = row
            .try_get("safe_buffer_pct")
            .map_err(ChangeError::Database)?;
        let used: f64 = row.try_get("source_used").map_err(ChangeError::Database)?;
        let allocated: f64 = row
            .try_get("total_allocated")
            .map_err(ChangeError::Database)?;
        let target_oc: i32 = row
            .try_get("target_overcommit_pct")
            .map_err(ChangeError::Database)?;
        let cap = compute_pool_capacity(raw_cap, safe_buffer_pct, used, allocated, target_oc);
        pools.push(json!({
            "pool_id": row.try_get::<String, _>("pool_id").map_err(ChangeError::Database)?,
            "name": row.try_get::<String, _>("name").map_err(ChangeError::Database)?,
            "pool_kind": row.try_get::<String, _>("pool_kind").map_err(ChangeError::Database)?,
            "unit": row.try_get::<String, _>("unit").map_err(ChangeError::Database)?,
            "window_kind": row.try_get::<String, _>("window_kind").map_err(ChangeError::Database)?,
            "target_overcommit_pct": target_oc,
            "safe_buffer_pct": safe_buffer_pct,
            "fallback_pool_id": row.try_get::<Option<String>, _>("fallback_pool_id").map_err(ChangeError::Database)?,
            "enabled": row.try_get::<bool, _>("enabled").map_err(ChangeError::Database)?,
            "capacity": cap,
        }));
    }

    let account_rows = sqlx::query(
        "SELECT a.id AS account_id, a.status,
                h.normalized AS handle,
                (SELECT e.plan_tier FROM owner_effective_entitlement(a.id, now()) e LIMIT 1) AS plan_tier
         FROM accounts a
         LEFT JOIN handles h ON h.account_id = a.id AND h.state = 'active'
         WHERE ($1::text IS NULL
                OR COALESCE(h.normalized, '') ILIKE '%' || $1 || '%'
                OR a.id::text ILIKE '%' || $1 || '%')
         ORDER BY a.created_at DESC
         LIMIT $2",
    )
    .bind(needle)
    .bind(lim)
    .fetch_all(&mut *conn)
    .await
    .map_err(ChangeError::Database)?;

    let alloc_rows = sqlx::query(
        "SELECT a.account_id, a.pool_id, a.mode, a.limit_amount, a.share_pct,
                a.used_in_window, a.fallback_requests_24h, a.ai_paused, a.window_reset_at,
                COALESCE((
                    SELECT SUM(b.extra_amount)
                    FROM owner_account_quota_boosts b
                    WHERE b.account_id = a.account_id
                      AND b.pool_id = a.pool_id
                      AND b.expires_at > now()
                ), 0)::double precision AS active_boost
         FROM owner_account_pool_allocations a
         WHERE ($1::text IS NULL OR a.pool_id = $1)",
    )
    .bind(pool_filter)
    .fetch_all(&mut *conn)
    .await
    .map_err(ChangeError::Database)?;

    let mut by_account = HashMap::<Uuid, Vec<Value>>::new();
    for row in alloc_rows {
        let acc_id: Uuid = row.try_get("account_id").map_err(ChangeError::Database)?;
        let limit_amount: f64 = row.try_get("limit_amount").map_err(ChangeError::Database)?;
        let boost: f64 = row.try_get("active_boost").map_err(ChangeError::Database)?;
        let used: f64 = row
            .try_get("used_in_window")
            .map_err(ChangeError::Database)?;
        let total_limit = ((limit_amount + boost) * 100.0).round() / 100.0;
        let remaining = ((total_limit - used).max(0.0) * 100.0).round() / 100.0;
        by_account.entry(acc_id).or_default().push(json!({
            "pool_id": row.try_get::<String, _>("pool_id").map_err(ChangeError::Database)?,
            "mode": row.try_get::<String, _>("mode").map_err(ChangeError::Database)?,
            "limit_amount": limit_amount,
            "active_boost": boost,
            "total_limit": total_limit,
            "share_pct": row.try_get::<Option<f64>, _>("share_pct").map_err(ChangeError::Database)?,
            "used_in_window": used,
            "remaining": remaining,
            "fallback_requests_24h": row.try_get::<i32, _>("fallback_requests_24h").map_err(ChangeError::Database)?,
            "ai_paused": row.try_get::<bool, _>("ai_paused").map_err(ChangeError::Database)?,
            "window_reset_at": row.try_get::<Option<DateTime<Utc>>, _>("window_reset_at").map_err(ChangeError::Database)?,
        }));
    }

    let mut accounts = Vec::with_capacity(account_rows.len());
    for row in account_rows {
        let acc_id: Uuid = row.try_get("account_id").map_err(ChangeError::Database)?;
        accounts.push(json!({
            "account_id": acc_id,
            "status": row.try_get::<String, _>("status").map_err(ChangeError::Database)?,
            "handle": row.try_get::<Option<String>, _>("handle").map_err(ChangeError::Database)?,
            "plan_tier": row.try_get::<Option<String>, _>("plan_tier").map_err(ChangeError::Database)?,
            "allocations": by_account.remove(&acc_id).unwrap_or_default(),
        }));
    }

    let presets = read_presets(conn).await?;

    Ok(json!({
        "pools": pools,
        "accounts": accounts,
        "presets": presets.get("presets").cloned().unwrap_or_else(|| json!([])),
        "generated_at": Utc::now(),
    }))
}

// ---------------------------------------------------------------------------
// Mutations (`POST /owner/commands/preview` & `/execute`, `domain: "allocations"`)
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
enum AllocationCommand {
    SetAllocation {
        account_id: Uuid,
        pool_id: String,
        #[serde(default = "default_mode")]
        mode: String,
        limit_amount: f64,
        #[serde(default)]
        share_pct: Option<f64>,
    },
    GrantBoost {
        account_id: Uuid,
        pool_id: String,
        extra_amount: f64,
        #[serde(default = "default_boost_hours")]
        ttl_hours: i64,
        #[serde(default)]
        note: String,
    },
    SetAiPause {
        account_id: Uuid,
        pool_id: String,
        ai_paused: bool,
    },
    UpsertPreset {
        tier: String,
        pool_id: String,
        limit_amount: f64,
        #[serde(default = "default_true")]
        allow_free_fallback: bool,
    },
}

fn default_mode() -> String {
    "pooled_cap".to_owned()
}
fn default_boost_hours() -> i64 {
    24
}
fn default_true() -> bool {
    true
}

pub(crate) enum Prepared {
    SetAllocation {
        account_id: Uuid,
        pool_id: String,
        mode: String,
        limit_amount: f64,
        share_pct: Option<f64>,
    },
    GrantBoost {
        boost_id: Uuid,
        account_id: Uuid,
        pool_id: String,
        extra_amount: f64,
        expires_at: DateTime<Utc>,
        note: String,
    },
    SetAiPause {
        account_id: Uuid,
        pool_id: String,
        ai_paused: bool,
    },
    UpsertPreset {
        tier: String,
        pool_id: String,
        limit_amount: f64,
        allow_free_fallback: bool,
    },
}

async fn ensure_account_and_pool(
    conn: &mut PgConnection,
    account_id: Uuid,
    pool_id: &str,
) -> Result<(), ChangeError> {
    if account_id.is_nil() || pool_id.trim().is_empty() {
        return Err(ChangeError::Invalid);
    }
    let ok: bool = sqlx::query(
        "SELECT EXISTS(SELECT 1 FROM accounts WHERE id = $1)
                AND EXISTS(SELECT 1 FROM owner_capacity_pools WHERE pool_id = $2) AS both_ok",
    )
    .bind(account_id)
    .bind(pool_id)
    .fetch_one(&mut *conn)
    .await
    .map_err(ChangeError::Database)?
    .try_get("both_ok")
    .map_err(ChangeError::Database)?;
    if !ok {
        return Err(ChangeError::Missing);
    }
    Ok(())
}

pub(crate) async fn prepare(
    conn: &mut PgConnection,
    input: &Value,
) -> Result<(Change, Prepared), ChangeError> {
    let cmd = AllocationCommand::deserialize(input).map_err(|_| ChangeError::Invalid)?;
    match cmd {
        AllocationCommand::SetAllocation {
            account_id,
            pool_id,
            mode,
            limit_amount,
            share_pct,
        } => {
            let pool_id = pool_id.trim().to_owned();
            if !ALLOWED_MODES.contains(&mode.as_str())
                || !limit_amount.is_finite()
                || limit_amount < 0.0
                || share_pct.is_some_and(|p| !p.is_finite() || !(0.0..=100.0).contains(&p))
            {
                return Err(ChangeError::Invalid);
            }
            ensure_account_and_pool(conn, account_id, &pool_id).await?;

            let existing = sqlx::query(
                "SELECT mode, limit_amount, share_pct, ai_paused
                 FROM owner_account_pool_allocations
                 WHERE account_id = $1 AND pool_id = $2 FOR UPDATE",
            )
            .bind(account_id)
            .bind(&pool_id)
            .fetch_optional(&mut *conn)
            .await
            .map_err(ChangeError::Database)?;

            let before = match existing {
                Some(row) => json!({
                    "account_id": account_id,
                    "pool_id": pool_id,
                    "mode": row.try_get::<String, _>("mode").map_err(ChangeError::Database)?,
                    "limit_amount": row.try_get::<f64, _>("limit_amount").map_err(ChangeError::Database)?,
                    "share_pct": row.try_get::<Option<f64>, _>("share_pct").map_err(ChangeError::Database)?,
                    "ai_paused": row.try_get::<bool, _>("ai_paused").map_err(ChangeError::Database)?,
                }),
                None => json!(null),
            };
            let after = json!({
                "account_id": account_id,
                "pool_id": pool_id,
                "mode": mode,
                "limit_amount": limit_amount,
                "share_pct": share_pct,
            });
            Ok((
                Change {
                    target: account_id,
                    before,
                    after,
                },
                Prepared::SetAllocation {
                    account_id,
                    pool_id,
                    mode,
                    limit_amount,
                    share_pct,
                },
            ))
        }
        AllocationCommand::GrantBoost {
            account_id,
            pool_id,
            extra_amount,
            ttl_hours,
            note,
        } => {
            let pool_id = pool_id.trim().to_owned();
            if !extra_amount.is_finite()
                || extra_amount <= 0.0
                || !(1..=720).contains(&ttl_hours)
            {
                return Err(ChangeError::Invalid);
            }
            ensure_account_and_pool(conn, account_id, &pool_id).await?;

            let current_boost: f64 = sqlx::query(
                "SELECT COALESCE(SUM(extra_amount), 0)::double precision AS total
                 FROM owner_account_quota_boosts
                 WHERE account_id = $1 AND pool_id = $2 AND expires_at > now()",
            )
            .bind(account_id)
            .bind(&pool_id)
            .fetch_one(&mut *conn)
            .await
            .map_err(ChangeError::Database)?
            .try_get("total")
            .map_err(ChangeError::Database)?;

            let expires_at = Utc::now() + Duration::hours(ttl_hours);
            let boost_id = Uuid::new_v4();
            Ok((
                Change {
                    target: account_id,
                    before: json!({"account_id": account_id, "pool_id": pool_id, "active_boost": current_boost}),
                    after: json!({
                        "account_id": account_id,
                        "pool_id": pool_id,
                        "active_boost": current_boost + extra_amount,
                        "extra_amount": extra_amount,
                        "expires_at": expires_at,
                    }),
                },
                Prepared::GrantBoost {
                    boost_id,
                    account_id,
                    pool_id,
                    extra_amount,
                    expires_at,
                    note: note.trim().chars().take(200).collect(),
                },
            ))
        }
        AllocationCommand::SetAiPause {
            account_id,
            pool_id,
            ai_paused,
        } => {
            let pool_id = pool_id.trim().to_owned();
            ensure_account_and_pool(conn, account_id, &pool_id).await?;
            let existing = sqlx::query(
                "SELECT ai_paused FROM owner_account_pool_allocations
                 WHERE account_id = $1 AND pool_id = $2 FOR UPDATE",
            )
            .bind(account_id)
            .bind(&pool_id)
            .fetch_optional(&mut *conn)
            .await
            .map_err(ChangeError::Database)?;
            let prev = match existing {
                Some(row) => row.try_get::<bool, _>("ai_paused").map_err(ChangeError::Database)?,
                None => false,
            };
            Ok((
                Change {
                    target: account_id,
                    before: json!({"account_id": account_id, "pool_id": pool_id, "ai_paused": prev}),
                    after: json!({"account_id": account_id, "pool_id": pool_id, "ai_paused": ai_paused}),
                },
                Prepared::SetAiPause {
                    account_id,
                    pool_id,
                    ai_paused,
                },
            ))
        }
        AllocationCommand::UpsertPreset {
            tier,
            pool_id,
            limit_amount,
            allow_free_fallback,
        } => {
            let tier = tier.trim().to_owned();
            let pool_id = pool_id.trim().to_owned();
            if tier.is_empty()
                || pool_id.is_empty()
                || !limit_amount.is_finite()
                || limit_amount < 0.0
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
            let existing = sqlx::query(
                "SELECT limit_amount, allow_free_fallback
                 FROM owner_pool_allocation_presets
                 WHERE tier = $1 AND pool_id = $2 FOR UPDATE",
            )
            .bind(&tier)
            .bind(&pool_id)
            .fetch_optional(&mut *conn)
            .await
            .map_err(ChangeError::Database)?;
            let before = match existing {
                Some(row) => json!({
                    "tier": tier,
                    "pool_id": pool_id,
                    "limit_amount": row.try_get::<f64, _>("limit_amount").map_err(ChangeError::Database)?,
                    "allow_free_fallback": row.try_get::<bool, _>("allow_free_fallback").map_err(ChangeError::Database)?,
                }),
                None => json!(null),
            };
            let target = deterministic_target_uuid("owner_preset", &format!("{tier}:{pool_id}"));
            Ok((
                Change {
                    target,
                    before,
                    after: json!({
                        "tier": tier,
                        "pool_id": pool_id,
                        "limit_amount": limit_amount,
                        "allow_free_fallback": allow_free_fallback,
                    }),
                },
                Prepared::UpsertPreset {
                    tier,
                    pool_id,
                    limit_amount,
                    allow_free_fallback,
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
            Prepared::SetAllocation {
                account_id,
                pool_id,
                mode,
                limit_amount,
                share_pct,
            } => {
                sqlx::query(
                    "INSERT INTO owner_account_pool_allocations (
                        account_id, pool_id, mode, limit_amount, share_pct,
                        updated_by_command_id, updated_at
                    ) VALUES ($1,$2,$3,$4,$5,$6,now())
                    ON CONFLICT (account_id, pool_id) DO UPDATE SET
                        mode = EXCLUDED.mode,
                        limit_amount = EXCLUDED.limit_amount,
                        share_pct = EXCLUDED.share_pct,
                        updated_by_command_id = EXCLUDED.updated_by_command_id,
                        updated_at = now()",
                )
                .bind(account_id)
                .bind(&pool_id)
                .bind(&mode)
                .bind(limit_amount)
                .bind(share_pct)
                .bind(command_id)
                .execute(&mut *conn)
                .await
                .map_err(ChangeError::Database)?;

                Ok(json!({
                    "account_id": account_id,
                    "pool_id": pool_id,
                    "mode": mode,
                    "limit_amount": limit_amount,
                    "share_pct": share_pct,
                    "owner_account_id": owner,
                    "command_id": command_id,
                }))
            }
            Prepared::GrantBoost {
                boost_id,
                account_id,
                pool_id,
                extra_amount,
                expires_at,
                note,
            } => {
                sqlx::query(
                    "INSERT INTO owner_account_quota_boosts (
                        boost_id, account_id, pool_id, extra_amount, expires_at, reason, command_id
                    ) VALUES ($1,$2,$3,$4,$5,$6,$7)",
                )
                .bind(boost_id)
                .bind(account_id)
                .bind(&pool_id)
                .bind(extra_amount)
                .bind(expires_at)
                .bind(&note)
                .bind(command_id)
                .execute(&mut *conn)
                .await
                .map_err(ChangeError::Database)?;

                Ok(json!({
                    "boost_id": boost_id,
                    "account_id": account_id,
                    "pool_id": pool_id,
                    "extra_amount": extra_amount,
                    "expires_at": expires_at,
                    "owner_account_id": owner,
                    "command_id": command_id,
                }))
            }
            Prepared::SetAiPause {
                account_id,
                pool_id,
                ai_paused,
            } => {
                sqlx::query(
                    "INSERT INTO owner_account_pool_allocations (
                        account_id, pool_id, ai_paused, updated_by_command_id, updated_at
                    ) VALUES ($1,$2,$3,$4,now())
                    ON CONFLICT (account_id, pool_id) DO UPDATE SET
                        ai_paused = EXCLUDED.ai_paused,
                        updated_by_command_id = EXCLUDED.updated_by_command_id,
                        updated_at = now()",
                )
                .bind(account_id)
                .bind(&pool_id)
                .bind(ai_paused)
                .bind(command_id)
                .execute(&mut *conn)
                .await
                .map_err(ChangeError::Database)?;

                Ok(json!({
                    "account_id": account_id,
                    "pool_id": pool_id,
                    "ai_paused": ai_paused,
                    "owner_account_id": owner,
                    "command_id": command_id,
                }))
            }
            Prepared::UpsertPreset {
                tier,
                pool_id,
                limit_amount,
                allow_free_fallback,
            } => {
                sqlx::query(
                    "INSERT INTO owner_pool_allocation_presets (
                        tier, pool_id, limit_amount, allow_free_fallback, updated_by_command_id, updated_at
                    ) VALUES ($1,$2,$3,$4,$5,now())
                    ON CONFLICT (tier, pool_id) DO UPDATE SET
                        limit_amount = EXCLUDED.limit_amount,
                        allow_free_fallback = EXCLUDED.allow_free_fallback,
                        updated_by_command_id = EXCLUDED.updated_by_command_id,
                        updated_at = now()",
                )
                .bind(&tier)
                .bind(&pool_id)
                .bind(limit_amount)
                .bind(allow_free_fallback)
                .bind(command_id)
                .execute(&mut *conn)
                .await
                .map_err(ChangeError::Database)?;

                Ok(json!({
                    "tier": tier,
                    "pool_id": pool_id,
                    "limit_amount": limit_amount,
                    "allow_free_fallback": allow_free_fallback,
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
    fn public_pool_labels_never_leak_subscription_names() {
        for (pool_id, expected) in [
            ("pool_claude_max", "Семейство Claude"),
            ("pool_chatgpt_pro", "Семейство ChatGPT / Reasoning"),
            ("pool_google_ultra", "Семейство Gemini"),
            ("pool_opencode_go", "Модели для кода"),
            ("pool_paid_api", "Расширенный API-баланс"),
        ] {
            let label = public_pool_label(pool_id);
            assert_eq!(label, expected);
            assert!(!label.to_lowercase().contains("max"));
            assert!(!label.to_lowercase().contains("ultra"));
            assert!(!label.to_lowercase().contains("200"));
            assert!(!label.to_lowercase().contains("opencode"));
        }
    }
}
