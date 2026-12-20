//! Owner capacity forecast (U11; R40, R55-R60; AE12, AE13).
//!
//! Demand is built from U9 per-operation facts
//! (`owner_reporting_query_log`), never from the history of successful
//! charges: accepted operations plus unique eligible attempts rejected for
//! lack of capacity over the last 28 full days (R57). Client retries,
//! policy violations and exhausted personal quotas are excluded; unknown
//! durations or tokens are marked as estimates, never silently zeroed.
//!
//! People demand (operations) and provider load (pool calls) are separate
//! numbers: 80 operations with 20 extra attempts in the same minute is 100
//! pool calls, not 80 and not 180. Demand rejected before sending is counted
//! separately and never mixed into served attempts.
//!
//! Recommendations (R58): a separate class takes the target percentile of
//! its demand scaled once by growth and headroom, rounded up. A shared pool
//! combines the per-minute series, serves subscribers first every minute and
//! searches the smallest integer pool size meeting both coverage targets.
//! Growth and headroom are applied exactly once, to demand, before combining.
//!
//! Unknown is never zero: missing availability, unknown route price or an
//! unlimited right yields `None`, a scenario range and a coverage share
//! instead of a fabricated point number (R60, AE13).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{PgConnection, Row};

use super::owner_change::ChangeError;
use super::owner_reporting::{ALLOWED_SOURCES, ReportingError, SourceGap, start_of_utc_day};

#[cfg(test)]
mod test;

// ---------------------------------------------------------------------------
// Vocabulary and window (R56, R57)
// ---------------------------------------------------------------------------

/// Demand history depth: last N full days, R57.
pub const DEMAND_WINDOW_DAYS: i64 = 28;
/// Minute buckets in the full window (28 * 24 * 60).
pub const WINDOW_MINUTES: usize = 40_320;

/// Default coverage targets, R56: 99% of subscriber demand intervals,
/// 95% of free demand intervals.
pub const DEFAULT_SUBSCRIBER_TARGET_PCT: f64 = 99.0;
pub const DEFAULT_FREE_TARGET_PCT: f64 = 95.0;
/// Neutral growth / headroom: demand as observed.
pub const DEFAULT_GROWTH_FACTOR: f64 = 1.0;
pub const DEFAULT_HEADROOM_SHARE: f64 = 0.0;

/// Query-log result meaning provider-side capacity refusal (R57, R45).
/// `refused_quota` is personal-quota exhaustion and `refused_policy` is a
/// policy ban: both are excluded from demand, never counted as capacity
/// pressure.
pub const RESULT_CAPACITY_DENIED: &str = "refused_provider";
pub const RESULT_EXCLUDED_POLICY: &str = "refused_policy";
pub const RESULT_EXCLUDED_QUOTA: &str = "refused_quota";
/// Results that reached (or would have reached) the provider.
const RESULT_ACCEPTED: &[&str] = &["ok", "error", "cancelled"];

/// Subscriber-default plan tiers, mirroring the directory subscription check
/// (`premium` / `business` / `max` count as subscribed).
pub const SUBSCRIBED_DEFAULT_TIERS: &[&str] = &["premium", "business", "max"];

/// Demand class of one per-minute bucket.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DemandClass {
    Subscriber,
    Free,
}

fn class_from_str(raw: &str) -> DemandClass {
    if raw == "subscriber" {
        DemandClass::Subscriber
    } else {
        DemandClass::Free
    }
}

/// How one query-log result enters the demand model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpClass {
    /// Reached the provider (or was accepted before cancel): one operation
    /// of people demand, `attempts` provider calls.
    Accepted,
    /// Eligible attempt rejected before sending for lack of capacity:
    /// separate demand line, estimated cost of one call each.
    CapacityDenied,
    /// Client retry accounting is carried by `attempts`, policy and personal
    /// quota refusals are not capacity demand at all.
    Excluded,
}

/// Classify a raw `owner_reporting_query_log.result` value. Unknown values
/// are excluded: an unrecognized refusal must never inflate demand.
pub fn classify_result(result: &str) -> OpClass {
    if result == RESULT_CAPACITY_DENIED {
        OpClass::CapacityDenied
    } else if RESULT_ACCEPTED.contains(&result) {
        OpClass::Accepted
    } else {
        OpClass::Excluded
    }
}

/// Last `DEMAND_WINDOW_DAYS` full days ending at local midnight: `(start, end)`
/// with `end` = start of today (UTC) and `start` = `end` - 28 days.
pub fn demand_window_28d(now: DateTime<Utc>) -> (DateTime<Utc>, DateTime<Utc>) {
    let end = start_of_utc_day(now);
    let start = end - chrono::Duration::days(DEMAND_WINDOW_DAYS);
    (start, end)
}

// ---------------------------------------------------------------------------
// Per-minute demand (R57)
// ---------------------------------------------------------------------------

/// One minute of pool demand, per class.
#[derive(Debug, Clone, PartialEq)]
pub struct MinuteDemand {
    pub minute: DateTime<Utc>,
    pub class: DemandClass,
    /// Distinct accepted operation ids in this minute (people demand).
    pub accepted_ops: u64,
    /// Provider attempts spent on accepted operations (`SUM(attempts)`).
    /// Client retries live here, counted once each, never as new operations.
    pub provider_attempts: u64,
    /// Distinct operation ids rejected before sending for lack of capacity.
    pub denied_capacity_ops: u64,
    /// True when any duration in this minute is unknown (latency NULL):
    /// concurrency derived from it is an estimate.
    pub estimated: bool,
    /// Mean provider latency over attempts with known latency, seconds.
    /// `None` when no attempt in this minute reported latency.
    pub avg_latency_secs: Option<f64>,
    pub tokens_in_sum: u64,
    pub tokens_out_sum: u64,
}

impl MinuteDemand {
    /// Provider pool calls in this minute: real attempts plus one estimated
    /// call per capacity-denied operation. 80 operations with 20 retries in
    /// the same minute give 100 pool calls.
    pub fn pool_calls(&self) -> u64 {
        self.provider_attempts
            .saturating_add(self.denied_capacity_ops)
    }

    /// People demand in operations: accepted plus denied-before-send.
    pub fn people_ops(&self) -> u64 {
        self.accepted_ops.saturating_add(self.denied_capacity_ops)
    }

    /// Estimated simultaneous calls in this minute. Known mean latency
    /// spreads attempts over the minute; unknown latency conservatively
    /// assumes full overlap and is flagged as estimated.
    pub fn concurrency(&self) -> (u64, bool) {
        concurrency_from_rate(self.pool_calls(), self.avg_latency_secs)
    }
}

/// Estimated simultaneous calls from a per-minute attempt count.
/// `Some(latency)` spreads attempts evenly; `None` assumes full overlap and
/// reports the figure as estimated.
pub fn concurrency_from_rate(attempts_per_min: u64, avg_latency_secs: Option<f64>) -> (u64, bool) {
    match avg_latency_secs {
        Some(lat) if lat.is_finite() && lat >= 0.0 => {
            ((attempts_per_min as f64 * lat / 60.0).ceil() as u64, false)
        }
        _ => (attempts_per_min, true),
    }
}

