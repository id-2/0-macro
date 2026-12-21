//! Server-only read of the live Core supply snapshot for the owner console.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use reqwest::{Method, StatusCode, header::CACHE_CONTROL};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value, json};

use super::inference_keys::{AccountQuotasReadError, OmniRouteCoreClient};

const DASHBOARD_PATH: &str = "/rox/owner/supply/dashboard";
const MICRO_USD_PER_DOLLAR: f64 = 1_000_000.0;
const MAX_SAFE_INTEGER: u64 = 9_007_199_254_740_991;

#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub(crate) enum OwnerSupplyDashboardError {
    #[error("owner_supply_not_configured")]
    NotConfigured,
    #[error("owner_supply_unavailable")]
    Unavailable,
}

#[derive(Serialize)]
pub(crate) struct OwnerSupplyDashboard {
    pub(crate) pools: Vec<OwnerSupplyPool>,
    pub(crate) total_fallback_requests_24h: u64,
    pub(crate) free_fallback_pool_id: String,
    pub(crate) generated_at: DateTime<Utc>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CoreDashboard {
    pools: Vec<OwnerSupplyPool>,
    total_fallback_requests_24h: u64,
    free_fallback_pool_id: String,
    generated_at: DateTime<Utc>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all(deserialize = "camelCase"))]
pub(crate) struct OwnerSupplyPool {
    pub(crate) pool_id: String,
    name: String,
    pool_role: PoolRole,
    pool_kind: SourceKind,
    unit: PoolUnit,
    window_kind: WindowKind,
    routing_strategy: RoutingStrategy,
    target_overcommit_pct: f64,
    safe_buffer_pct: f64,
    fallback_pool_id: Option<String>,
    fallback_on_user_quota: bool,
    fallback_on_pool_exhausted: bool,
    fallback_on_429: bool,
    soft_rpm_per_user: Option<u64>,
    enabled: bool,
    healthy_sources: u64,
    fallback_requests_24h: u64,
    // Core does not publish an assigned-account count in the dashboard.
    capacity: PoolCapacity,
    pub(crate) sources: Vec<OwnerSupplySource>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all(deserialize = "camelCase"))]
struct PoolCapacity {
    raw_cap: f64,
    effective_cap: f64,
    used: f64,
    remaining: f64,
    allocated: f64,
    overcommit_pct: f64,
    overcommit_state: OvercommitState,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all(deserialize = "camelCase"))]
