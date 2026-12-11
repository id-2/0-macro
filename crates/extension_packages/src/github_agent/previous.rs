//! Previous release `0.1.0` of `rox.github-agent` (rollback target).
//! Shares the storage layout with `0.1.1`; `0.1.0` uses the fixed 200-line
//! diff fragment cap without the `max-diff-lines` setting added in `0.1.1`.

use super::{GithubAgent, GithubClient, GithubHost, HttpTransport, PackageError, ToolCall};
use serde_json::Value;

pub const VERSION: &str = "0.1.0";

pub struct GithubAgentV010;

impl GithubAgentV010 {
    pub const HANDLERS: &'static [&'static str] = GithubAgent::HANDLERS;

    pub fn call_tool<H: GithubHost, T: HttpTransport>(
        host: &H,
        client: &GithubClient<T>,
        call: &ToolCall,
    ) -> Result<Value, PackageError> {
        GithubAgent::call_tool(host, client, call)
    }

    pub fn run_sync<H: GithubHost, T: HttpTransport>(
        host: &H,
        client: &GithubClient<T>,
    ) -> Result<Value, PackageError> {
        GithubAgent::run_sync(host, client)
    }
}