/// Peak overlap of attempts given per-attempt start offsets (seconds) and
/// durations. Half-open intervals `[start, start + duration)`: an attempt
/// ending exactly when another starts does not overlap it.
pub fn peak_overlap(starts_secs: &[f64], durations_secs: &[f64]) -> u64 {
    debug_assert_eq!(starts_secs.len(), durations_secs.len());
    let mut events: Vec<(f64, i32)> = Vec::with_capacity(starts_secs.len() * 2);
    for (start, duration) in starts_secs.iter().zip(durations_secs.iter()) {
        if !start.is_finite() || !duration.is_finite() || *duration <= 0.0 {
            continue;
        }
        events.push((*start, 1));
        events.push((*start + duration, -1));
    }
    events.sort_by(|a, b| {
        a.0.partial_cmp(&b.0)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.1.cmp(&b.1))
    });
    let mut current = 0u64;
    let mut peak = 0u64;
    for (_, delta) in events {
        if delta > 0 {
            current += 1;
            peak = peak.max(current);
        } else {
            current = current.saturating_sub(1);
        }
    }
    peak
}

// ---------------------------------------------------------------------------
// Percentile, separate recommendation (R58)
// ---------------------------------------------------------------------------

/// Rank-up percentile over ascending values: element with rank
/// `ceil(pct/100 * n)`, 1-based. `None` for empty input or `pct` outside
/// `(0, 100]`.
pub fn percentile_ceil(sorted_asc: &[u64], pct: f64) -> Option<u64> {
    if sorted_asc.is_empty() || !pct.is_finite() || pct <= 0.0 || pct > 100.0 {
        return None;
    }
    let rank = ((pct / 100.0 * sorted_asc.len() as f64).ceil() as usize).max(1);
    sorted_asc.get(rank.min(sorted_asc.len()) - 1).copied()
}

/// Separate-class recommendation (R58): target percentile scaled once by
/// growth and headroom, rounded up. AE12: `recommend_separate(80, 1.25,
/// 0.20) == 120`.
pub fn recommend_separate(
    target: u64,
    growth_factor: f64,
    headroom_share: f64,
) -> Result<u64, ReportingError> {
    if !growth_factor.is_finite() || growth_factor <= 0.0 || growth_factor > 100.0 {
        return Err(ReportingError::InvalidInput(
            "growth_factor must be within (0, 100]".to_owned(),
        ));
    }
    if !headroom_share.is_finite() || headroom_share < 0.0 || headroom_share > 9.0 {
        return Err(ReportingError::InvalidInput(
            "headroom_share must be within [0, 9]".to_owned(),
        ));
    }
    if target == 0 {
        return Ok(0);
    }
    let scaled = target as f64 * growth_factor * (1.0 + headroom_share);
    if scaled > u64::MAX as f64 {
        return Err(ReportingError::InvalidInput(
            "recommendation overflows u64".to_owned(),
        ));
    }
    Ok(scaled.ceil() as u64)
}

fn scale_once(value: u64, growth_factor: f64, headroom_share: f64) -> u64 {
    if value == 0 {
        return 0;
    }
    let scaled = value as f64 * growth_factor * (1.0 + headroom_share);
    if scaled >= u64::MAX as f64 {
        return u64::MAX;
    }
    scaled.ceil() as u64
}

/// Pad a series to `expected_len` with its own peak for the upper scenario
/// bound (R60): missing intervals are assumed to look like the observed
/// peak, never like zero demand. Longer series are kept as-is.
pub fn pad_with_peak(series: &[u64], expected_len: usize) -> Vec<u64> {
    if series.len() >= expected_len {
        return series.to_vec();
    }
    let peak = series.iter().copied().max().unwrap_or(0);
    let mut out = series.to_vec();
    out.resize(expected_len, peak);
    out
}

/// Point-plus-range assessment of one demand series against a coverage
/// target. `scenario` is true whenever the observed interval count falls
/// short of the window: the point comes from observed demand, the upper edge
/// assumes gaps looked like the peak. No observations at all means no
/// numbers, not zeros (R60).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DemandAssessment {
    pub target: Option<u64>,
    pub recommended: Option<u64>,
    pub recommended_upper: Option<u64>,
    pub observed_intervals: usize,
    pub expected_intervals: usize,
    /// Share of expected intervals actually observed, 0.0..=1.0.
    pub history_coverage: f64,
    pub scenario: bool,
}

pub fn assess_separate(
    demand: &[u64],
    expected_intervals: usize,
    growth_factor: f64,
    headroom_share: f64,
    target_pct: f64,
) -> Result<DemandAssessment, ReportingError> {
    if !target_pct.is_finite() || target_pct <= 0.0 || target_pct > 100.0 {
        return Err(ReportingError::InvalidInput(
            "coverage target must be within (0, 100]".to_owned(),
        ));
    }
    let mut sorted = demand.to_vec();
    sorted.sort_unstable();
    let target = percentile_ceil(&sorted, target_pct);
    let recommended = target
        .map(|value| recommend_separate(value, growth_factor, headroom_share))
        .transpose()?;
    let recommended_upper = if demand.is_empty() {
        None
    } else {
        let mut padded = pad_with_peak(&sorted, expected_intervals.max(sorted.len()));
        padded.sort_unstable();
        percentile_ceil(&padded, target_pct)
            .map(|value| recommend_separate(value, growth_factor, headroom_share))
            .transpose()?
    };
    let history_coverage = if expected_intervals == 0 {
        1.0
    } else {
        (demand.len().min(expected_intervals) as f64) / (expected_intervals as f64)
    };
    Ok(DemandAssessment {
        target,
        recommended,
        recommended_upper,
        observed_intervals: demand.len(),
        expected_intervals,
        history_coverage,
        scenario: history_coverage < 1.0,
    })
}

// ---------------------------------------------------------------------------
// Shared pool: subscriber priority + minimal integer search (R58)
// ---------------------------------------------------------------------------

/// Coverage targets plus single-application growth/headroom for a shared pool.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CoverageTargets {
    pub subscriber_pct: f64,
    pub free_pct: f64,
    pub growth_factor: f64,
    pub headroom_share: f64,
}

impl CoverageTargets {
    /// R56 defaults: 99% subscribers, 95% free, no growth, no headroom.
    pub fn defaults() -> Self {
        Self {
            subscriber_pct: DEFAULT_SUBSCRIBER_TARGET_PCT,
            free_pct: DEFAULT_FREE_TARGET_PCT,
            growth_factor: DEFAULT_GROWTH_FACTOR,
            headroom_share: DEFAULT_HEADROOM_SHARE,
        }
    }

    fn validate(&self) -> Result<(), ReportingError> {
        for (name, pct) in [
            ("subscriber_pct", self.subscriber_pct),
            ("free_pct", self.free_pct),
        ] {
            if !pct.is_finite() || pct <= 0.0 || pct > 100.0 {
                return Err(ReportingError::InvalidInput(format!(
                    "{name} must be within (0, 100]"
                )));
            }
        }
        if !self.growth_factor.is_finite()
            || self.growth_factor <= 0.0
            || self.growth_factor > 100.0
        {
            return Err(ReportingError::InvalidInput(
                "growth_factor must be within (0, 100]".to_owned(),
            ));
        }
        if !self.headroom_share.is_finite()
            || self.headroom_share < 0.0
            || self.headroom_share > 9.0
        {
            return Err(ReportingError::InvalidInput(
                "headroom_share must be within [0, 9]".to_owned(),
            ));
        }
        Ok(())
    }
}

/// Minimal shared-pool recommendation with its proof.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SharedRecommendation {
    pub pool_size: u64,
    pub subscriber_coverage: f64,
    pub free_coverage: f64,
    /// False when both series are all-zero/empty: there is no positive
    /// demand to break a target with.
    pub demand_positive: bool,
    /// True when `pool_size - 1` violates at least one target (and
    /// `pool_size > 0` with positive demand): the minimum is tight.
    pub minus_one_violates: bool,
}

