//! Whether one of Macro's own tools may run in this turn.
//!
//! The sandboxed runtimes reach Macro's tools through the egress proxy, which
//! resolves the selected actor and holds calls whose account differs from
//! the verified requester. This runtime applies that policy before each native
//! call and passes the resolved identity into dispatch. Remote MCP tools use
//! the proxy gate, after [`NativeToolGate::refuse_remote_mcp`] says the session
//! may call them at all.

use std::pin::Pin;

use agent_session_core::model::AgentSessionId;

/// What became of the question.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NativeToolVerdict {
    /// Run without an account override: identity-free tools and ungated test hosts.
    Run,
    /// Run with this verified user's access, preserving the session's billing identity.
    RunAs(rox_user_id::user_id::RoxUserIdStr<'static>),
    /// As [`Self::RunAs`], for a personal bot's call its owner approved: what
    /// it does counts as approved, so it may start another agent.
    RunApproved(rox_user_id::user_id::RoxUserIdStr<'static>),
    /// Do not; this is what the model is told instead.
    Refuse(String),
}

/// Resolves the account and, when needed, waits for owner approval before dispatch.
/// Object-safe so the engine holds it erased.
pub trait NativeToolGate: Send + Sync + 'static {
    /// May `session` run `tool` with `arguments` now?
    fn check<'a>(
        &'a self,
        session: AgentSessionId,
        tool: &'a str,
        arguments: &'a serde_json::Value,
    ) -> Pin<Box<dyn Future<Output = NativeToolVerdict> + Send + 'a>>;

    /// May `session` call `tool`, an MCP tool of any server but the harness's
    /// internal one (connected apps, custom servers, previews), at all? The
    /// egress proxy still resolves its account and approvals; this refuses
    /// calls the session's scope never makes, and holds a personal bot's to
    /// its owner's action modes. `server` is the one the tool was registered
    /// under. `Some` is the refusal the model is told. Required, so a gate
    /// that wraps another decides it rather than letting every call through.
    fn refuse_remote_mcp<'a>(
        &'a self,
        session: AgentSessionId,
        server: Option<&'a str>,
        tool: &'a str,
        arguments: &'a serde_json::Value,
    ) -> Pin<Box<dyn Future<Output = Option<String>> + Send + 'a>>;

    /// Whether running a program in `session` may wait for the owner: they
    /// are asked about a personal bot's requests before its execution
    /// answers. The turn then waits on a person rather than hanging. Only a
    /// gate that asks them says yes, and one that wraps it passes that on.
    fn programs_wait_for_owner<'a>(
        &'a self,
        _session: AgentSessionId,
    ) -> Pin<Box<dyn Future<Output = bool> + Send + 'a>> {
        Box::pin(async { false })
    }
}

/// The tool that runs a program, whose host may ask the owner about it.
pub const EXECUTE_CODE_TOOL: &str = "ExecuteCode";

/// Lets every call through: tests, and tooling with no owner to ask.
#[derive(Clone, Copy, Debug, Default)]
pub struct UngatedNativeTools;

impl NativeToolGate for UngatedNativeTools {
    fn check<'a>(
        &'a self,
        _session: AgentSessionId,
        _tool: &'a str,
        _arguments: &'a serde_json::Value,
    ) -> Pin<Box<dyn Future<Output = NativeToolVerdict> + Send + 'a>> {
        Box::pin(async { NativeToolVerdict::Run })
    }

    fn refuse_remote_mcp<'a>(
        &'a self,
        _session: AgentSessionId,
        _server: Option<&'a str>,
        _tool: &'a str,
        _arguments: &'a serde_json::Value,
    ) -> Pin<Box<dyn Future<Output = Option<String>> + Send + 'a>> {
        Box::pin(async { None })
    }
}
