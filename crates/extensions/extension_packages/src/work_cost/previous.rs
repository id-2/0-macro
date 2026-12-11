//! Previous release `0.1.0` of `rox.work-cost` (rollback target).

use super::{PackageError, WorkCost, WorkCostHost};
use serde_json::Value;

pub const VERSION: &str = "0.1.0";

pub struct WorkCostV010;

impl WorkCostV010 {
    pub const HANDLERS: &'static [&'static str] = WorkCost::HANDLERS;

    pub fn call_tool<H: WorkCostHost>(
        host: &H,
        contribution_id: &str,
        input: &Value,
    ) -> Result<Value, PackageError> {
        WorkCost::call_tool(host, contribution_id, input)
    }
}