/// Coverage of each class at pool size `pool`: subscribers are served first
/// every minute, free users get the remainder. Coverage is measured over
/// minutes with positive demand of that class; a class with no demand
/// minutes is vacuously fully covered.
pub fn coverage_at(sub: &[u64], free: &[u64], pool: u64) -> (f64, f64) {
    debug_assert_eq!(sub.len(), free.len());
    let mut sub_ok = 0u64;
    let mut sub_total = 0u64;
    let mut free_ok = 0u64;
    let mut free_total = 0u64;
    for (need_sub, need_free) in sub.iter().zip(free.iter()) {
        let served_sub = (*need_sub).min(pool);
        if *need_sub > 0 {
            sub_total += 1;
            if served_sub >= *need_sub {
                sub_ok += 1;
            }
        }
        let rest = pool.saturating_sub(served_sub);
        if *need_free > 0 {
            free_total += 1;
            if rest >= *need_free {
                free_ok += 1;
            }
        }
    }
    let ratio = |ok: u64, total: u64| {
        if total == 0 {
            1.0
        } else {
            ok as f64 / total as f64
        }
    };
    (ratio(sub_ok, sub_total), ratio(free_ok, free_total))
}

/// Smallest integer pool serving both classes at their targets on the
/// combined per-minute history. Growth/headroom scale demand once, before
/// combining; the series must be minute-aligned and equal-length. Coverage
/// is monotone in pool size, so the minimum is found by binary search;
/// serving the whole window always reaches 1.0, so a minimum exists.
pub fn recommend_shared(
    subscriber: &[u64],
    free: &[u64],
    targets: &CoverageTargets,
) -> Result<SharedRecommendation, ReportingError> {
    targets.validate()?;
    if subscriber.len() != free.len() {
        return Err(ReportingError::InvalidInput(
            "subscriber and free series must be minute-aligned".to_owned(),
        ));
    }
    let sub: Vec<u64> = subscriber
        .iter()
        .map(|value| scale_once(*value, targets.growth_factor, targets.headroom_share))
        .collect();
    let fr: Vec<u64> = free
        .iter()
        .map(|value| scale_once(*value, targets.growth_factor, targets.headroom_share))
        .collect();
    let demand_positive = sub.iter().chain(fr.iter()).any(|value| *value > 0);
    let meets = |pool: u64| {
        let (sub_cov, free_cov) = coverage_at(&sub, &fr, pool);
        sub_cov >= targets.subscriber_pct / 100.0 && free_cov >= targets.free_pct / 100.0
    };
    let mut hi: u64 = sub
        .iter()
        .zip(fr.iter())
        .map(|(a, b)| a.saturating_add(*b))
        .max()
        .unwrap_or(0);
    if !meets(hi) {
        hi = u64::MAX;
    }
    let mut lo: u64 = 0;
    while lo + 1 < hi {
        let mid = lo + (hi - lo) / 2;
        if meets(mid) {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    // `hi == 0` with positive demand is unreachable (serving nothing cannot
    // cover positive demand), but guard the subtraction anyway.
    let minus_one_violates = demand_positive && hi > 0 && !meets(hi - 1);
    let (subscriber_coverage, free_coverage) = coverage_at(&sub, &fr, hi);
    Ok(SharedRecommendation {
        pool_size: hi,
        subscriber_coverage,
        free_coverage,
        demand_positive,
        minus_one_violates,
    })
}

/// Shared-pool point plus upper scenario edge: the upper edge repeats the
/// search with missing minutes assumed at the observed class peaks (R60).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SharedSection {
    pub recommendation: SharedRecommendation,
    pub upper_if_gaps_at_peak: u64,
    pub history_coverage: f64,
    pub scenario: bool,
}

pub fn recommend_shared_range(
    subscriber: &[u64],
    free: &[u64],
    expected_intervals: usize,
    targets: &CoverageTargets,
) -> Result<SharedSection, ReportingError> {
    let recommendation = recommend_shared(subscriber, free, targets)?;
    let padded_sub = pad_with_peak(subscriber, expected_intervals.max(subscriber.len()));
    let padded_free = pad_with_peak(free, expected_intervals.max(free.len()));
    let upper = recommend_shared(&padded_sub, &padded_free, targets)?;
    let history_coverage = if expected_intervals == 0 {
        1.0
    } else {
        (subscriber.len().min(expected_intervals) as f64) / (expected_intervals as f64)
    };
    Ok(SharedSection {
        upper_if_gaps_at_peak: upper.pool_size,
        history_coverage,
        scenario: history_coverage < 1.0,
        recommendation,
    })
}

// ---------------------------------------------------------------------------
// Availability, deficit, route loss (R55, R59, R60)
// ---------------------------------------------------------------------------

/// Resource kinds of the R55 capacity table. Units and distortion notes are
/// stable strings for the read model; see `ResourceKind::unit` and
/// `ResourceKind::distortion`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResourceKind {
    Concurrency,
    Rate,
    TokensIn,
    TokensOut,
    WindowQuota,
    Money,
    NewUsers,
}

impl ResourceKind {
    pub fn unit(self) -> &'static str {
        match self {
            Self::Concurrency => "slots",
            Self::Rate => "requests/min",
            Self::TokensIn => "input tokens/min",
            Self::TokensOut => "output tokens/min",
            Self::WindowQuota => "requests/day",
            Self::Money => "micro-USD/day",
            Self::NewUsers => "requests/min",
        }
    }

    /// What distorts this resource's estimate (R55 table).
    pub fn distortion(self) -> &'static str {
        match self {
            Self::Concurrency => "long streams and cancellations",
            Self::Rate => "retries of a single request",
            Self::TokensIn => "long context and cache",
            Self::TokensOut => "long context and cache",
            Self::WindowQuota => "personal versus shared windows",
            Self::Money => "price changes; free for the user is not free cost",
            Self::NewUsers => "registered users are not active users",
        }
    }
}

/// One offered route to a pool. `capacity` is the confirmed per-route
/// number; `None` means unknown, never zero. `allowed == false` marks a
/// forbidden model: it never fills a gap (R58, no redistribution).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RouteOffer {
    pub route: String,
    pub pool: String,
    pub capacity: Option<u64>,
    pub allowed: bool,
}

/// Confirmed capacity of one pool after alias resolution.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PoolShare {
    pub pool: String,
    pub capacity: Option<u64>,
}

/// Pool availability with alias handling (AE12): several aliases of one pool
/// report the same pool, they never sum. `consistent` is false when aliases
/// of one pool disagree; the maximum confirmed value is used and the
/// disagreement is reported in `notes`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PoolAvailability {
    pub available: Option<u64>,
    pub pools: Vec<PoolShare>,
    pub consistent: bool,
    pub notes: Vec<String>,
}

pub fn pool_available(routes: &[RouteOffer]) -> PoolAvailability {
    let mut by_pool: std::collections::BTreeMap<&str, Vec<Option<u64>>> =
        std::collections::BTreeMap::new();
    for route in routes.iter().filter(|route| route.allowed) {
        by_pool
            .entry(route.pool.as_str())
            .or_default()
            .push(route.capacity);
    }
    let mut pools = Vec::with_capacity(by_pool.len());
    let mut consistent = true;
    let mut notes = Vec::new();
    let mut total: u64 = 0;
    let mut all_known = true;
    for (pool, caps) in &by_pool {
        let known: Vec<u64> = caps.iter().filter_map(|cap| *cap).collect();
        if known.len() != caps.len() {
            all_known = false;
        }
        let capacity = known.iter().copied().max();
        if known
            .iter()
            .collect::<std::collections::BTreeSet<_>>()
            .len()
            > 1
        {
            consistent = false;
            notes.push(format!(
                "pool `{pool}` aliases disagree on confirmed capacity; using the maximum"
            ));
        }
        if let Some(cap) = capacity {
            total = total.saturating_add(cap);
        }
        pools.push(PoolShare {
            pool: (*pool).to_owned(),
            capacity,
        });
    }
    if by_pool.is_empty() {
        notes.push("no allowed routes: availability unknown, not zero".to_owned());
    }
    PoolAvailability {
        available: if by_pool.is_empty() || !all_known {
            None
        } else {
            Some(total)
        },
        pools,
        consistent,
        notes,
    }
}

