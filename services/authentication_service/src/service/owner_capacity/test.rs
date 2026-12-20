//! Deterministic tests for the capacity forecast math (U11).
//!
//! No database, no clock: every expectation below is hand-computed on a
//! small timeline. SQL-backed assembly (`minute_demand`, `pool_forecast`,
//! `read`) is verified by the lead; the pure core is pinned here.

use chrono::{TimeZone, Utc};

use super::*;

fn minute(
    hour: u32,
    min: u32,
    class: DemandClass,
    accepted_ops: u64,
    provider_attempts: u64,
    denied_capacity_ops: u64,
) -> MinuteDemand {
    MinuteDemand {
        minute: Utc.with_ymd_and_hms(2026, 11, 20, hour, min, 0).unwrap(),
        class,
        accepted_ops,
        provider_attempts,
        denied_capacity_ops,
        estimated: false,
        avg_latency_secs: Some(30.0),
        tokens_in_sum: 0,
        tokens_out_sum: 0,
    }
}

fn route(name: &str, pool: &str, capacity: Option<u64>) -> RouteOffer {
    RouteOffer {
        route: name.to_owned(),
        pool: pool.to_owned(),
        capacity,
        allowed: true,
    }
}

// ---------------------------------------------------------------------------
// Demand model: people vs provider, exclusions (R57)
// ---------------------------------------------------------------------------

/// 80 operations with 20 retries in the same minute are 100 pool calls:
/// neither 80 (dropping retries) nor 180 (counting retries as operations).
#[test]
fn pool_calls_separate_people_from_provider_attempts() {
    let row = minute(10, 0, DemandClass::Subscriber, 80, 100, 0);
    assert_eq!(row.pool_calls(), 100);
    assert_eq!(row.people_ops(), 80);
}

/// Capacity-denied demand is counted separately from served attempts.
#[test]
fn denied_before_send_is_separate_demand() {
    let row = minute(10, 0, DemandClass::Free, 40, 55, 7);
    assert_eq!(row.pool_calls(), 62);
    assert_eq!(row.people_ops(), 47);
}

#[test]
fn result_classification_excludes_policy_and_quota() {
    assert_eq!(classify_result("ok"), OpClass::Accepted);
    assert_eq!(classify_result("error"), OpClass::Accepted);
    assert_eq!(classify_result("cancelled"), OpClass::Accepted);
    assert_eq!(classify_result("refused_provider"), OpClass::CapacityDenied);
    assert_eq!(classify_result("refused_policy"), OpClass::Excluded);
    assert_eq!(classify_result("refused_quota"), OpClass::Excluded);
    // Unknown results must never inflate demand.
    assert_eq!(classify_result("mystery"), OpClass::Excluded);
}

// ---------------------------------------------------------------------------
// Percentile and separate recommendation (R58, AE12)
// ---------------------------------------------------------------------------

#[test]
fn percentile_rank_rounds_up() {
    // 100 observations: ranks 1..=98 hold 5, rank 99 holds 80, rank 100 200.
    let mut values = vec![5u64; 98];
    values.push(80);
    values.push(200);
    assert_eq!(percentile_ceil(&values, 99.0), Some(80));
    assert_eq!(percentile_ceil(&values, 100.0), Some(200));
    assert_eq!(percentile_ceil(&values, 1.0), Some(5));
    assert_eq!(percentile_ceil(&[], 99.0), None);
    assert_eq!(percentile_ceil(&values, 0.0), None);
    assert_eq!(percentile_ceil(&values, 100.5), None);
}

/// AE12: 99th percentile 80 req/min, growth 25%, headroom 20% => 120.
#[test]
fn ae12_separate_recommendation_is_120() {
    assert_eq!(recommend_separate(80, 1.25, 0.20).unwrap(), 120);
    assert_eq!(recommend_separate(0, 1.25, 0.20).unwrap(), 0);
    assert!(recommend_separate(80, 0.0, 0.20).is_err());
    assert!(recommend_separate(80, 1.25, -0.1).is_err());
}

// ---------------------------------------------------------------------------
// Shared pool: minimal integer search, priority, single application (R58)
// ---------------------------------------------------------------------------

