//! Acceptance (B18-T1 exact numbers), negative (B18-T2 unpriced), and cleanup
//! (B18-T3 revoke & delete-data) tests for `rox.work-cost`.

use super::*;
use serde_json::json;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

struct FakeCostHost {
    has_perm: AtomicBool,
    usage_reads: AtomicUsize,
    pricing: PricingTable,
    edges: Vec<SessionEdge>,
    calls: Vec<UsageCall>,
    budget: Option<f64>,
    cache: WorkCostCache,
}

impl WorkCostHost for FakeCostHost {
    fn has_usage_permission(&self) -> bool {
        self.has_perm.load(Ordering::SeqCst)
    }
    fn session_budget_usd(&self) -> Option<f64> {
        self.budget
    }
    fn budget_includes_children(&self) -> bool {
        true
    }
    fn load_pricing(&self) -> Result<PricingTable, PackageError> {
        Ok(self.pricing.clone())
    }
    fn load_session_edges(&self) -> Result<Vec<SessionEdge>, PackageError> {
        Ok(self.edges.clone())
    }
    fn load_usage_for_sessions(
        &self,
        session_ids: &[String],
    ) -> Result<Vec<UsageCall>, PackageError> {
        self.usage_reads.fetch_add(1, Ordering::SeqCst);
        Ok(self
            .calls
            .iter()
            .filter(|c| session_ids.iter().any(|s| s == &c.session_id))
            .cloned()
            .collect())
    }
    fn cache(&self) -> &WorkCostCache {
        &self.cache
    }
}

fn pricing_v7() -> PricingTable {
    let mut models = BTreeMap::new();
    models.insert(
        "rox-pro".to_owned(),
        ModelRate {
            input_per_million: 2.0,
            output_per_million: 10.0,
            cache_read_per_million: Some(0.2),
            cache_write_per_million: Some(2.5),
        },
    );
    models.insert(
        "rox-no-cache-write".to_owned(),
        ModelRate {
            input_per_million: 1.0,
            output_per_million: 5.0,
            cache_read_per_million: Some(0.1),
            cache_write_per_million: None,
        },
    );
    PricingTable {
        version: 7,
        currency: "USD".to_owned(),
        models,
    }
}

#[test]
fn b18_success_exact_step_session_shared_child_once_and_tariff_version() {
    // Shared child C is referenced by S AND by sibling worker W (and W->S cycle to test cycle guard).
    let host = FakeCostHost {
        has_perm: AtomicBool::new(true),
        usage_reads: AtomicUsize::new(0),
        pricing: pricing_v7(),
        edges: vec![
            SessionEdge {
                parent_id: "S".to_owned(),
                child_id: "C".to_owned(),
            },
            SessionEdge {
                parent_id: "S".to_owned(),
                child_id: "W".to_owned(),
            },
            SessionEdge {
                parent_id: "W".to_owned(),
                child_id: "C".to_owned(),
            },
            SessionEdge {
                parent_id: "C".to_owned(),
                child_id: "S".to_owned(),
            },
        ],
        calls: vec![
            UsageCall {
                call_id: "u1".to_owned(),
                session_id: "S".to_owned(),
                step_index: 1,
                model: "rox-pro".to_owned(),
                tokens: TokenUsage {
                    input: 1_000_000,
                    output: 100_000,
                    cache_read: 0,
                    cache_write: 0,
                },
            },
            UsageCall {
                call_id: "u2".to_owned(),
                session_id: "S".to_owned(),
                step_index: 2,
                model: "rox-pro".to_owned(),
                tokens: TokenUsage {
                    input: 0,
                    output: 0,
                    cache_read: 500_000,
                    cache_write: 0,
                },
            },
            UsageCall {
                call_id: "u3".to_owned(),
                session_id: "C".to_owned(),
                step_index: 1,
                model: "rox-pro".to_owned(),
                tokens: TokenUsage {
                    input: 0,
                    output: 200_000,
                    cache_read: 0,
                    cache_write: 0,
                },
            },
        ],
        budget: Some(6.0),
        cache: WorkCostCache::default(),
    };

    let val = WorkCost::call_tool(
        &host,
        "cost-status",
        &json!({ "sessionId": "S", "includeChildren": true }),
    )
    .expect("cost-status ok");
    let report: WorkCostReport = serde_json::from_value(val).unwrap();

    assert_eq!(report.pricing_version, 7);
    assert_eq!(report.currency, "USD");
    assert!(!report.partial);
    assert_eq!(report.steps.len(), 2);
    assert_eq!(report.steps[0].cost_usd, 3.0);
    assert_eq!(report.steps[1].cost_usd, 0.1);
    assert_eq!(report.session_total_usd, 3.1);
    assert_eq!(report.children.len(), 1);
    assert_eq!(report.children[0].session_id, "C");
    assert_eq!(report.children[0].cost_usd, 2.0);
    assert_eq!(report.family_total_usd, 5.1);
    assert_eq!(report.cache_split.read_usd, 0.1);
    assert_eq!(report.cache_split.write_usd, 0.0);
    // 5.1 / 6.0 = 0.85 >= 0.8 -> Near budget alert.
    assert_eq!(report.budget.unwrap().alert, BudgetAlert::Near);
}

