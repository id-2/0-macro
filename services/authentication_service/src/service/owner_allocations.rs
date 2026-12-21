//! Owner quota allocations (pooled overcommit matrix, per-user caps, temporary boosts,
//! tier presets) and the anonymized user-facing `/account/quotas` projection.
//!
//! Security invariant: `read_account_quotas` exposes ONLY anonymized model-family labels,
//! remaining amounts, window reset timers, and whether free-model fallback is active.
//! Upstream subscription names, API key hints, and owner overcommit ratios never leak.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool, Row};
use std::collections::HashMap;
use uuid::Uuid;

use super::owner_change::{Change, ChangeError};
use super::owner_supply::{
    FREE_FALLBACK_POOL_ID, compute_pool_capacity, deterministic_target_uuid,
};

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
    #[serde(default)]
    account_id: Option<String>,
    /// Keyset cursor: the last account id of the previous matrix page.
    #[serde(default)]
    after: Option<String>,
}

/// Owner view of one account's live remaining quotas. This module only validates
/// the target; the amounts come from Core after the audited read has committed.
pub(crate) const ACCOUNT_QUOTAS_VIEW: &str = "account_quotas";

pub(crate) async fn read(conn: &mut PgConnection, query: Value) -> Result<Value, ChangeError> {
    let q = AllocationsQuery::deserialize(query).map_err(|_| ChangeError::Invalid)?;
    let view = q.view.as_deref().unwrap_or("matrix");
    if view == ACCOUNT_QUOTAS_VIEW {
        if q.pool_id.is_some() || q.search.is_some() || q.limit.is_some() || q.after.is_some() {
            return Err(ChangeError::Invalid);
        }
        return read_account_quotas_target(conn, q.account_id.as_deref()).await;
    }
    if q.account_id.is_some() {
        return Err(ChangeError::Invalid);
    }
    match view {
        "matrix" => {
            read_matrix(
                conn,
                q.pool_id.as_deref(),
                q.search.as_deref(),
                q.limit,
                q.after.as_deref(),
            )
            .await
        }
        "presets" => read_presets(conn).await,
        _ => Err(ChangeError::Invalid),
    }
}

