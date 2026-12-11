//! Server module of `rox.work-cost` (B18, adapted from `kalindudc/burn` MIT).
//!
//! Calculates step, session, and deduplicated child-task cost strictly from Rox
//! `ai_usage` and `ai_effective_pricing` records with tariff version, currency,
//! cached token split, and explicit unpriced flags (never invents rates).

pub mod family;
pub mod previous;
pub mod pricing;
pub mod report;

#[cfg(test)]
mod test;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Mutex;

pub use family::{SessionEdge, collect_family};
pub use pricing::{
    BudgetAlert, BudgetStatus, CacheSplit, CallCost, ModelRate, PricingTable, TokenUsage,
    UsageCall, budget_status, price_call,
};
pub use report::{ChildCost, StepCost, WorkCostReport, compute_report};

pub const PACKAGE_ID: &str = "rox.work-cost";
pub const VERSION: &str = "0.1.1";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackageError {
    pub code: &'static str,
    pub detail: String,
}

impl PackageError {
    pub fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }
}

#[derive(Default)]
pub struct WorkCostCache {
    entries: Mutex<BTreeMap<String, Value>>,
}

impl WorkCostCache {
    pub fn set(&self, key: &str, value: Value) {
        self.entries.lock().unwrap().insert(key.to_owned(), value);
    }

    pub fn len(&self) -> usize {
        self.entries.lock().unwrap().len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn clear_all(&self) -> usize {
        let mut g = self.entries.lock().unwrap();
        let n = g.len();
        g.clear();
        n
    }
}

pub trait WorkCostHost {
    fn has_usage_permission(&self) -> bool;
    fn display_currency(&self) -> String {
        "USD".to_owned()
    }
    fn exchange_rate(&self) -> f64 {
        1.0
    }
    fn session_budget_usd(&self) -> Option<f64> {
        None
    }
    fn budget_includes_children(&self) -> bool {
        false
    }
    fn load_pricing(&self) -> Result<PricingTable, PackageError>;
    fn load_session_edges(&self) -> Result<Vec<SessionEdge>, PackageError>;
    fn load_usage_for_sessions(
        &self,
        session_ids: &[String],
    ) -> Result<Vec<UsageCall>, PackageError>;
    fn cache(&self) -> &WorkCostCache;
}

pub struct WorkCost;

impl WorkCost {
    pub const HANDLERS: &'static [&'static str] = &["toolCostStatus", "onTurnFinished"];

    pub fn call_tool<H: WorkCostHost>(
        host: &H,
        contribution_id: &str,
        input: &Value,
    ) -> Result<Value, PackageError> {
        if contribution_id != "cost-status" {
            return Err(PackageError::new(
                "not_found",
                format!("unknown tool {contribution_id}"),
            ));
        }
        if !host.has_usage_permission() {
            return Err(PackageError::new(
                "permission_denied",
                "PERMISSION_MISSING: sessions/usage read permission is not granted",
            ));
        }
        let session_id = input
            .get("sessionId")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| PackageError::new("invalid_input", "sessionId is required"))?;
        let include_children = input
            .get("includeChildren")
            .and_then(Value::as_bool)
            .unwrap_or(true);

        let pricing = host.load_pricing()?;
        let edges = host.load_session_edges()?;
        let family_ids = if include_children {
            collect_family(session_id, &edges)
        } else {
            vec![session_id.to_owned()]
        };
        let calls = host.load_usage_for_sessions(&family_ids)?;
        let report = compute_report(
            session_id,
            &family_ids,
            &calls,
            &pricing,
            &host.display_currency(),
            host.exchange_rate(),
            host.session_budget_usd(),
            host.budget_includes_children(),
        );
        let val = json!(report);
        host.cache()
            .set(&format!("report/{session_id}"), val.clone());
        Ok(val)
    }

    pub fn on_turn_finished<H: WorkCostHost>(
        host: &H,
        session_id: &str,
    ) -> Result<Value, PackageError> {
        Self::call_tool(
            host,
            "cost-status",
            &json!({ "sessionId": session_id, "includeChildren": true }),
        )
    }

    pub fn delete_data<H: WorkCostHost>(host: &H) -> usize {
        host.cache().clear_all()
    }
}