/// Deficit = positive part of (recommended - confirmed available), R55.
/// Either side unknown means no booked deficit: unknown is not zero (AE13).
pub fn deficit(recommended: Option<u64>, available: Option<u64>) -> u64 {
    match (recommended, available) {
        (Some(need), Some(have)) => need.saturating_sub(have),
        _ => 0,
    }
}

/// Worst case of losing the largest confirmed allowed route (R59):
/// recompute availability without that route; the pool survives on its
/// remaining allowed routes. Forbidden routes never substitute.
/// Deterministic: largest capacity wins, ties broken by route name.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LossScenario {
    pub lost_route: Option<String>,
    pub remaining: Option<u64>,
    pub notes: Vec<String>,
}

pub fn largest_route_loss(routes: &[RouteOffer]) -> LossScenario {
    let allowed: Vec<&RouteOffer> = routes.iter().filter(|route| route.allowed).collect();
    if allowed.is_empty() {
        return LossScenario {
            lost_route: None,
            remaining: None,
            notes: vec!["no allowed routes to lose".to_owned()],
        };
    }
    // Victim = largest confirmed route (unknown capacity sorts last only
    // when every route is unknown, where the smallest name wins). Losing one
    // alias of a surviving pool costs nothing: no redistribution is assumed.
    let mut by_size: Vec<&RouteOffer> = allowed.clone();
    by_size.sort_by(|a, b| match (a.capacity, b.capacity) {
        (Some(x), Some(y)) => y.cmp(&x).then(a.route.cmp(&b.route)),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => a.route.cmp(&b.route),
    });
    let victim = by_size[0];
    let survivors: Vec<RouteOffer> = allowed
        .iter()
        .filter(|route| route.route != victim.route)
        .map(|route| (*route).clone())
        .collect();
    let availability = pool_available(&survivors);
    let mut notes = vec!["forbidden models do not substitute the lost route".to_owned()];
    if survivors.is_empty() {
        notes.push("no routes remain after the loss".to_owned());
    }
    notes.extend(availability.notes.iter().cloned());
    LossScenario {
        lost_route: Some(victim.route.clone()),
        remaining: availability.available,
        notes,
    }
}

/// Upper bound from active rights with intersecting ceilings (R60, AE13):
/// `personal_allowance * people`, capped by every present common ceiling.
/// `None` personal allowance with no common ceiling means unbounded: there
/// is no finite upper edge, and that never books a deficit by itself.
/// `scenario` follows the caller-observed history: without history the bound
/// is a scenario, not a recommendation.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RightsBound {
    pub upper_bound: Option<u64>,
    pub available: Option<u64>,
    /// Always zero: an upper bound alone never books a deficit (AE13).
    pub booked_deficit: u64,
    pub scenario: bool,
    pub note: String,
}

pub fn rights_upper_bound(
    personal_allowance: Option<u64>,
    people: u64,
    common_caps: &[Option<u64>],
    available: Option<u64>,
    has_history: bool,
) -> RightsBound {
    let mut upper = personal_allowance.and_then(|each| each.checked_mul(people));
    if personal_allowance.is_none() {
        upper = None;
    }
    for cap in common_caps.iter().filter_map(|cap| *cap) {
        upper = Some(upper.map_or(cap, |value| value.min(cap)));
    }
    RightsBound {
        upper_bound: upper,
        available,
        booked_deficit: 0,
        scenario: !has_history,
        note: "an upper bound without observed demand is a scenario, \
               never an automatic deficit"
            .to_owned(),
    }
}

/// Scenario demand from comparable-class actives (R55 table): registered
/// users are not active users, so the input must already be actives.
pub fn new_user_demand(
    active_users: u64,
    per_person_peak_per_min: f64,
    growth_factor: f64,
    headroom_share: f64,
) -> Result<u64, ReportingError> {
    if !per_person_peak_per_min.is_finite() || per_person_peak_per_min < 0.0 {
        return Err(ReportingError::InvalidInput(
            "per_person_peak_per_min must be finite and >= 0".to_owned(),
        ));
    }
    if active_users == 0 || per_person_peak_per_min == 0.0 {
        return Ok(0);
    }
    recommend_separate(
        (active_users as f64 * per_person_peak_per_min).ceil() as u64,
        growth_factor,
        headroom_share,
    )
}

// ---------------------------------------------------------------------------
// Resource rows (R55 table)
// ---------------------------------------------------------------------------

/// Provider hard limits per resource, all optional: `None` without a common
/// ceiling means unlimited (R60), never zero.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TheoreticalLimits {
    pub concurrency: Option<u64>,
    pub rate_per_min: Option<u64>,
    pub tokens_in_per_min: Option<u64>,
    pub tokens_out_per_min: Option<u64>,
    pub daily_requests: Option<u64>,
    pub daily_cost_micro_usd: Option<u64>,
}

/// One R55 table row: observed peak, recommendation, theoretical limit,
/// confirmed availability, deficit, unit and distortion notes.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ResourceRow {
    pub resource: ResourceKind,
    pub unit: &'static str,
    pub observed_peak: Option<u64>,
    pub recommended: Option<u64>,
    pub recommended_upper: Option<u64>,
    /// `None` = unlimited (R60).
    pub theoretical_limit: Option<u64>,
    /// `None` = unknown, never zero (R60).
    pub available: Option<u64>,
    pub deficit: u64,
    pub history_coverage: f64,
    pub scenario: bool,
    pub estimated: bool,
    pub notes: Vec<String>,
}

pub struct ResourceInputs {
    pub kind: ResourceKind,
    pub observed_peak: Option<u64>,
    pub recommended: Option<u64>,
    pub recommended_upper: Option<u64>,
    pub theoretical_limit: Option<u64>,
    pub available: Option<u64>,
    pub history_coverage: f64,
    pub estimated: bool,
    pub notes: Vec<String>,
}

pub fn build_resource_row(inputs: ResourceInputs) -> ResourceRow {
    let ResourceInputs {
        kind,
        observed_peak,
        recommended,
        recommended_upper,
        theoretical_limit,
        available,
        history_coverage,
        estimated,
        mut notes,
    } = inputs;
    notes.push(format!("distortion: {}", kind.distortion()));
    if available.is_none() {
        notes.push("availability unknown, not zero".to_owned());
    }
    if theoretical_limit.is_none() {
        notes.push("no common ceiling: unlimited".to_owned());
    }
    ResourceRow {
        resource: kind,
        unit: kind.unit(),
        observed_peak,
        recommended,
        recommended_upper,
        theoretical_limit,
        available,
        deficit: deficit(recommended, available),
        history_coverage,
        scenario: history_coverage < 1.0 || recommended.is_none(),
        estimated,
        notes,
    }
}

// ---------------------------------------------------------------------------
// SQL-backed demand (R57, from U9 facts)
// ---------------------------------------------------------------------------

/// Pool identity: one provider plus the resolved actual-model values that
/// share its connection limit. Caller-resolved aliases go in `models`;
/// unknown models are passed through explicitly and flagged, never merged
/// silently.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PoolKey {
    pub provider: String,
    pub models: Vec<String>,
}