/// Hand-verified minimum: totals per minute are 30 / 20 / 20, so 30 serves
/// everything and 29 breaks subscriber coverage in minute 0.
#[test]
fn shared_pool_minimum_is_tight() {
    let sub = vec![30u64, 0, 10];
    let free = vec![0u64, 20, 10];
    let targets = CoverageTargets {
        subscriber_pct: 100.0,
        free_pct: 100.0,
        growth_factor: 1.0,
        headroom_share: 0.0,
    };
    let rec = recommend_shared(&sub, &free, &targets).unwrap();
    assert_eq!(rec.pool_size, 30);
    assert!(rec.demand_positive);
    assert!(rec.minus_one_violates);
    assert_eq!((rec.subscriber_coverage, rec.free_coverage), (1.0, 1.0));
    // Minute-by-minute proof: at 29 the first minute fails subscribers.
    let (sub_cov, _) = coverage_at(&sub, &free, 29);
    assert!(sub_cov < 1.0);
}

/// Growth/headroom apply exactly once: scaling [10]/[5] by 2x gives a pool
/// of 30, not 60 as double application would.
#[test]
fn shared_pool_scales_demand_once() {
    let targets = CoverageTargets {
        subscriber_pct: 100.0,
        free_pct: 100.0,
        growth_factor: 2.0,
        headroom_share: 0.0,
    };
    let rec = recommend_shared(&[10], &[5], &targets).unwrap();
    assert_eq!(rec.pool_size, 30);
}

/// Subscribers are served first: with pool 10, subscriber demand 10 leaves
/// nothing for free demand in the same minute.
#[test]
fn shared_pool_prioritizes_subscribers() {
    let (sub_cov, free_cov) = coverage_at(&[10], &[5], 10);
    assert_eq!((sub_cov, free_cov), (1.0, 0.0));
    let (sub_cov, free_cov) = coverage_at(&[10], &[5], 15);
    assert_eq!((sub_cov, free_cov), (1.0, 1.0));
}

#[test]
fn shared_range_bounds_missing_minutes_at_peak() {
    // Minutes: (10, 0) and (0, 5). Point minimum is 10; padding two missing
    // minutes at class peaks (10, 5) forces the upper edge to 15.
    let section = recommend_shared_range(
        &[10, 0],
        &[0, 5],
        4,
        &CoverageTargets {
            subscriber_pct: 100.0,
            free_pct: 100.0,
            growth_factor: 1.0,
            headroom_share: 0.0,
        },
    )
    .unwrap();
    assert_eq!(section.recommendation.pool_size, 10);
    assert_eq!(section.upper_if_gaps_at_peak, 15);
    assert_eq!(section.history_coverage, 0.5);
    assert!(section.scenario);
}

#[test]
fn shared_pool_rejects_misaligned_series() {
    let targets = CoverageTargets::defaults();
    assert!(recommend_shared(&[1, 2], &[1], &targets).is_err());
    assert!(recommend_shared(&[], &[], &targets).is_ok());
}

#[test]
fn shared_pool_empty_history_has_no_demand() {
    let rec = recommend_shared(&[], &[], &CoverageTargets::defaults()).unwrap();
    assert_eq!(rec.pool_size, 0);
    assert!(!rec.demand_positive);
    assert!(!rec.minus_one_violates);
}

// ---------------------------------------------------------------------------
// Aligned vs offset peaks (KTD7)
// ---------------------------------------------------------------------------

/// Same individual peaks (5 each), different combined peaks: aligned bursts
/// overlap to 10, offset bursts stay at 5.
#[test]
fn combined_peak_depends_on_alignment() {
    let group_a_starts = vec![0.0, 1.0, 2.0, 3.0, 4.0];
    let group_b_aligned = vec![0.0, 1.0, 2.0, 3.0, 4.0];
    let group_b_offset = vec![120.0, 121.0, 122.0, 123.0, 124.0];
    let durations = vec![60.0; 5];

    let mut aligned_starts = group_a_starts.clone();
    aligned_starts.extend_from_slice(&group_b_aligned);
    let mut aligned_durations = durations.clone();
    aligned_durations.extend_from_slice(&durations);

    let mut offset_starts = group_a_starts.clone();
    offset_starts.extend_from_slice(&group_b_offset);
    let mut offset_durations = durations.clone();
    offset_durations.extend_from_slice(&durations);

    assert_eq!(percentile_ceil(&[5], 100.0), Some(5));
    assert_eq!(peak_overlap(&aligned_starts, &aligned_durations), 10);
    assert_eq!(peak_overlap(&offset_starts, &offset_durations), 5);
}

