//! Previous release `0.1.0` of `rox.project-memory` (rollback target).

use super::{PackageError, ProjectMemory, ProjectMemoryHost, ToolCall};
use serde_json::Value;

pub const VERSION: &str = "0.1.0";

pub struct ProjectMemoryV010;

impl ProjectMemoryV010 {
    pub const HANDLERS: &'static [&'static str] = ProjectMemory::HANDLERS;

    pub fn call_tool<H: ProjectMemoryHost>(
        host: &H,
        call: &ToolCall,
    ) -> Result<Value, PackageError> {
        ProjectMemory::call_tool(host, call)
    }
}