async fn read_account_quotas_target(
    conn: &mut PgConnection,
    account_id: Option<&str>,
) -> Result<Value, ChangeError> {
    let account_id = account_id
        .and_then(|id| Uuid::parse_str(id).ok())
        .filter(|id| !id.is_nil())
        .ok_or(ChangeError::Invalid)?;
    let exists: bool =
        sqlx::query("SELECT EXISTS(SELECT 1 FROM accounts WHERE id = $1) AS present")
            .bind(account_id)
            .fetch_one(&mut *conn)
            .await
            .map_err(ChangeError::Database)?
            .try_get("present")
            .map_err(ChangeError::Database)?;
    if !exists {
        return Err(ChangeError::Missing);
    }
    // No local amounts: a stored allocation row is not the account's live remainder.
    Ok(json!({
        "account_id": account_id,
        "quota_state": "unavailable",
        "quotas": Value::Null,
    }))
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

const USD_MICROS: f64 = 1_000_000.0;
const DEFAULT_PAGE: i64 = 50;
const MAX_PAGE: i64 = 200;

/// `owner_supply_allocation_payload` reports dollar pools in Core micro-USD.
fn display_amount(unit: &str, runtime: f64) -> f64 {
    if unit == "usd" {
        runtime / USD_MICROS
    } else {
        runtime
    }
}

#[derive(Debug, PartialEq)]
struct EffectiveCell {
    /// Mode Core receives: `pooled_cap`, `percent_of_pool` or `blocked`.
    mode: String,
    /// `override` (own row), `preset` (tier preset) or `none` (nothing grants quota).
    source: &'static str,
    /// Effective window limit in owner units. For a share it is the share of the
    /// configured capacity after the buffer; Core applies the share itself.
    limit: Option<f64>,
    share_pct: Option<f64>,
    boost: f64,
    allow_free_fallback: bool,
}

/// Reads the snapshot the sync worker would send, so the matrix cannot drift
/// from the projection SQL.
fn effective_cell(
    unit: &str,
    effective_cap: f64,
    stored_mode: Option<&str>,
    projection: &Value,
    has_preset: bool,
) -> EffectiveCell {
    let mode = projection
        .get("mode")
        .and_then(Value::as_str)
        .unwrap_or("blocked")
        .to_owned();
    let share_pct = projection.get("sharePct").and_then(Value::as_f64);
    let projected = projection
        .get("limitAmount")
        .and_then(Value::as_f64)
        .map(|amount| display_amount(unit, amount));
    let limit = match (mode.as_str(), share_pct) {
        ("percent_of_pool", Some(pct)) => Some((effective_cap.max(0.0) * pct).round() / 100.0),
        ("blocked", _) => Some(0.0),
        _ => projected,
    };
    let boost = projection
        .get("boosts")
        .and_then(Value::as_array)
        .map(|boosts| {
            boosts
                .iter()
                .filter_map(|b| b.get("extraAmount").and_then(Value::as_f64))
                .map(|amount| display_amount(unit, amount))
                .sum::<f64>()
        })
        .unwrap_or(0.0);
    let inherits = matches!(stored_mode, None | Some("inherit_preset"));
    let source = match (inherits, has_preset) {
        (false, _) => "override",
        (true, true) => "preset",
        (true, false) => "none",
    };
    EffectiveCell {
        mode,
        source,
        limit,
        share_pct,
        boost,
        allow_free_fallback: projection
            .get("allowFreeFallback")
            .and_then(Value::as_bool)
            .unwrap_or(false),
    }
}

async fn read_matrix(
    conn: &mut PgConnection,
    pool_filter: Option<&str>,
    search: Option<&str>,
    limit: Option<i64>,
    after: Option<&str>,
) -> Result<Value, ChangeError> {
    let lim = limit.unwrap_or(DEFAULT_PAGE).clamp(1, MAX_PAGE);
    let needle = search.map(str::trim).filter(|s| !s.is_empty());
    let after = match after {
        Some(raw) => Some(
            Uuid::parse_str(raw)
                .ok()
                .filter(|id| !id.is_nil())
                .ok_or(ChangeError::Invalid)?,
        ),
        None => None,
    };

    // Configuration only: stored source usage is not live telemetry, so the
    // matrix carries no used or remaining amounts.
    let pool_rows = sqlx::query(
        "SELECT p.pool_id, p.name, p.pool_role, p.pool_kind, p.unit, p.window_kind,
                p.target_overcommit_pct, p.safe_buffer_pct, p.fallback_pool_id, p.enabled,
                COALESCE((
                    SELECT SUM(COALESCE(s.observed_cap_amount, s.hard_cap_amount))
                    FROM owner_upstream_sources s
                    WHERE s.pool_id = p.pool_id AND s.status <> 'paused'
                ), 0)::double precision AS raw_cap,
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
    let mut pool_facts = HashMap::<String, (String, f64)>::new();
    for row in pool_rows {
        let pool_id: String = row.try_get("pool_id").map_err(ChangeError::Database)?;
        let unit: String = row.try_get("unit").map_err(ChangeError::Database)?;
        let raw_cap: f64 = row.try_get("raw_cap").map_err(ChangeError::Database)?;
        let safe_buffer_pct: i32 = row
            .try_get("safe_buffer_pct")
            .map_err(ChangeError::Database)?;
        let allocated: f64 = row
            .try_get("total_allocated")
            .map_err(ChangeError::Database)?;
        let target_oc: i32 = row
            .try_get("target_overcommit_pct")
            .map_err(ChangeError::Database)?;
        let cap = compute_pool_capacity(raw_cap, safe_buffer_pct, 0.0, allocated, target_oc);
        pool_facts.insert(pool_id.clone(), (unit.clone(), cap.effective_cap));
        pools.push(json!({
            "pool_id": pool_id,
            "name": row.try_get::<String, _>("name").map_err(ChangeError::Database)?,
            "pool_kind": row.try_get::<String, _>("pool_kind").map_err(ChangeError::Database)?,
            "unit": unit,
            "window_kind": row.try_get::<String, _>("window_kind").map_err(ChangeError::Database)?,
            "target_overcommit_pct": target_oc,
            "safe_buffer_pct": safe_buffer_pct,
            "fallback_pool_id": row.try_get::<Option<String>, _>("fallback_pool_id").map_err(ChangeError::Database)?,
            "enabled": row.try_get::<bool, _>("enabled").map_err(ChangeError::Database)?,
            "capacity": {
                "raw_cap": cap.raw_cap,
                "effective_cap": cap.effective_cap,
                "allocated": cap.allocated,
                "overcommit_pct": cap.overcommit_pct,
                "overcommit_state": cap.overcommit_state,
            },
        }));
    }

    if let Some(cursor) = after {
        let known: bool =
            sqlx::query("SELECT EXISTS(SELECT 1 FROM accounts WHERE id = $1) AS present")
                .bind(cursor)
                .fetch_one(&mut *conn)
                .await
                .map_err(ChangeError::Database)?
                .try_get("present")
                .map_err(ChangeError::Database)?;
        if !known {
            return Err(ChangeError::Invalid);
        }
    }

    // Keyset page in a total order; the id breaks creation-time ties. The tier
    // follows the sync worker: only a single effective entitlement counts.
    let mut account_rows = sqlx::query(
        "SELECT a.id AS account_id, a.status,
                h.normalized AS handle,
                (SELECT CASE WHEN count(*) = 1 THEN min(e.plan_tier) END
                 FROM owner_effective_entitlement(a.id, statement_timestamp()) e) AS plan_tier
         FROM accounts a
         LEFT JOIN handles h ON h.account_id = a.id AND h.state = 'active'
         WHERE ($1::text IS NULL
                OR COALESCE(h.normalized, '') ILIKE '%' || $1 || '%'
                OR a.id::text ILIKE '%' || $1 || '%')
           AND ($3::uuid IS NULL OR (a.created_at, a.id) < (
                SELECT c.created_at, c.id FROM accounts c WHERE c.id = $3))
         ORDER BY a.created_at DESC, a.id DESC
         LIMIT $2",
    )
    .bind(needle)
    .bind(lim + 1)
    .bind(after)
    .fetch_all(&mut *conn)
    .await
    .map_err(ChangeError::Database)?;
    let has_more = account_rows.len() as i64 > lim;
    account_rows.truncate(lim as usize);

    let mut page_ids = Vec::with_capacity(account_rows.len());
    let mut page_tiers = Vec::with_capacity(account_rows.len());
    for row in &account_rows {
        page_ids.push(
            row.try_get::<Uuid, _>("account_id")
                .map_err(ChangeError::Database)?,
        );
        page_tiers.push(
            row.try_get::<Option<String>, _>("plan_tier")
                .map_err(ChangeError::Database)?,
        );
    }

    // One cell per page account and primary pool, including accounts with no
    // row of their own: a tier preset still grants them quota.
    let cell_rows = sqlx::query(
        "SELECT k.account_id, p.pool_id, a.mode AS stored_mode,
                a.limit_amount AS stored_limit,
                COALESCE(a.ai_paused, false) AS ai_paused,
                (pr.tier IS NOT NULL) AS has_preset,
                owner_supply_allocation_payload(k.account_id, p.pool_id, 1, k.tier) AS projection
         FROM unnest($1::uuid[], $2::text[]) AS k(account_id, tier)
         CROSS JOIN owner_capacity_pools p
         LEFT JOIN owner_account_pool_allocations a
                ON a.account_id = k.account_id AND a.pool_id = p.pool_id
         LEFT JOIN owner_pool_allocation_presets pr
                ON pr.pool_id = p.pool_id AND pr.tier = k.tier
         WHERE p.pool_role = 'primary'
           AND ($3::text IS NULL OR p.pool_id = $3)
         ORDER BY k.account_id, p.pool_id",
    )
    .bind(&page_ids)
    .bind(&page_tiers)
    .bind(pool_filter)
    .fetch_all(&mut *conn)
    .await
    .map_err(ChangeError::Database)?;

    let mut by_account = HashMap::<Uuid, Vec<Value>>::new();
    for row in cell_rows {
        let acc_id: Uuid = row.try_get("account_id").map_err(ChangeError::Database)?;
        let pool_id: String = row.try_get("pool_id").map_err(ChangeError::Database)?;
        let stored_mode: Option<String> =
            row.try_get("stored_mode").map_err(ChangeError::Database)?;
        let stored_limit: Option<f64> =
            row.try_get("stored_limit").map_err(ChangeError::Database)?;
        let projection: Value = row.try_get("projection").map_err(ChangeError::Database)?;
        let has_preset: bool = row.try_get("has_preset").map_err(ChangeError::Database)?;
        let Some((unit, effective_cap)) = pool_facts.get(&pool_id) else {
            continue;
        };
        let cell = effective_cell(
            unit,
            *effective_cap,
            stored_mode.as_deref(),
            &projection,
            has_preset,
        );
        by_account.entry(acc_id).or_default().push(json!({
            "pool_id": pool_id,
            "mode": stored_mode.as_deref().unwrap_or("inherit_preset"),
            "has_override_row": stored_mode.is_some(),
            "limit_amount": stored_limit.unwrap_or(0.0),
            "effective_mode": cell.mode,
            "effective_source": cell.source,
            "effective_limit": cell.limit,
            "share_pct": cell.share_pct,
            "active_boost": cell.boost,
            "total_limit": cell.limit.map(|limit| limit + cell.boost),
            "allow_free_fallback": cell.allow_free_fallback,
            "ai_paused": row.try_get::<bool, _>("ai_paused").map_err(ChangeError::Database)?,
        }));
    }

    let mut accounts = Vec::with_capacity(account_rows.len());
    for (row, (acc_id, plan_tier)) in account_rows
        .iter()
        .zip(page_ids.iter().zip(page_tiers.iter()))
    {
        accounts.push(json!({
            "account_id": acc_id,
            "status": row.try_get::<String, _>("status").map_err(ChangeError::Database)?,
            "handle": row.try_get::<Option<String>, _>("handle").map_err(ChangeError::Database)?,
            "plan_tier": plan_tier,
            "allocations": by_account.remove(acc_id).unwrap_or_default(),
        }));
    }

    let presets = read_presets(conn).await?;

    Ok(json!({
        "pools": pools,
        "accounts": accounts,
        "presets": presets.get("presets").cloned().unwrap_or_else(|| json!([])),
        // Usage and remaining quota live in Core; this read has none to trust.
        "usage_state": "unavailable",
        "page_limit": lim,
        "next_after": if has_more { page_ids.last().copied() } else { None },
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
        account_id: Uuid,
        pool_id: String,
        extra_amount: f64,
        ttl_hours: i64,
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
            if !extra_amount.is_finite() || extra_amount <= 0.0 || !(1..=720).contains(&ttl_hours) {
                return Err(ChangeError::Invalid);
            }
            ensure_account_and_pool(conn, account_id, &pool_id).await?;

            let current_boost: f64 = sqlx::query(
                "SELECT COALESCE(SUM(extra_amount), 0)::double precision AS total
                 FROM owner_account_quota_boosts
                 WHERE account_id = $1 AND pool_id = $2 AND expires_at > statement_timestamp()",
            )
            .bind(account_id)
            .bind(&pool_id)
            .fetch_one(&mut *conn)
            .await
            .map_err(ChangeError::Database)?
            .try_get("total")
            .map_err(ChangeError::Database)?;

            Ok((
                Change {
                    target: account_id,
                    before: json!({"account_id": account_id, "pool_id": pool_id, "active_boost": current_boost}),
                    after: json!({
                        "account_id": account_id,
                        "pool_id": pool_id,
                        "active_boost": current_boost + extra_amount,
                        "extra_amount": extra_amount,
                        "ttl_hours": ttl_hours,
                    }),
                },
                Prepared::GrantBoost {
                    account_id,
                    pool_id,
                    extra_amount,
                    ttl_hours,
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
                Some(row) => row
                    .try_get::<bool, _>("ai_paused")
                    .map_err(ChangeError::Database)?,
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
                account_id,
                pool_id,
                extra_amount,
                ttl_hours,
                note,
            } => {
                // The preview binds the duration; the clock starts only when applied.
                let (boost_id, expires_at): (Uuid, DateTime<Utc>) = sqlx::query_as(
                    "INSERT INTO owner_account_quota_boosts (
                        account_id, pool_id, extra_amount, expires_at, reason, command_id
                    ) VALUES ($1,$2,$3,statement_timestamp()+$4::bigint*interval '1 hour',$5,$6)
                    RETURNING boost_id,expires_at",
                )
                .bind(account_id)
                .bind(&pool_id)
                .bind(extra_amount)
                .bind(ttl_hours)
                .bind(&note)
                .bind(command_id)
                .fetch_one(&mut *conn)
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
                        account_id, pool_id, mode, ai_paused, updated_by_command_id, updated_at
                    ) VALUES ($1,$2,'inherit_preset',$3,$4,now())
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

    #[test]
    fn projected_amounts_return_to_owner_units() {
        assert_eq!(display_amount("usd", 1_250_000.0), 1.25);
        assert_eq!(display_amount("usd", 5_000.0), 0.005);
        assert_eq!(display_amount("ru", 40.0), 40.0);
    }

    #[test]
    fn effective_cell_follows_the_projected_snapshot() {
        let inherited = effective_cell(
            "ru",
            90.0,
            None,
            &json!({"mode":"pooled_cap","limitAmount":40,"allowFreeFallback":true,
                    "boosts":[{"extraAmount":5},{"extraAmount":2.5}]}),
            true,
        );
        assert_eq!(inherited.source, "preset");
        assert_eq!(inherited.limit, Some(40.0));
        assert_eq!(inherited.boost, 7.5);
        assert!(inherited.allow_free_fallback);

        let share = effective_cell(
            "usd",
            200.0,
            Some("percent_of_pool"),
            &json!({"mode":"percent_of_pool","limitAmount":1_250_000,"sharePct":25.0}),
            false,
        );
        assert_eq!(share.source, "override");
        assert_eq!(share.limit, Some(50.0));
        assert_eq!(share.share_pct, Some(25.0));

        let unset = effective_cell(
            "ru",
            90.0,
            Some("inherit_preset"),
            &json!({"mode":"blocked","limitAmount":0}),
            false,
        );
        assert_eq!(unset.source, "none");
        assert_eq!(unset.mode, "blocked");
        assert_eq!(unset.limit, Some(0.0));
    }
}