#[test]
fn peak_overlap_uses_half_open_intervals() {
    // [0,10) and [10,20) touch but do not overlap.
    assert_eq!(peak_overlap(&[0.0, 10.0], &[10.0, 10.0]), 1);
    assert_eq!(peak_overlap(&[0.0, 5.0], &[10.0, 10.0]), 2);
    assert_eq!(peak_overlap(&[], &[]), 0);
}

// ---------------------------------------------------------------------------
// Availability: aliases, unknown, unlimited (AE12, R60)
// ---------------------------------------------------------------------------

/// AE12: a second alias of the same pool does not add another 90.
#[test]
fn alias_does_not_double_availability() {
    let routes = vec![
        route("m1", "pool-a", Some(90)),
        route("m2", "pool-a", Some(90)),
    ];
    let availability = pool_available(&routes);
    assert_eq!(availability.available, Some(90));
    assert!(availability.consistent);
}

/// Disagreeing aliases use the maximum and are flagged.
#[test]
fn alias_disagreement_is_flagged() {
    let routes = vec![
        route("m1", "pool-a", Some(90)),
        route("m2", "pool-a", Some(80)),
    ];
    let availability = pool_available(&routes);
    assert_eq!(availability.available, Some(90));
    assert!(!availability.consistent);
    assert!(!availability.notes.is_empty());
}

/// Unknown availability is not zero: no deficit is booked against it.
#[test]
fn unknown_availability_books_no_deficit() {
    let routes = vec![route("m1", "pool-a", None)];
    let availability = pool_available(&routes);
    assert_eq!(availability.available, None);
    assert_eq!(deficit(Some(120), None), 0);
    assert_eq!(deficit(Some(120), Some(90)), 30);
    assert_eq!(deficit(Some(80), Some(90)), 0);
    assert_eq!(deficit(None, Some(90)), 0);
}

/// AE12 end to end: recommendation 120 against confirmed 90 leaves a
/// deficit of 30 req/min.
#[test]
fn ae12_deficit_is_30() {
    let recommended = recommend_separate(80, 1.25, 0.20).unwrap();
    let availability = pool_available(&[
        route("model", "pool-a", Some(90)),
        route("model-alias", "pool-a", Some(90)),
    ]);
    assert_eq!(recommended, 120);
    assert_eq!(availability.available, Some(90));
    assert_eq!(deficit(Some(recommended), availability.available), 30);
}

// ---------------------------------------------------------------------------
// Largest-route loss without forbidden redistribution (R59)
// ---------------------------------------------------------------------------

#[test]
fn largest_route_loss_keeps_surviving_aliases() {
    let mut forbidden = route("f1", "pool-forbidden", Some(1000));
    forbidden.allowed = false;
    let routes = vec![
        route("a1", "pool-a", Some(100)),
        route("b1", "pool-b", Some(60)),
        route("b2", "pool-b", Some(60)),
        forbidden,
    ];
    // Total 160. Losing a1 (largest) leaves pool B = 60; losing b1 leaves
    // pool B alive on b2 = 160. Worst case is a1.
    let loss = largest_route_loss(&routes);
    assert_eq!(loss.lost_route.as_deref(), Some("a1"));
    assert_eq!(loss.remaining, Some(60));
    assert!(!loss.notes.is_empty());
}

#[test]
fn largest_route_loss_of_only_route() {
    let loss = largest_route_loss(&[route("only", "pool-a", Some(50))]);
    assert_eq!(loss.lost_route.as_deref(), Some("only"));
    assert_eq!(loss.remaining, None);
    assert!(
        loss.notes
            .iter()
            .any(|note| note.contains("no routes remain"))
    );
}

// ---------------------------------------------------------------------------
// Rights bound and history gaps (R60, AE13)
// ---------------------------------------------------------------------------

/// AE13: 100 people x 100/day = 10 000 upper edge, available 6 000, but no
/// automatic deficit of 4 000. Without history the bound is a scenario.
#[test]
fn ae13_upper_bound_books_no_deficit() {
    let bound = rights_upper_bound(Some(100), 100, &[Some(6000)], Some(6000), false);
    assert_eq!(bound.upper_bound, Some(6000));
    assert_eq!(bound.booked_deficit, 0);
    assert!(bound.scenario);
}

/// Unlimited right with no common ceiling: no finite upper edge (R60).
#[test]
fn unlimited_right_has_no_upper_edge() {
    let bound = rights_upper_bound(None, 100, &[None], None, true);
    assert_eq!(bound.upper_bound, None);
    assert_eq!(bound.booked_deficit, 0);
    assert!(!bound.scenario);
}