#[test]
fn b18_negative_unknown_price_and_missing_cache_write_rate_marked_unpriced_with_zero_fabricated_cost()
 {
    let host = FakeCostHost {
        has_perm: AtomicBool::new(true),
        usage_reads: AtomicUsize::new(0),
        pricing: pricing_v7(),
        edges: vec![],
        calls: vec![
            UsageCall {
                call_id: "unk-1".to_owned(),
                session_id: "S".to_owned(),
                step_index: 1,
                model: "unknown-x".to_owned(),
                tokens: TokenUsage {
                    input: 0,
                    output: 50_000,
                    cache_read: 0,
                    cache_write: 0,
                },
            },
            UsageCall {
                call_id: "unk-2".to_owned(),
                session_id: "S".to_owned(),
                step_index: 2,
                model: "rox-no-cache-write".to_owned(),
                tokens: TokenUsage {
                    input: 10_000,
                    output: 0,
                    cache_read: 0,
                    cache_write: 10_000,
                },
            },
        ],
        budget: None,
        cache: WorkCostCache::default(),
    };

    let val = WorkCost::call_tool(&host, "cost-status", &json!({ "sessionId": "S" })).unwrap();
    let report: WorkCostReport = serde_json::from_value(val).unwrap();
    assert!(report.partial);
    assert_eq!(report.session_total_usd, 0.0);
    assert_eq!(report.family_total_usd, 0.0);
    assert_eq!(report.calls.len(), 2);
    for c in &report.calls {
        assert!(c.unpriced);
        assert_eq!(c.cost_usd, None);
    }
}

#[test]
fn b18_cleanup_revoked_permission_reads_zero_rows_and_delete_data_clears_cache() {
    let host = FakeCostHost {
        has_perm: AtomicBool::new(true),
        usage_reads: AtomicUsize::new(0),
        pricing: pricing_v7(),
        edges: vec![],
        calls: vec![],
        budget: None,
        cache: WorkCostCache::default(),
    };
    WorkCost::call_tool(&host, "cost-status", &json!({ "sessionId": "S" })).unwrap();
    assert_eq!(host.cache.len(), 1);
    let reads_before = host.usage_reads.load(Ordering::SeqCst);

    // Revoke permission -> refuses immediately with 0 usage reads.
    host.has_perm.store(false, Ordering::SeqCst);
    let err = WorkCost::call_tool(&host, "cost-status", &json!({ "sessionId": "S" })).unwrap_err();
    assert_eq!(err.code, "permission_denied");
    assert_eq!(host.usage_reads.load(Ordering::SeqCst), reads_before);

    // delete_data wipes cache only.
    assert_eq!(WorkCost::delete_data(&host), 1);
    assert!(host.cache.is_empty());
    assert_eq!(previous::VERSION, "0.1.0");
}
