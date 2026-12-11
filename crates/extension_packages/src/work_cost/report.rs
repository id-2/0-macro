//! Cost report aggregation per step, session, and deduplicated child family.

use super::pricing::{
    BudgetStatus, CacheSplit, CallCost, PricingTable, UsageCall, budget_status, price_call, round6,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StepCost {
    pub step_index: u32,
    pub cost_usd: f64,
    pub unpriced_calls: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChildCost {
    pub session_id: String,
    pub cost_usd: f64,
    pub unpriced_calls: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkCostReport {
    pub session_id: String,
    pub pricing_version: u64,
    pub currency: String,
    pub display_currency: String,
    pub exchange_rate: f64,
    pub steps: Vec<StepCost>,
    pub session_total_usd: f64,
    pub children: Vec<ChildCost>,
    pub family_total_usd: f64,
    pub family_total_display: f64,
    pub cache_split: CacheSplit,
    pub partial: bool,
    pub calls: Vec<CallCost>,
    pub budget: Option<BudgetStatus>,
}

#[allow(clippy::too_many_arguments)]
pub fn compute_report(
    root_session_id: &str,
    family_session_ids: &[String],
    raw_calls: &[UsageCall],
    pricing: &PricingTable,
    display_currency: &str,
    exchange_rate: f64,
    budget_cap_usd: Option<f64>,
    budget_includes_children: bool,
) -> WorkCostReport {
    let family_set: BTreeSet<&str> = family_session_ids.iter().map(String::as_str).collect();
    // Deduplicate calls by call_id so even duplicated usage rows never double-count.
    let mut seen_call_ids: BTreeSet<&str> = BTreeSet::new();
    let mut priced_calls: Vec<CallCost> = Vec::new();
    let mut step_totals: BTreeMap<u32, (f64, usize)> = BTreeMap::new();
    let mut child_totals: BTreeMap<String, (f64, usize)> = BTreeMap::new();

    let mut session_total_usd = 0.0;
    let mut family_total_usd = 0.0;
    let mut cache_read_usd = 0.0;
    let mut cache_write_usd = 0.0;
    let mut partial = false;

    for call in raw_calls {
        if !family_set.contains(call.session_id.as_str()) {
            continue;
        }
        if !seen_call_ids.insert(call.call_id.as_str()) {
            continue;
        }
        let priced = price_call(call, pricing);
        if priced.unpriced {
            partial = true;
        }
        let amount = priced.cost_usd.unwrap_or(0.0);
        cache_read_usd += priced.cache_read_usd;
        cache_write_usd += priced.cache_write_usd;
        family_total_usd += amount;

        if call.session_id == root_session_id {
            session_total_usd += amount;
            let entry = step_totals.entry(call.step_index).or_insert((0.0, 0));
            entry.0 += amount;
            if priced.unpriced {
                entry.1 += 1;
            }
        } else {
            let entry = child_totals
                .entry(call.session_id.clone())
                .or_insert((0.0, 0));
            entry.0 += amount;
            if priced.unpriced {
                entry.1 += 1;
            }
        }
        priced_calls.push(priced);
    }

    let steps: Vec<StepCost> = step_totals
        .into_iter()
        .map(|(step_index, (cost, unpriced_calls))| StepCost {
            step_index,
            cost_usd: round6(cost),
            unpriced_calls,
        })
        .collect();

    let children: Vec<ChildCost> = child_totals
        .into_iter()
        .map(|(session_id, (cost, unpriced_calls))| ChildCost {
            session_id,
            cost_usd: round6(cost),
            unpriced_calls,
        })
        .collect();

    let session_total_usd = round6(session_total_usd);
    let family_total_usd = round6(family_total_usd);
    let safe_rate = if exchange_rate.is_finite() && exchange_rate > 0.0 {
        exchange_rate
    } else {
        1.0
    };
    let budget_basis = if budget_includes_children {
        family_total_usd
    } else {
        session_total_usd
    };
    let budget = budget_cap_usd.and_then(|cap| budget_status(budget_basis, cap));

    WorkCostReport {
        session_id: root_session_id.to_owned(),
        pricing_version: pricing.version,
        currency: pricing.currency.clone(),
        display_currency: display_currency.to_ascii_uppercase(),
        exchange_rate: safe_rate,
        steps,
        session_total_usd,
        children,
        family_total_usd,
        family_total_display: round6(family_total_usd * safe_rate),
        cache_split: CacheSplit {
            read_usd: round6(cache_read_usd),
            write_usd: round6(cache_write_usd),
        },
        partial,
        calls: priced_calls,
        budget,
    }
}
