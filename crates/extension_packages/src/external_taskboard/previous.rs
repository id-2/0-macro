//! Previous release `0.1.0` of `rox.external-taskboard` (rollback target).

use super::{
    ExternalTaskboard, HttpTransport, PackageError, ProjectBinding, SyncState, TaskboardHost,
};
use serde_json::Value;

pub const VERSION: &str = "0.1.0";

pub struct ExternalTaskboardV010;

impl ExternalTaskboardV010 {
    pub const HANDLERS: &'static [&'static str] = ExternalTaskboard::HANDLERS;

    pub fn sync_project<H: TaskboardHost, T: HttpTransport>(
        host: &H,
        transport: &T,
        binding: &ProjectBinding,
        token: &str,
    ) -> Result<SyncState, PackageError> {
        ExternalTaskboard::sync_project(host, transport, binding, token)
    }

    pub fn call_tool<H: TaskboardHost>(
        host: &H,
        contribution_id: &str,
        input: &Value,
    ) -> Result<Value, PackageError> {
        ExternalTaskboard::call_tool(host, contribution_id, input)
    }
}