fn validate_pool_key(pool: &PoolKey) -> Result<(), ReportingError> {
    if pool.provider.trim().is_empty() || pool.provider.len() > 128 {
        return Err(ReportingError::InvalidInput(
            "provider must be 1..=128 chars".to_owned(),
        ));
    }
    if pool.models.is_empty() || pool.models.len() > 32 {
        return Err(ReportingError::InvalidInput(
            "models must list 1..=32 actual-model values".to_owned(),
        ));
    }
    for model in &pool.models {
        if model.trim().is_empty() || model.len() > 128 {
            return Err(ReportingError::InvalidInput(
                "model must be 1..=128 chars".to_owned(),
            ));
        }
    }
    Ok(())
}

fn validate_tiers(tiers: &[String]) -> Result<(), ReportingError> {
    if tiers.len() > 64 {
        return Err(ReportingError::InvalidInput(
            "at most 64 subscriber tiers".to_owned(),
        ));
    }
    for tier in tiers {
        if tier.trim().is_empty()
            || tier.len() > 64
            || !tier
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
        {
            return Err(ReportingError::InvalidInput(format!(
                "invalid subscriber tier `{tier}`"
            )));
        }
    }
    Ok(())
}

/// Fetch per-minute, per-class demand for one pool over `[start, end)`.
///
/// Accepted rows (`ok`, `error`, `cancelled`) contribute distinct operations
/// and `SUM(attempts)`; `refused_provider` rows contribute distinct denied
/// operations; `refused_policy` / `refused_quota` rows are excluded entirely.
/// Class comes from the event-time `plan_tier` property: tiers listed in
/// `subscriber_tiers` are subscribers, everything else (including missing)
/// is free. Erased personal links stay in the totals exactly like the U9
/// selection summary.
pub async fn minute_demand(
    conn: &mut PgConnection,
    pool: &PoolKey,
    subscriber_tiers: &[String],
    start: DateTime<Utc>,
    end: DateTime<Utc>,
) -> Result<Vec<MinuteDemand>, ReportingError> {
    validate_pool_key(pool)?;
    validate_tiers(subscriber_tiers)?;
    if start >= end {
        return Err(ReportingError::InvalidInput(
            "`start` must be earlier than `end`".to_owned(),
        ));
    }
    let rows = sqlx::query(
        r#"
        SELECT date_trunc('minute', q.occurred_at) AS "minute",
               CASE WHEN q.properties->>'plan_tier' = ANY($4) THEN 'subscriber' ELSE 'free' END AS "class",
               COUNT(DISTINCT q.id) FILTER (WHERE q.result IN ('ok', 'error', 'cancelled')) AS "accepted_ops",
               COALESCE(SUM(q.attempts) FILTER (WHERE q.result IN ('ok', 'error', 'cancelled')), 0)::BIGINT AS "provider_attempts",
               COUNT(DISTINCT q.id) FILTER (WHERE q.result = 'refused_provider') AS "denied_capacity_ops",
               BOOL_OR(q.latency_ms IS NULL) AS "estimated",
               COALESCE(SUM(q.latency_ms) FILTER (WHERE q.latency_ms IS NOT NULL), 0)::BIGINT AS "latency_sum_ms",
               COUNT(q.latency_ms) AS "latency_n",
               COALESCE(SUM(q.tokens_in) FILTER (WHERE q.result IN ('ok', 'error', 'cancelled')), 0)::BIGINT AS "tokens_in_sum",
               COALESCE(SUM(q.tokens_out) FILTER (WHERE q.result IN ('ok', 'error', 'cancelled')), 0)::BIGINT AS "tokens_out_sum"
        FROM owner_reporting_query_log q
        WHERE (q.erased_at IS NULL
               OR (q.executor_account_id IS NULL AND q.payer_account_id IS NULL))
          AND q.occurred_at >= $1 AND q.occurred_at < $2
          AND q.provider = $3 AND q.actual_model = ANY($5)
        GROUP BY 1, 2
        ORDER BY 1, 2
        "#,
    )
    .bind(start)
    .bind(end)
    .bind(pool.provider.as_str())
    .bind(subscriber_tiers.to_vec())
    .bind(pool.models.clone())
    .fetch_all(&mut *conn)
    .await?;
    let mut out = Vec::with_capacity(rows.len());
    for row in &rows {
        let minute: DateTime<Utc> = row.try_get("minute")?;
        let class: String = row.try_get("class")?;
        let latency_sum_ms: i64 = row.try_get("latency_sum_ms")?;
        let latency_n: i64 = row.try_get("latency_n")?;
        out.push(MinuteDemand {
            minute,
            class: class_from_str(&class),
            accepted_ops: row.try_get::<i64, _>("accepted_ops")?.max(0) as u64,
            provider_attempts: row.try_get::<i64, _>("provider_attempts")?.max(0) as u64,
            denied_capacity_ops: row.try_get::<i64, _>("denied_capacity_ops")?.max(0) as u64,
            estimated: row
                .try_get::<Option<bool>, _>("estimated")?
                .unwrap_or(false),
            avg_latency_secs: if latency_n > 0 {
                Some(latency_sum_ms.max(0) as f64 / latency_n as f64 / 1000.0)
            } else {
                None
            },
            tokens_in_sum: row.try_get::<i64, _>("tokens_in_sum")?.max(0) as u64,
            tokens_out_sum: row.try_get::<i64, _>("tokens_out_sum")?.max(0) as u64,
        });
    }
    Ok(out)
}

/// Daily pool totals for the window/package/money resources.
#[derive(Debug, Clone, PartialEq)]
pub struct DailyTotals {
    pub day: DateTime<Utc>,
    pub accepted_ops: u64,
    pub provider_attempts: u64,
    pub denied_capacity_ops: u64,
    pub tokens_in_sum: u64,
    pub tokens_out_sum: u64,
    pub provider_cost_micro_usd: u64,
    pub estimated: bool,
}

pub async fn daily_totals(
    conn: &mut PgConnection,
    pool: &PoolKey,
    start: DateTime<Utc>,
    end: DateTime<Utc>,
) -> Result<Vec<DailyTotals>, ReportingError> {
    validate_pool_key(pool)?;
    if start >= end {
        return Err(ReportingError::InvalidInput(
            "`start` must be earlier than `end`".to_owned(),
        ));
    }
    let rows = sqlx::query(
        r#"
        SELECT date_trunc('day', q.occurred_at) AS "day",
               COUNT(DISTINCT q.id) FILTER (WHERE q.result IN ('ok', 'error', 'cancelled')) AS "accepted_ops",
               COALESCE(SUM(q.attempts) FILTER (WHERE q.result IN ('ok', 'error', 'cancelled')), 0)::BIGINT AS "provider_attempts",
               COUNT(DISTINCT q.id) FILTER (WHERE q.result = 'refused_provider') AS "denied_capacity_ops",
               COALESCE(SUM(q.tokens_in) FILTER (WHERE q.result IN ('ok', 'error', 'cancelled')), 0)::BIGINT AS "tokens_in_sum",
               COALESCE(SUM(q.tokens_out) FILTER (WHERE q.result IN ('ok', 'error', 'cancelled')), 0)::BIGINT AS "tokens_out_sum",
               COALESCE(SUM(q.provider_cost_micro_usd) FILTER (WHERE q.result IN ('ok', 'error', 'cancelled')), 0)::BIGINT AS "cost_sum",
               BOOL_OR(q.latency_ms IS NULL) AS "estimated"
        FROM owner_reporting_query_log q
        WHERE (q.erased_at IS NULL
               OR (q.executor_account_id IS NULL AND q.payer_account_id IS NULL))
          AND q.occurred_at >= $1 AND q.occurred_at < $2
          AND q.provider = $3 AND q.actual_model = ANY($4)
        GROUP BY 1
        ORDER BY 1
        "#,
    )
    .bind(start)
    .bind(end)
    .bind(pool.provider.as_str())
    .bind(pool.models.clone())
    .fetch_all(&mut *conn)
    .await?;
    let mut out = Vec::with_capacity(rows.len());
    for row in &rows {
        out.push(DailyTotals {
            day: row.try_get("day")?,
            accepted_ops: row.try_get::<i64, _>("accepted_ops")?.max(0) as u64,
            provider_attempts: row.try_get::<i64, _>("provider_attempts")?.max(0) as u64,
            denied_capacity_ops: row.try_get::<i64, _>("denied_capacity_ops")?.max(0) as u64,
            tokens_in_sum: row.try_get::<i64, _>("tokens_in_sum")?.max(0) as u64,
            tokens_out_sum: row.try_get::<i64, _>("tokens_out_sum")?.max(0) as u64,
            provider_cost_micro_usd: row.try_get::<i64, _>("cost_sum")?.max(0) as u64,
            estimated: row
                .try_get::<Option<bool>, _>("estimated")?
                .unwrap_or(false),
        });
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Forecast assembly (R40 preview input, R55 table)
// ---------------------------------------------------------------------------

/// New-user scenario input: actives of a comparable class, not registrations.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NewUserScenario {
    pub active_users: u64,
    pub per_person_peak_per_min: f64,
    pub class: DemandClass,
}

/// Rights-bound input for the AE13-style upper edge.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RightsBoundInput {
    pub personal_allowance: Option<u64>,
    pub people: u64,
    pub common_caps: Vec<Option<u64>>,
    pub available: Option<u64>,
    pub has_history: bool,
}

