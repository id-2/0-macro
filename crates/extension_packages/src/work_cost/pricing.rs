//! Pure pricing & budget math (MIT-adapted from `kalindudc/burn` `src/prices.ts`
//! and `src/budget.ts`, Copyright (c) 2026 Kalindu De Costa).
//! No hardcoded price tables: all rates come strictly from Rox `PricingTable`.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const TOKENS_PER_MILLION: f64 = 1_000_000.0;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelRate {
    /// USD per 1M input tokens.
    pub input_per_million: f64,
    /// USD per 1M output tokens.
    pub output_per_million: f64,
    /// Optional USD per 1M cache-read tokens.
    pub cache_read_per_million: Option<f64>,
    /// Optional USD per 1M cache-write tokens.
    pub cache_write_per_million: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PricingTable {
    pub version: u64,
    pub currency: String,
    pub models: BTreeMap<String, ModelRate>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenUsage {
    pub input: u64,
    pub output: u64,
    pub cache_read: u64,
    pub cache_write: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageCall {
    pub call_id: String,
    pub session_id: String,
    pub step_index: u32,
    pub model: String,
    pub tokens: TokenUsage,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CacheSplit {
    pub read_usd: f64,
    pub write_usd: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CallCost {
    pub call_id: String,
    pub session_id: String,
    pub step_index: u32,
    pub model: String,
    pub tokens: TokenUsage,
    pub cost_usd: Option<f64>,
    pub cache_read_usd: f64,
    pub cache_write_usd: f64,
    pub unpriced: bool,
    pub unpriced_reason: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BudgetAlert {
    None,
    Near,
    Over,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BudgetStatus {
    pub cap_usd: f64,
    pub spent_usd: f64,
    pub ratio: f64,
    pub alert: BudgetAlert,
}

/// Computes cost of one call using `pricing`. Never invents rates:
/// if model is absent or non-zero cache tokens lack a rate, marks `unpriced = true`
/// and `cost_usd = None` so nothing is fabricated into totals.
pub fn price_call(call: &UsageCall, pricing: &PricingTable) -> CallCost {
    let Some(rate) = pricing.models.get(&call.model) else {
        return CallCost {
            call_id: call.call_id.clone(),
            session_id: call.session_id.clone(),
            step_index: call.step_index,
            model: call.model.clone(),
            tokens: call.tokens.clone(),
            cost_usd: None,
            cache_read_usd: 0.0,
            cache_write_usd: 0.0,
            unpriced: true,
            unpriced_reason: Some(format!("no tariff rate for model {}", call.model)),
        };
    };

    if call.tokens.cache_read > 0 && rate.cache_read_per_million.is_none() {
        return CallCost {
            call_id: call.call_id.clone(),
            session_id: call.session_id.clone(),
            step_index: call.step_index,
            model: call.model.clone(),
            tokens: call.tokens.clone(),
            cost_usd: None,
            cache_read_usd: 0.0,
            cache_write_usd: 0.0,
            unpriced: true,
            unpriced_reason: Some("missing cache_read tariff rate".to_owned()),
        };
    }

    if call.tokens.cache_write > 0 && rate.cache_write_per_million.is_none() {
        return CallCost {
            call_id: call.call_id.clone(),
            session_id: call.session_id.clone(),
            step_index: call.step_index,
            model: call.model.clone(),
            tokens: call.tokens.clone(),
            cost_usd: None,
            cache_read_usd: 0.0,
            cache_write_usd: 0.0,
            unpriced: true,
            unpriced_reason: Some("missing cache_write tariff rate".to_owned()),
        };
    }

    let input_usd = (call.tokens.input as f64) * rate.input_per_million / TOKENS_PER_MILLION;
    let output_usd = (call.tokens.output as f64) * rate.output_per_million / TOKENS_PER_MILLION;
    let cache_read_usd = (call.tokens.cache_read as f64)
        * rate.cache_read_per_million.unwrap_or(0.0)
        / TOKENS_PER_MILLION;
    let cache_write_usd = (call.tokens.cache_write as f64)
        * rate.cache_write_per_million.unwrap_or(0.0)
        / TOKENS_PER_MILLION;
    let total = round6(input_usd + output_usd + cache_read_usd + cache_write_usd);

    CallCost {
        call_id: call.call_id.clone(),
        session_id: call.session_id.clone(),
        step_index: call.step_index,
        model: call.model.clone(),
        tokens: call.tokens.clone(),
        cost_usd: Some(total),
        cache_read_usd: round6(cache_read_usd),
        cache_write_usd: round6(cache_write_usd),
        unpriced: false,
        unpriced_reason: None,
    }
}

pub fn budget_status(spent_usd: f64, cap_usd: f64) -> Option<BudgetStatus> {
    if !cap_usd.is_finite() || cap_usd <= 0.0 {
        return None;
    }
    let ratio = spent_usd / cap_usd;
    let alert = if ratio >= 1.0 {
        BudgetAlert::Over
    } else if ratio >= 0.8 {
        BudgetAlert::Near
    } else {
        BudgetAlert::None
    };
    Some(BudgetStatus {
        cap_usd: round6(cap_usd),
        spent_usd: round6(spent_usd),
        ratio: round6(ratio),
        alert,
    })
}

pub fn round6(v: f64) -> f64 {
    (v * 1_000_000.0).round() / 1_000_000.0
}