#[test]
fn intersecting_ceilings_take_the_minimum() {
    let bound = rights_upper_bound(Some(100), 100, &[Some(8000), None], None, true);
    assert_eq!(bound.upper_bound, Some(8000));
}

/// Incomplete history yields a scenario range, never a bare point (R60).
#[test]
fn incomplete_history_gives_range_not_point() {
    let assessment = assess_separate(&[10, 20, 30], WINDOW_MINUTES, 1.0, 0.0, 50.0).unwrap();
    // Point: rank ceil(0.5*3) = 2 -> 20. Upper: gaps assumed at peak 30.
    assert_eq!(assessment.recommended, Some(20));
    assert_eq!(assessment.recommended_upper, Some(30));
    assert!(assessment.scenario);
    assert!(assessment.history_coverage < 1.0);
}

/// No observations at all: no numbers, not zeros (R60).
#[test]
fn empty_history_has_no_numbers() {
    let assessment = assess_separate(&[], WINDOW_MINUTES, 1.0, 0.0, 99.0).unwrap();
    assert_eq!(assessment.recommended, None);
    assert_eq!(assessment.recommended_upper, None);
    assert_eq!(assessment.history_coverage, 0.0);
    assert!(assessment.scenario);
}

#[test]
fn full_window_history_is_not_scenario() {
    let series = vec![7u64; WINDOW_MINUTES];
    let assessment = assess_separate(&series, WINDOW_MINUTES, 1.0, 0.0, 99.0).unwrap();
    assert_eq!(assessment.recommended, Some(7));
    assert_eq!(assessment.recommended_upper, Some(7));
    assert!(!assessment.scenario);
}

// ---------------------------------------------------------------------------
// Window, padding, scenarios, misc pure math
// ---------------------------------------------------------------------------

#[test]
fn demand_window_covers_28_full_days() {
    let now = Utc.with_ymd_and_hms(2026, 12, 15, 10, 0, 0).unwrap();
    let (start, end) = demand_window_28d(now);
    assert_eq!(start, Utc.with_ymd_and_hms(2026, 11, 17, 0, 0, 0).unwrap());
    assert_eq!(end, Utc.with_ymd_and_hms(2026, 12, 15, 0, 0, 0).unwrap());
    assert_eq!((end - start).num_days(), DEMAND_WINDOW_DAYS);
}

#[test]
fn padding_assumes_gaps_look_like_peak() {
    assert_eq!(pad_with_peak(&[3, 7], 5), vec![3, 7, 7, 7, 7]);
    assert_eq!(pad_with_peak(&[3, 7], 2), vec![3, 7]);
    assert_eq!(pad_with_peak(&[], 3), vec![0, 0, 0]);
}

#[test]
fn new_user_scenario_scales_actives() {
    assert_eq!(new_user_demand(100, 0.5, 1.0, 0.0).unwrap(), 50);
    assert_eq!(new_user_demand(0, 0.5, 1.0, 0.0).unwrap(), 0);
    assert!(new_user_demand(100, -0.5, 1.0, 0.0).is_err());
}

#[test]
fn concurrency_from_rate_marks_unknown_latency() {
    assert_eq!(concurrency_from_rate(100, Some(30.0)), (50, false));
    assert_eq!(concurrency_from_rate(100, None), (100, true));
    assert_eq!(concurrency_from_rate(0, Some(30.0)), (0, false));
}

#[test]
fn resource_row_never_books_unknown_deficit() {
    let row = build_resource_row(ResourceInputs {
        kind: ResourceKind::Rate,
        observed_peak: Some(80),
        recommended: Some(120),
        recommended_upper: Some(150),
        theoretical_limit: None,
        available: None,
        history_coverage: 1.0,
        estimated: false,
        notes: Vec::new(),
    });
    assert_eq!(row.unit, "requests/min");
    assert_eq!(row.deficit, 0);
    assert!(
        row.notes
            .iter()
            .any(|note| note.contains("unknown, not zero"))
    );
    assert!(row.notes.iter().any(|note| note.contains("unlimited")));
}

#[test]
fn coverage_targets_have_sane_defaults() {
    let targets = CoverageTargets::defaults();
    assert_eq!(targets.subscriber_pct, 99.0);
    assert_eq!(targets.free_pct, 95.0);
    assert!(targets.validate().is_ok());
    let bad = CoverageTargets {
        subscriber_pct: 0.0,
        ..targets
    };
    assert!(bad.validate().is_err());
}