/// Everything the forecast needs beyond U9 facts. Route snapshots,
/// theoretical limits, forbidden models and the new-user scenario come from
/// the entitlement read model / owner input; this module never invents them.
#[derive(Debug, Clone, PartialEq)]
pub struct ForecastSpec {
    pub pool: PoolKey,
    pub subscriber_tiers: Vec<String>,
    pub targets: CoverageTargets,
    pub now: DateTime<Utc>,
    pub routes: Vec<RouteOffer>,
    pub theoretical: TheoreticalLimits,
    pub route_price_known: bool,
    pub new_users: Option<NewUserScenario>,
    pub rights: Option<RightsBoundInput>,
}

/// One class leg of the separate-class recommendation.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ClassRecommendation {
    pub class: DemandClass,
    pub demand_intervals: usize,
    pub assessment: DemandAssessment,
}

/// Full forecast read model (JSON over `POST /owner/read`, domain
/// `capacity`, view `forecast`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PoolForecast {
    pub pool: PoolKey,
    pub window_start: DateTime<Utc>,
    pub window_end: DateTime<Utc>,
    pub window_days: i64,
    pub demand_minutes: usize,
    pub days_with_facts: i64,
    pub history_coverage: f64,
    pub scenario: bool,
    pub estimated: bool,
    pub separate_subscriber: ClassRecommendation,
    pub separate_free: ClassRecommendation,
    pub shared: SharedSection,
    pub resources: Vec<ResourceRow>,
    pub largest_route_loss: LossScenario,
    pub rights_bound: Option<RightsBound>,
    pub sources: Vec<SourceGap>,
    pub notes: Vec<String>,
}

fn align_series(minutes: &[MinuteDemand]) -> (Vec<u64>, Vec<u64>) {
    let mut by_minute: std::collections::BTreeMap<DateTime<Utc>, (u64, u64)> =
        std::collections::BTreeMap::new();
    for row in minutes {
        let entry = by_minute.entry(row.minute).or_insert((0, 0));
        let calls = row.pool_calls();
        match row.class {
            DemandClass::Subscriber => entry.0 = entry.0.saturating_add(calls),
            DemandClass::Free => entry.1 = entry.1.saturating_add(calls),
        }
    }
    let (sub, free): (Vec<u64>, Vec<u64>) = by_minute.into_values().unzip();
    (sub, free)
}

/// Coverage of the 28-day window by days carrying any pool fact. Idle days
/// are indistinguishable from missing days in the query log, so missing days
/// force the scenario range rather than a point recommendation (R60).
async fn days_with_pool_facts(
    conn: &mut PgConnection,
    pool: &PoolKey,
    start: DateTime<Utc>,
    end: DateTime<Utc>,
) -> Result<i64, ReportingError> {
    let row = sqlx::query(
        r#"
        SELECT COUNT(DISTINCT date_trunc('day', q.occurred_at)) AS "days"
        FROM owner_reporting_query_log q
        WHERE (q.erased_at IS NULL
               OR (q.executor_account_id IS NULL AND q.payer_account_id IS NULL))
          AND q.occurred_at >= $1 AND q.occurred_at < $2
          AND q.provider = $3 AND q.actual_model = ANY($4)
        "#,
    )
    .bind(start)
    .bind(end)
    .bind(pool.provider.as_str())
    .bind(pool.models.clone())
    .fetch_one(&mut *conn)
    .await?;
    Ok(row.try_get("days")?)
}

/// Source freshness for the forecast window: a silent source is a gap
/// ("unknown"), not proof of zero demand. Same table as U9, read over the
/// caller's connection.
async fn source_health(
    conn: &mut PgConnection,
    now: DateTime<Utc>,
) -> Result<Vec<SourceGap>, ReportingError> {
    let mut gaps: std::collections::BTreeMap<String, Option<DateTime<Utc>>> = ALLOWED_SOURCES
        .iter()
        .map(|s| ((*s).to_owned(), None))
        .collect();
    let rows = sqlx::query("SELECT source, last_seen_at FROM owner_reporting_source_health")
        .fetch_all(&mut *conn)
        .await?;
    for row in &rows {
        let source: String = row.try_get("source")?;
        let seen: DateTime<Utc> = row.try_get("last_seen_at")?;
        gaps.insert(source, Some(seen));
    }
    let stale_cutoff = now - super::owner_reporting::SOURCE_STALE_AFTER;
    let mut out: Vec<SourceGap> = gaps
        .into_iter()
        .map(|(source, last_seen_at)| SourceGap {
            stale: last_seen_at.map_or(true, |seen| seen < stale_cutoff),
            source,
            last_seen_at,
        })
        .collect();
    out.sort_by(|a, b| a.source.cmp(&b.source));
    Ok(out)
}