pub(crate) struct OwnerSupplySource {
    pub(crate) source_id: String,
    pool_id: String,
    provider: String,
    route_provider: Option<String>,
    zero_provider_tariff: bool,
    max_request_micro_usd: Option<u64>,
    /// Ceilings Core currently enforces, in micro-USD as published; projected
    /// to USD below and never serialized in micro units.
    #[serde(default, rename(deserialize = "dailyCapMicroUsd"), skip_serializing)]
    daily_cap_micro_usd: Option<u64>,
    #[serde(default, rename(deserialize = "monthlyCapMicroUsd"), skip_serializing)]
    monthly_cap_micro_usd: Option<u64>,
    #[serde(skip_deserializing)]
    live_daily_cap_usd: Option<f64>,
    #[serde(skip_deserializing)]
    live_monthly_cap_usd: Option<f64>,
    source_kind: SourceKind,
    display_name: String,
    #[serde(deserialize_with = "deserialize_secret_hint")]
    secret_hint: String,
    models: Vec<String>,
    hard_cap_amount: f64,
    observed_cap_amount: Option<f64>,
    used_in_window: f64,
    hard_cap_rpm: Option<u64>,
    max_concurrency: u64,
    priority: i64,
    status: SourceStatus,
    cooldown_until: Option<DateTime<Utc>>,
    last_429_at: Option<DateTime<Utc>>,
    window_reset_at: Option<DateTime<Utc>>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum PoolUnit {
    Ru,
    Usd,
    Rpm,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum PoolRole {
    Primary,
    FallbackFree,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum SourceKind {
    ApiKey,
    Subscription,
    FreeUpstream,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum RoutingStrategy {
    LeastUsed,
    FillFirst,
    PriorityOrder,
    RoundRobin,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum WindowKind {
    #[serde(rename = "5h")]
    FiveHours,
    #[serde(rename = "24h")]
    Day,
    #[serde(rename = "7d")]
    Week,
    #[serde(rename = "30d")]
    Month,
    Unlimited,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum SourceStatus {
    Healthy,
    Degraded,
    Cooldown,
    Exhausted,
    AuthExpired,
    Paused,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum OvercommitState {
    Guaranteed,
    PooledOk,
    OverTarget,
}

impl From<AccountQuotasReadError> for OwnerSupplyDashboardError {
    fn from(error: AccountQuotasReadError) -> Self {
        match error {
            AccountQuotasReadError::NotConfigured => Self::NotConfigured,
            AccountQuotasReadError::Unavailable => Self::Unavailable,
        }
    }
}

/// Fetches Core telemetry without falling back to draft or historical Postgres rows.
/// Call only after authorizing the owner read; no browser credential is forwarded.
/// `core` is the client built once at startup (owner router state), never per request.
pub(crate) async fn fetch_owner_supply_dashboard(
    core: Result<&OmniRouteCoreClient, AccountQuotasReadError>,
) -> Result<OwnerSupplyDashboard, OwnerSupplyDashboardError> {
    fetch_dashboard(core?).await
}

/// The caller must authorize and durably audit the read before contacting Core.
pub(crate) async fn overlay_owner_supply_dashboard(
    local: Value,
    core: Result<&OmniRouteCoreClient, AccountQuotasReadError>,
) -> Value {
    apply_owner_supply_telemetry(local, fetch_owner_supply_dashboard(core).await)
}

const POOL_TELEMETRY_FIELDS: &[&str] = &["healthy_sources", "fallback_requests_24h", "capacity"];
const SOURCE_TELEMETRY_FIELDS: &[&str] = &[
    "observed_cap_amount",
    "used_in_window",
    "cooldown_until",
    "last_429_at",
    "window_reset_at",
    "live_hard_cap_amount",
    "live_daily_cap_usd",
    "live_monthly_cap_usd",
];

fn apply_owner_supply_telemetry(
    mut local: Value,
    snapshot: Result<OwnerSupplyDashboard, OwnerSupplyDashboardError>,
) -> Value {
    let Some(root) = local.as_object_mut() else {
        return json!({ "pools": [], "telemetry_state": "unavailable" });
    };
    root.remove("generated_at");
    root.remove("total_fallback_requests_24h");
    if let Some(pools) = root.get_mut("pools").and_then(Value::as_array_mut) {
        for pool in pools {
            mark_config_only(pool, POOL_TELEMETRY_FIELDS);
            if let Some(pool) = pool.as_object_mut() {
                pool.remove("assigned_accounts");
                if let Some(sources) = pool.get_mut("sources").and_then(Value::as_array_mut) {
                    for source in sources {
                        mark_config_only(source, SOURCE_TELEMETRY_FIELDS);
                    }
                }
            }
        }
    }
    let state = match snapshot {
        Ok(snapshot) => {
            if apply_live_dashboard(root, snapshot).is_some() {
                "live"
            } else {
                "unavailable"
            }
        }
        Err(OwnerSupplyDashboardError::NotConfigured) => "not_configured",
        Err(OwnerSupplyDashboardError::Unavailable) => "unavailable",
    };
    root.insert("telemetry_state".to_owned(), state.into());
    local
}

fn mark_config_only(row: &mut Value, fields: &[&str]) {
    if let Some(row) = row.as_object_mut() {
        for field in fields {
            row.remove(*field);
        }
        row.insert("telemetry_live".to_owned(), false.into());
    }
}

fn apply_live_dashboard(
    root: &mut Map<String, Value>,
    snapshot: OwnerSupplyDashboard,
) -> Option<()> {
    let Value::Object(mut core) = serde_json::to_value(snapshot).ok()? else {
        return None;
    };
    let Value::Array(core_pools) = core.remove("pools")? else {
        return None;
    };
    let pools = root.get_mut("pools")?.as_array_mut()?;
    let matches = match_rows(pools, &core_pools, "pool_id");
    // Do not attach measurements to a differently configured unit or window.
    if core_pools.iter().zip(&matches).any(|(core, index)| {
        index.is_some_and(|i| {
            !pools[i]["sources"].is_array()
                || ["unit", "window_kind", "pool_kind", "pool_role"]
                    .iter()
                    .any(|&field| pools[i][field] != core[field])
        })
    }) {
        return None;
    }

    for (mut core_pool, local_index) in core_pools.into_iter().zip(matches) {
        let Value::Array(mut core_sources) = core_pool["sources"].take() else {
            return None;
        };
        for source in &mut core_sources {
            source["telemetry_live"] = true.into();
            source["live_hard_cap_amount"] = source["hard_cap_amount"].clone();
        }
        if let Some(i) = local_index {
            let pool = &mut pools[i];
            apply_telemetry_fields(pool, &mut core_pool, POOL_TELEMETRY_FIELDS);
            if let Some(sources) = pool["sources"].as_array_mut() {
                let matches = match_rows(sources, &core_sources, "source_id");
                for (mut core_source, local_index) in core_sources.into_iter().zip(matches) {
                    if let Some(j) = local_index {
                        let source = &mut sources[j];
                        apply_telemetry_fields(source, &mut core_source, SOURCE_TELEMETRY_FIELDS);
                        source["status"] = core_source["status"].take();
                    } else {
                        sources.push(core_source);
                    }
                }
            }
        } else {
            core_pool["telemetry_live"] = true.into();
            core_pool["sources"] = Value::Array(core_sources);
            pools.push(core_pool);
        }
    }
    root.extend(core);
    Some(())
}

fn match_rows(local: &[Value], core: &[Value], id: &str) -> Vec<Option<usize>> {
    let positions: HashMap<_, _> = local
        .iter()
        .enumerate()
        .filter_map(|(i, row)| Some((row.get(id)?.as_str()?, i)))
        .collect();
    core.iter()
        .map(|row| positions.get(row.get(id)?.as_str()?).copied())
        .collect()
}

fn apply_telemetry_fields(local: &mut Value, core: &mut Value, fields: &[&str]) {
    for &field in fields {
        local[field] = core[field].take();
    }
    local["telemetry_live"] = true.into();
}

async fn fetch_dashboard(
    client: &OmniRouteCoreClient,
) -> Result<OwnerSupplyDashboard, OwnerSupplyDashboardError> {
    // The existing Core client owns the credential, timeout and no-redirect policy.
    let response = client
        .authenticated_request(Method::GET, DASHBOARD_PATH)
        .ok_or(OwnerSupplyDashboardError::NotConfigured)?
        .header(CACHE_CONTROL, "no-cache, no-store")
        .send()
        .await
        .map_err(|_| OwnerSupplyDashboardError::Unavailable)?;
    if response.status() != StatusCode::OK {
        return Err(OwnerSupplyDashboardError::Unavailable);
    }
    let body = response
        .bytes()
        .await
        .map_err(|_| OwnerSupplyDashboardError::Unavailable)?;
    decode_dashboard(&body)
}

fn decode_dashboard(body: &[u8]) -> Result<OwnerSupplyDashboard, OwnerSupplyDashboardError> {
    let mut core: CoreDashboard =
        serde_json::from_slice(body).map_err(|_| OwnerSupplyDashboardError::Unavailable)?;
    for pool in &mut core.pools {
        if matches!(pool.unit, PoolUnit::Usd) {
            // The percentage safety buffer can produce fractional microdollars, even
            // though the configured USD caps and accounting inputs are integers.
            let capacity = &mut pool.capacity;
            capacity.raw_cap /= MICRO_USD_PER_DOLLAR;
            capacity.effective_cap /= MICRO_USD_PER_DOLLAR;
            capacity.used /= MICRO_USD_PER_DOLLAR;
            capacity.remaining /= MICRO_USD_PER_DOLLAR;
            capacity.allocated /= MICRO_USD_PER_DOLLAR;
            for source in &mut pool.sources {
                source.hard_cap_amount /= MICRO_USD_PER_DOLLAR;
                if let Some(observed) = &mut source.observed_cap_amount {
                    *observed /= MICRO_USD_PER_DOLLAR;
                }
                source.used_in_window /= MICRO_USD_PER_DOLLAR;
            }
        }
        for source in &mut pool.sources {
            let windows = [source.daily_cap_micro_usd, source.monthly_cap_micro_usd];
            if windows
                .iter()
                .flatten()
                .any(|&micro| micro == 0 || micro > MAX_SAFE_INTEGER)
            {
                return Err(OwnerSupplyDashboardError::Unavailable);
            }
            // Only USD pools have window ceilings; anything else is not a known value.
            let usd = |micro: Option<u64>| {
                micro
                    .filter(|_| matches!(pool.unit, PoolUnit::Usd))
                    .map(|micro| micro as f64 / MICRO_USD_PER_DOLLAR)
            };
            source.live_daily_cap_usd = usd(source.daily_cap_micro_usd);
            source.live_monthly_cap_usd = usd(source.monthly_cap_micro_usd);
        }
    }
    Ok(OwnerSupplyDashboard {
        pools: core.pools,
        total_fallback_requests_24h: core.total_fallback_requests_24h,
        free_fallback_pool_id: core.free_fallback_pool_id,
        generated_at: core.generated_at,
    })
}

fn deserialize_secret_hint<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: Deserializer<'de>,
{
    let hint = String::deserialize(deserializer)?;
    let bytes = hint.as_bytes();
    let masked_key = bytes.len() == 13
        && &bytes[6..9] == b"..."
        && bytes[..6]
            .iter()
            .chain(&bytes[9..])
            .all(|byte| byte.is_ascii_alphanumeric() || b"-_/+=".contains(byte));
    Ok(
        if masked_key || matches!(hint.as_str(), "unset" | "***" | "oauth:***" | "free:***") {
            hint
        } else {
            "***".to_owned()
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::service::inference_keys::OmniRouteCoreConfig;

    fn core_pool(unit: &str) -> Value {
        json!({
            "poolId": format!("pool_{unit}"),
            "name": "Example supply",
            "poolRole": "primary",
            "poolKind": "api_key",
            "unit": unit,
            "windowKind": "24h",
            "routingStrategy": "least_used",
            "targetOvercommitPct": 120,
            "safeBufferPct": 25,
            "fallbackPoolId": "pool_free_models",
            "fallbackOnUserQuota": true,
            "fallbackOnPoolExhausted": true,
            "fallbackOn429": false,
            "softRpmPerUser": null,
            "enabled": true,
            "healthySources": 1,
            "fallbackRequests24h": 3,
            "capacity": {
                "rawCap": 1_000_001,
                "effectiveCap": 750_000.75,
                "used": 125_000,
                "remaining": 605_000.75,
                "allocated": 900_000,
                "overcommitPct": 120,
                "overcommitState": "pooled_ok"
            },
            "sources": [{
                "sourceId": "source-1",
                "poolId": format!("pool_{unit}"),
                "provider": "openai_api",
                "routeProvider": "openai",
                "zeroProviderTariff": false,
                "maxRequestMicroUsd": 75_000,
                "sourceKind": "api_key",
                "displayName": "Example key",
                "secretHint": "sk-exa...9xyz",
                "models": ["example-model"],
                "hardCapAmount": 2_000_000,
                "observedCapAmount": 1_000_001,
                "usedInWindow": 125_000,
                "hardCapRpm": 100,
                "maxConcurrency": 4,
                "priority": 3,
                "status": "healthy",
                "cooldownUntil": null,
                "last429At": "2026-12-20T01:00:00.000Z",
                "windowResetAt": "2026-12-22T01:00:00.000Z"
            }]
        })
    }

    fn core_dashboard(pools: &[Value]) -> Value {
        json!({
            "pools": pools,
            "totalFallbackRequests24h": 3,
            "freeFallbackPoolId": "pool_free_models",
            "generatedAt": "2026-12-21T01:00:00.123Z"
        })
    }

    fn decode(value: &Value) -> Result<OwnerSupplyDashboard, OwnerSupplyDashboardError> {
        decode_dashboard(&serde_json::to_vec(value).unwrap())
    }

    #[test]
    fn converts_only_usd_amounts_and_preserves_sub_micro_capacity() {
        let mut ru = core_pool("ru");
        ru["capacity"]["used"] = json!(2.75);
        let converted = decode(&core_dashboard(&[core_pool("usd"), ru, core_pool("rpm")])).unwrap();
        let usd = &converted.pools[0];
        assert_eq!(usd.capacity.raw_cap, 1.000_001);
        assert_eq!(usd.capacity.effective_cap, 0.750_000_75);
        assert_eq!(usd.capacity.used, 0.125);
        assert_eq!(usd.capacity.remaining, 0.605_000_75);
        assert_eq!(usd.capacity.allocated, 0.9);
        assert_eq!(usd.sources[0].hard_cap_amount, 2.0);
        assert_eq!(usd.sources[0].observed_cap_amount, Some(1.000_001));
        assert_eq!(usd.sources[0].used_in_window, 0.125);
        assert_eq!(usd.sources[0].max_request_micro_usd, Some(75_000));
        assert_eq!(usd.sources[0].hard_cap_rpm, Some(100));
        assert_eq!(converted.pools[1].capacity.used, 2.75);
        assert_eq!(converted.pools[2].sources[0].used_in_window, 125_000.0);
    }

    #[test]
    fn projects_live_counts_and_timestamp_and_drops_private_fields() {
        let mut pool = core_pool("usd");
        pool["assignedAccounts"] = json!(9);
        pool["sources"][0]["inFlight"] = json!(5);
        pool["sources"][0]["secretPlaintext"] = json!("not-for-the-browser");
        let mut dashboard = core_dashboard(&[pool]);
        dashboard["managementToken"] = json!("not-for-the-browser");
        let output = serde_json::to_value(decode(&dashboard).unwrap()).unwrap();
        let pool = &output["pools"][0];
        assert_eq!(output["generated_at"], "2026-12-21T01:00:00.123Z");
        assert_eq!(output["total_fallback_requests_24h"], 3);
        assert_eq!(pool["healthy_sources"], 1);
        assert_eq!(pool["fallback_requests_24h"], 3);
        assert_eq!(pool["sources"][0]["secret_hint"], "sk-exa...9xyz");
        assert_eq!(pool["sources"][0]["last_429_at"], "2026-12-20T01:00:00Z");
        assert!(pool.get("assigned_accounts").is_none());
        assert!(pool["sources"][0].get("in_flight").is_none());
        assert!(!output.to_string().contains("not-for-the-browser"));
    }

    #[test]
    fn only_emits_masked_secret_hints() {
        let mut pool = core_pool("usd");
        for (hint, expected) in [
            ("oauth:***", "oauth:***"),
            ("free:***", "free:***"),
            ("unset", "unset"),
            ("sk-proj-plaintext-secret", "***"),
            ("abcdef...lastTRAILINGSECRET", "***"),
        ] {
            pool["sources"][0]["secretHint"] = json!(hint);
            let result = decode(&core_dashboard(std::slice::from_ref(&pool))).unwrap();
            assert_eq!(result.pools[0].sources[0].secret_hint, expected);
        }
    }

    #[test]
    fn invalid_or_incomplete_payload_is_unavailable() {
        let dashboard = core_dashboard(&[core_pool("usd")]);
        assert_eq!(
            decode_dashboard(b"{broken").err(),
            Some(OwnerSupplyDashboardError::Unavailable)
        );
        for (path, replacement) in [
            ("/generatedAt", json!("not a timestamp")),
            ("/pools/0/unit", json!("unknown-unit")),
            ("/pools/0/capacity/used", json!("125000")),
            ("/pools/0/healthySources", json!(-1)),
        ] {
            let mut invalid = dashboard.clone();
            *invalid.pointer_mut(path).unwrap() = replacement;
            assert_eq!(
                decode(&invalid).err(),
                Some(OwnerSupplyDashboardError::Unavailable),
                "{path}"
            );
        }
        let mut incomplete = dashboard;
        incomplete.as_object_mut().unwrap().remove("generatedAt");
        assert_eq!(
            decode(&incomplete).err(),
            Some(OwnerSupplyDashboardError::Unavailable)
        );
    }

    fn local_catalog() -> Value {
        json!({
            "generated_at": "2026-12-21T01:04:00.000Z",
            "total_fallback_requests_24h": 100,
            "free_fallback_pool_id": "pool_free_models",
            "pools": [{
                "pool_id": "pool_usd",
                "name": "Edited in Macro",
                "unit": "usd",
                "window_kind": "24h",
                "pool_kind": "api_key",
                "pool_role": "primary",
                "healthy_sources": 9,
                "assigned_accounts": 2,
                "capacity": { "raw_cap": 99 },
                "sources": [{
                    "source_id": "source-1",
                    "pool_id": "pool_usd",
                    "hard_cap_amount": 99,
                    "secret_hint": "macro-...hint",
                    "used_in_window": 999,
                    "observed_cap_amount": 100
                }, {
                    "source_id": "draft-source",
                    "pool_id": "pool_usd",
                    "hard_cap_amount": 8,
                    "used_in_window": 7,
                    "observed_cap_amount": 50
                }]
            }, {
                "pool_id": "draft-pool",
                "unit": "usd",
                "healthy_sources": 1,
                "capacity": { "raw_cap": 10 },
                "sources": []
            }]
        })
    }

    #[test]
    fn overlay_keeps_core_capacity_and_local_configuration_separate() {
        let snapshot = decode(&core_dashboard(&[core_pool("usd"), core_pool("rpm")])).unwrap();
        let output = apply_owner_supply_telemetry(local_catalog(), Ok(snapshot));
        let pool = &output["pools"][0];
        let source = &pool["sources"][0];
        let draft_source = &pool["sources"][1];
        let draft_pool = &output["pools"][1];

        assert_eq!(output["telemetry_state"], "live");
        assert_eq!(output["generated_at"], "2026-12-21T01:00:00.123Z");
        assert_eq!(output["total_fallback_requests_24h"], 3);
        assert_eq!(pool["telemetry_live"], true);
        assert_eq!(pool["name"], "Edited in Macro");
        assert_eq!(pool["capacity"]["raw_cap"], 1.000_001);
        assert_eq!(pool["healthy_sources"], 1);
        assert!(pool.get("assigned_accounts").is_none());

        assert_eq!(source["telemetry_live"], true);
        assert_eq!(source["used_in_window"], 0.125);
        assert_eq!(source["hard_cap_amount"], 99);
        assert_eq!(source["live_hard_cap_amount"], 2.0);
        assert_eq!(source["secret_hint"], "macro-...hint");
        assert_eq!(draft_source["telemetry_live"], false);
        assert_eq!(draft_source["hard_cap_amount"], 8);
        assert!(draft_source.get("used_in_window").is_none());
        assert!(draft_source.get("observed_cap_amount").is_none());

        assert_eq!(draft_pool["telemetry_live"], false);
        assert!(draft_pool.get("capacity").is_none());
        assert!(draft_pool.get("healthy_sources").is_none());
        assert_eq!(output["pools"][2]["pool_id"], "pool_rpm");
        assert_eq!(output["pools"][2]["sources"][0]["telemetry_live"], true);
    }

    #[test]
    fn overlay_never_publishes_local_telemetry_when_core_is_missing_or_incompatible() {
        let mut incompatible = core_pool("rpm");
        incompatible["poolId"] = json!("pool_usd");
        incompatible["sources"][0]["poolId"] = json!("pool_usd");
        for (result, state) in [
            (
                Err(OwnerSupplyDashboardError::NotConfigured),
                "not_configured",
            ),
            (Err(OwnerSupplyDashboardError::Unavailable), "unavailable"),
            (decode(&core_dashboard(&[incompatible])), "unavailable"),
        ] {
            let output = apply_owner_supply_telemetry(local_catalog(), result);
            let pool = &output["pools"][0];
            assert_eq!(output["telemetry_state"], state);
            assert!(output.get("generated_at").is_none());
            assert!(output.get("total_fallback_requests_24h").is_none());
            assert_eq!(pool["telemetry_live"], false);
            assert!(pool.get("capacity").is_none());
            assert_eq!(pool["sources"][0]["hard_cap_amount"], 99);
            assert!(pool["sources"][0].get("observed_cap_amount").is_none());
        }
    }

    #[test]
    fn projects_known_window_ceilings_in_usd_and_never_guesses() {
        let mut usd = core_pool("usd");
        usd["sources"][0]["dailyCapMicroUsd"] = json!(12_500_000);
        usd["sources"][0]["monthlyCapMicroUsd"] = Value::Null;
        let mut rpm = core_pool("rpm");
        rpm["sources"][0]["dailyCapMicroUsd"] = json!(5);
        let output = apply_owner_supply_telemetry(
            local_catalog(),
            Ok(decode(&core_dashboard(&[usd, rpm])).unwrap()),
        );
        let source = &output["pools"][0]["sources"][0];
        assert_eq!(source["live_daily_cap_usd"], 12.5);
        assert_eq!(source["live_monthly_cap_usd"], Value::Null);
        assert!(source.get("daily_cap_micro_usd").is_none());
        assert!(source.get("dailyCapMicroUsd").is_none());
        // Not a spend unit: not a known ceiling.
        assert_eq!(
            output["pools"][2]["sources"][0]["live_daily_cap_usd"],
            Value::Null
        );

        // Older Core without the keys still decodes; values stay unknown.
        let old = decode(&core_dashboard(&[core_pool("usd")])).unwrap();
        assert_eq!(old.pools[0].sources[0].live_daily_cap_usd, None);

        // Outside the published contract: the whole snapshot is unavailable.
        for bad in [
            json!(0),
            json!(9_007_199_254_740_992_u64),
            json!(1.5),
            json!(-1),
        ] {
            let mut pool = core_pool("usd");
            pool["sources"][0]["dailyCapMicroUsd"] = bad.clone();
            assert_eq!(
                decode(&core_dashboard(&[pool])).err(),
                Some(OwnerSupplyDashboardError::Unavailable),
                "{bad}"
            );
        }

        // Without live telemetry no local value masquerades as enforced.
        let mut local = local_catalog();
        local["pools"][0]["sources"][0]["live_daily_cap_usd"] = json!(1);
        let output =
            apply_owner_supply_telemetry(local, Err(OwnerSupplyDashboardError::Unavailable));
        assert!(
            output["pools"][0]["sources"][0]
                .get("live_daily_cap_usd")
                .is_none()
        );
    }

    #[tokio::test]
    async fn startup_core_state_is_reported_without_building_a_client() {
        for (core, expected) in [
            (
                AccountQuotasReadError::NotConfigured,
                OwnerSupplyDashboardError::NotConfigured,
            ),
            (
                AccountQuotasReadError::Unavailable,
                OwnerSupplyDashboardError::Unavailable,
            ),
        ] {
            assert_eq!(
                fetch_owner_supply_dashboard(Err(core)).await.err(),
                Some(expected)
            );
        }
    }

    #[tokio::test]
    async fn missing_bearer_is_not_configured() {
        let client =
            OmniRouteCoreClient::new(OmniRouteCoreConfig::new("http://127.0.0.1:1", "")).unwrap();
        assert_eq!(
            fetch_dashboard(&client).await.err(),
            Some(OwnerSupplyDashboardError::NotConfigured)
        );
    }
}