/// Assemble the full forecast: demand series, separate and shared
/// recommendations, resource rows, route-loss scenario and rights bound.
pub async fn pool_forecast(
    conn: &mut PgConnection,
    spec: &ForecastSpec,
) -> Result<PoolForecast, ReportingError> {
    validate_pool_key(&spec.pool)?;
    validate_tiers(&spec.subscriber_tiers)?;
    let (start, end) = demand_window_28d(spec.now);
    let minutes = minute_demand(conn, &spec.pool, &spec.subscriber_tiers, start, end).await?;
    let days = daily_totals(conn, &spec.pool, start, end).await?;
    let days_with_facts = days_with_pool_facts(conn, &spec.pool, start, end).await?;
    let sources = source_health(conn, spec.now).await?;

    let (sub_series, free_series) = align_series(&minutes);
    let sub_assessment = assess_separate(
        &sub_series,
        WINDOW_MINUTES,
        spec.targets.growth_factor,
        spec.targets.headroom_share,
        spec.targets.subscriber_pct,
    )?;
    let free_assessment = assess_separate(
        &free_series,
        WINDOW_MINUTES,
        spec.targets.growth_factor,
        spec.targets.headroom_share,
        spec.targets.free_pct,
    )?;
    let shared = recommend_shared_range(&sub_series, &free_series, WINDOW_MINUTES, &spec.targets)?;

    let history_coverage = (days_with_facts.max(0) as f64) / (DEMAND_WINDOW_DAYS as f64);
    let gateway_stale = sources
        .iter()
        .find(|gap| gap.source == "inference_gateway")
        .map(|gap| gap.stale)
        .unwrap_or(true);
    let scenario = history_coverage < 1.0 || gateway_stale;
    let estimated = minutes.iter().any(|row| row.estimated);

    // Shared size drives rate/concurrency; a single-class pool falls back to
    // that class's separate recommendation.
    let single_class =
        sub_series.iter().all(|value| *value == 0) || free_series.iter().all(|value| *value == 0);
    let shared_size = shared.recommendation.pool_size;
    let shared_upper = shared.upper_if_gaps_at_peak;
    let (rate_rec, rate_upper) = if single_class {
        let assessment = if sub_series.iter().any(|value| *value > 0) {
            &sub_assessment
        } else {
            &free_assessment
        };
        (assessment.recommended, assessment.recommended_upper)
    } else {
        (Some(shared_size), Some(shared_upper))
    };

    let availability = pool_available(&spec.routes);
    let mut notes = availability.notes.clone();
    if gateway_stale {
        notes.push("inference_gateway source is stale: demand may be under-observed".to_owned());
    }
    if scenario {
        notes.push(
            "history incomplete: use the upper edge as the scenario bound, not the point"
                .to_owned(),
        );
    }

    let observed_rate_peak = sub_series
        .iter()
        .zip(free_series.iter())
        .map(|(a, b)| a.saturating_add(*b))
        .max();
    let concurrency_series: Vec<u64> = {
        let mut by_minute: std::collections::BTreeMap<DateTime<Utc>, (u64, i64, i64)> =
            std::collections::BTreeMap::new();
        for row in &minutes {
            let entry = by_minute.entry(row.minute).or_insert((0, 0, 0));
            entry.0 = entry.0.saturating_add(row.pool_calls());
            entry.1 += row
                .avg_latency_secs
                .map_or(0, |lat| (lat * 1000.0 * row.pool_calls() as f64) as i64);
            entry.2 += row.pool_calls() as i64;
        }
        by_minute
            .into_values()
            .map(|(calls, lat_sum_ms, n)| {
                concurrency_from_rate(
                    calls,
                    if n > 0 {
                        Some(lat_sum_ms.max(0) as f64 / n as f64 / 1000.0)
                    } else {
                        None
                    },
                )
                .0
            })
            .collect()
    };
    let observed_concurrency_peak = concurrency_series.iter().copied().max();
    let overall_avg_latency: Option<f64> = {
        let (mut sum, mut n) = (0i64, 0i64);
        for row in &minutes {
            if let Some(lat) = row.avg_latency_secs {
                sum += (lat * 1000.0 * row.pool_calls() as f64) as i64;
                n += row.pool_calls() as i64;
            }
        }
        if n > 0 {
            Some(sum.max(0) as f64 / n as f64 / 1000.0)
        } else {
            None
        }
    };
    let (concurrency_rec, concurrency_estimated) = match (rate_rec, overall_avg_latency) {
        (Some(size), Some(lat)) => (
            Some(scale_once(
                concurrency_from_rate(size, Some(lat)).0,
                1.0,
                0.0,
            )),
            false,
        ),
        (Some(size), None) => (Some(size), true),
        _ => (None, true),
    };

    let tokens_in_series: Vec<u64> = {
        let mut by_minute: std::collections::BTreeMap<DateTime<Utc>, u64> =
            std::collections::BTreeMap::new();
        for row in &minutes {
            let entry = by_minute.entry(row.minute).or_insert(0);
            *entry = entry.saturating_add(row.tokens_in_sum);
        }
        by_minute.into_values().collect()
    };
    let tokens_out_series: Vec<u64> = {
        let mut by_minute: std::collections::BTreeMap<DateTime<Utc>, u64> =
            std::collections::BTreeMap::new();
        for row in &minutes {
            let entry = by_minute.entry(row.minute).or_insert(0);
            *entry = entry.saturating_add(row.tokens_out_sum);
        }
        by_minute.into_values().collect()
    };
    // Token rows use the combined per-minute series at the stricter
    // (subscriber) target; class-split token limits ride on the rate row.
    let strict_pct = spec.targets.subscriber_pct.max(spec.targets.free_pct);
    let tokens_in_assessment = assess_separate(
        &tokens_in_series,
        WINDOW_MINUTES,
        spec.targets.growth_factor,
        spec.targets.headroom_share,
        strict_pct,
    )?;
    let tokens_out_assessment = assess_separate(
        &tokens_out_series,
        WINDOW_MINUTES,
        spec.targets.growth_factor,
        spec.targets.headroom_share,
        strict_pct,
    )?;

    let daily_call_series: Vec<u64> = days
        .iter()
        .map(|day| {
            day.provider_attempts
                .saturating_add(day.denied_capacity_ops)
        })
        .collect();
    let window_assessment = assess_separate(
        &daily_call_series,
        DEMAND_WINDOW_DAYS as usize,
        spec.targets.growth_factor,
        spec.targets.headroom_share,
        strict_pct,
    )?;
    let daily_cost_series: Vec<u64> = days.iter().map(|day| day.provider_cost_micro_usd).collect();
    let money_assessment = assess_separate(
        &daily_cost_series,
        DEMAND_WINDOW_DAYS as usize,
        spec.targets.growth_factor,
        spec.targets.headroom_share,
        strict_pct,
    )?;

    let mut resources = vec![
        build_resource_row(ResourceInputs {
            kind: ResourceKind::Concurrency,
            observed_peak: observed_concurrency_peak,
            recommended: concurrency_rec,
            recommended_upper: rate_upper
                .map(|size| concurrency_from_rate(size, overall_avg_latency).0),
            theoretical_limit: spec.theoretical.concurrency,
            available: availability.available,
            history_coverage,
            estimated: estimated || concurrency_estimated,
            notes: vec!["peak simultaneous calls per minute".to_owned()],
        }),
        build_resource_row(ResourceInputs {
            kind: ResourceKind::Rate,
            observed_peak: observed_rate_peak,
            recommended: rate_rec,
            recommended_upper: rate_upper,
            theoretical_limit: spec.theoretical.rate_per_min,
            available: availability.available,
            history_coverage,
            estimated,
            notes: vec!["calls per provider minute".to_owned()],
        }),
        build_resource_row(ResourceInputs {
            kind: ResourceKind::TokensIn,
            observed_peak: tokens_in_series.iter().copied().max(),
            recommended: tokens_in_assessment.recommended,
            recommended_upper: tokens_in_assessment.recommended_upper,
            theoretical_limit: spec.theoretical.tokens_in_per_min,
            available: None,
            history_coverage,
            estimated,
            notes: vec![
                "combined classes at the stricter target; class split rides on the rate row"
                    .to_owned(),
            ],
        }),
        build_resource_row(ResourceInputs {
            kind: ResourceKind::TokensOut,
            observed_peak: tokens_out_series.iter().copied().max(),
            recommended: tokens_out_assessment.recommended,
            recommended_upper: tokens_out_assessment.recommended_upper,
            theoretical_limit: spec.theoretical.tokens_out_per_min,
            available: None,
            history_coverage,
            estimated,
            notes: vec![
                "combined classes at the stricter target; class split rides on the rate row"
                    .to_owned(),
            ],
        }),
        build_resource_row(ResourceInputs {
            kind: ResourceKind::WindowQuota,
            observed_peak: daily_call_series.iter().copied().max(),
            recommended: window_assessment.recommended,
            recommended_upper: window_assessment.recommended_upper,
            theoretical_limit: spec.theoretical.daily_requests,
            available: None,
            history_coverage,
            estimated,
            notes: vec!["calendar-day proxy: the provider window boundary is unknown".to_owned()],
        }),
    ];
    let mut money_notes =
        vec!["provider cost, not user charges: free for the user is not free cost".to_owned()];
    if !spec.route_price_known {
        money_notes
            .push("actual route price unknown: assumes the observed price mix holds".to_owned());
    }
    resources.push(build_resource_row(ResourceInputs {
        kind: ResourceKind::Money,
        observed_peak: daily_cost_series.iter().copied().max(),
        recommended: money_assessment.recommended,
        recommended_upper: money_assessment.recommended_upper,
        theoretical_limit: spec.theoretical.daily_cost_micro_usd,
        available: availability.available,
        history_coverage,
        estimated: estimated || !spec.route_price_known,
        notes: money_notes,
    }));
    if let Some(scenario_input) = &spec.new_users {
        let rec = new_user_demand(
            scenario_input.active_users,
            scenario_input.per_person_peak_per_min,
            spec.targets.growth_factor,
            spec.targets.headroom_share,
        )?;
        resources.push(build_resource_row(ResourceInputs {
            kind: ResourceKind::NewUsers,
            observed_peak: None,
            recommended: Some(rec),
            recommended_upper: Some(rec),
            theoretical_limit: None,
            available: availability.available,
            history_coverage,
            estimated: true,
            notes: vec![
                format!(
                    "scenario for {} actives of a comparable class at {} load; registered users are not actives",
                    scenario_input.active_users,
                    match scenario_input.class {
                        DemandClass::Subscriber => "subscriber",
                        DemandClass::Free => "free",
                    },
                ),
            ],
        }));
    }

    let rights_bound = spec.rights.as_ref().map(|rights| {
        rights_upper_bound(
            rights.personal_allowance,
            rights.people,
            &rights.common_caps,
            rights.available,
            rights.has_history,
        )
    });

    Ok(PoolForecast {
        pool: spec.pool.clone(),
        window_start: start,
        window_end: end,
        window_days: DEMAND_WINDOW_DAYS,
        demand_minutes: by_minute_len(&minutes),
        days_with_facts,
        history_coverage,
        scenario,
        estimated,
        separate_subscriber: ClassRecommendation {
            class: DemandClass::Subscriber,
            demand_intervals: sub_series.len(),
            assessment: sub_assessment,
        },
        separate_free: ClassRecommendation {
            class: DemandClass::Free,
            demand_intervals: free_series.len(),
            assessment: free_assessment,
        },
        shared,
        resources,
        largest_route_loss: largest_route_loss(&spec.routes),
        rights_bound,
        sources,
        notes,
    })
}

fn by_minute_len(minutes: &[MinuteDemand]) -> usize {
    let mut seen = std::collections::BTreeSet::new();
    for row in minutes {
        seen.insert(row.minute);
    }
    seen.len()
}

// ---------------------------------------------------------------------------
// Read model for `POST /owner/read` (owner gate lives in api/owner.rs)
// ---------------------------------------------------------------------------

/// Read-model view served by this module.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum CapacityView {
    Forecast,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
struct CapacityQuery {
    view: CapacityView,
    provider: String,
    models: Vec<String>,
    #[serde(default)]
    subscriber_plan_tiers: Option<Vec<String>>,
    #[serde(default)]
    growth_factor: Option<f64>,
    #[serde(default)]
    headroom_share: Option<f64>,
    #[serde(default)]
    subscriber_target_pct: Option<f64>,
    #[serde(default)]
    free_target_pct: Option<f64>,
    #[serde(default)]
    routes: Vec<RouteOffer>,
    #[serde(default)]
    forbidden_models: Vec<String>,
    #[serde(default)]
    theoretical: TheoreticalLimits,
    #[serde(default)]
    route_price_known: bool,
    #[serde(default)]
    new_users: Option<NewUserScenario>,
    #[serde(default)]
    rights: Option<RightsBoundInput>,
    /// Override "now" (UTC) for reproducible previews; defaults to now.
    #[serde(default)]
    at: Option<DateTime<Utc>>,
}

fn check_len(value: &str, _field: &str, max: usize) -> Result<(), ChangeError> {
    if value.trim().is_empty() || value.len() > max || value.chars().any(char::is_control) {
        return Err(ChangeError::Invalid);
    }
    Ok(())
}

/// Read entry point for the owner gate: `{"view": "forecast", ...}`.
/// Forbidden models are rejected from `routes` outright: a forbidden model
/// never contributes availability, even as a fallback.
pub(crate) async fn read(conn: &mut PgConnection, query: Value) -> Result<Value, ChangeError> {
    let query: CapacityQuery = serde_json::from_value(query).map_err(|_| ChangeError::Invalid)?;
    if query.view != CapacityView::Forecast {
        return Err(ChangeError::Invalid);
    }
    check_len(&query.provider, "provider", 128)?;
    if query.models.is_empty() || query.models.len() > 32 {
        return Err(ChangeError::Invalid);
    }
    for model in &query.models {
        check_len(model, "model", 128)?;
    }
    let tiers = query.subscriber_plan_tiers.unwrap_or_else(|| {
        SUBSCRIBED_DEFAULT_TIERS
            .iter()
            .map(|s| (*s).to_owned())
            .collect()
    });
    validate_tiers(&tiers).map_err(|_| ChangeError::Invalid)?;
    let targets = CoverageTargets {
        subscriber_pct: query
            .subscriber_target_pct
            .unwrap_or(DEFAULT_SUBSCRIBER_TARGET_PCT),
        free_pct: query.free_target_pct.unwrap_or(DEFAULT_FREE_TARGET_PCT),
        growth_factor: query.growth_factor.unwrap_or(DEFAULT_GROWTH_FACTOR),
        headroom_share: query.headroom_share.unwrap_or(DEFAULT_HEADROOM_SHARE),
    };
    targets.validate().map_err(|_| ChangeError::Invalid)?;
    if query.routes.len() > 128 {
        return Err(ChangeError::Invalid);
    }
    for route in &query.routes {
        check_len(&route.route, "route", 128)?;
        check_len(&route.pool, "pool", 128)?;
    }
    if query.forbidden_models.len() > 128 {
        return Err(ChangeError::Invalid);
    }
    for model in &query.forbidden_models {
        check_len(model, "forbidden_model", 128)?;
        if query
            .routes
            .iter()
            .any(|route| route.route == *model || route.pool == *model)
        {
            return Err(ChangeError::Invalid);
        }
    }
    if let Some(scenario) = &query.new_users {
        if !scenario.per_person_peak_per_min.is_finite()
            || scenario.per_person_peak_per_min < 0.0
            || scenario.per_person_peak_per_min > 1_000_000.0
        {
            return Err(ChangeError::Invalid);
        }
    }
    if let Some(rights) = &query.rights {
        if rights.common_caps.len() > 32 {
            return Err(ChangeError::Invalid);
        }
    }
    let now = query.at.unwrap_or_else(Utc::now);
    let spec = ForecastSpec {
        pool: PoolKey {
            provider: query.provider,
            models: query.models,
        },
        subscriber_tiers: tiers,
        targets,
        now,
        routes: query.routes,
        theoretical: query.theoretical,
        route_price_known: query.route_price_known,
        new_users: query.new_users,
        rights: query.rights,
    };
    let forecast = pool_forecast(conn, &spec)
        .await
        .map_err(|error| match error {
            ReportingError::InvalidInput(_) => ChangeError::Invalid,
            ReportingError::Erased => ChangeError::Invalid,
            ReportingError::Database(error) => ChangeError::from(error),
        })?;
    Ok(json!(forecast))
}
