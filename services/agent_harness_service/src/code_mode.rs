//! Composition of code execution credentials with the harness's owner approval gate.
use async_trait::async_trait;
use code_execution_core::{RunEnvironment, SdkEndpoints};
use rox_user_id::user_id::RoxUserIdStr;
use std::sync::Arc;
use tokio_util::sync::CancellationToken;
use {
    agent_code_mode_core::CodeModeError, agent_code_mode_core::ExecutionCredentials,
    agent_code_mode_core::ExecutionIdentity, agent_code_mode_core::IssuedRun,
    agent_code_mode_core::UserExecutionCredentials,
};
use {agent_correlation_core::CorrelationRepository, agent_correlation_core::SessionScope};
use {
    agent_egress_outbound::rox_mcp::RoxApiTokenSigner,
    agent_egress_outbound::rox_mcp::SignedCorrelation,
};
use {agent_inmem_core::tool_gate::NativeToolGate, agent_inmem_core::tool_gate::NativeToolVerdict};

pub struct RunCredentials {
    pub signer: RoxApiTokenSigner,
    pub correlations: agent_correlation_outbound::PgCorrelationRepository,
    pub gate: Arc<dyn NativeToolGate>,
    pub endpoints: SdkEndpoints,
    pub scopes: Arc<dyn SessionScopes>,
}

/// Which narrower scope a session's code runs in, decided where its
/// credential is minted. Every service that accepts the credential refuses
/// requests outside it.
#[async_trait]
pub trait SessionScopes: Send + Sync + 'static {
    /// The scope of `session`'s code, if narrower than its person's access.
    async fn scope(&self, session: uuid::Uuid) -> Result<Option<SessionScope>, rootcause::Report>;
}

/// Suggestion generation sessions read, and write only through their own
/// tools and email drafts, until they are deleted: one whose turn ended but
/// is still being stopped, or whose delete was given up, keeps the scope. A
/// background run whose suggestion sends nothing reaches nobody.
pub struct HarnessScopes {
    pub generations: Arc<dyn suggestions_core::ports::GenerationSessions>,
    pub runs: Arc<dyn suggestions_core::ports::RunScopes>,
}

#[async_trait]
impl SessionScopes for HarnessScopes {
    async fn scope(&self, session: uuid::Uuid) -> Result<Option<SessionScope>, rootcause::Report> {
        if self.generations.undeleted(session).await? {
            return Ok(Some(SessionScope::Generation));
        }
        Ok(self
            .runs
            .sends_nothing(session)
            .await?
            .then_some(SessionScope::NoSend))
    }
}

/// The scope of `session`'s code; when it can't be told, no code runs.
async fn scope_of(
    scopes: &dyn SessionScopes,
    session: uuid::Uuid,
) -> Result<Option<SessionScope>, CodeModeError> {
    scopes.scope(session).await.map_err(|error| {
        tracing::error!(?error, "could not read a session's scope");
        CodeModeError::Unavailable
    })
}

/// Hosts that open an address the caller names for anybody who asks. The
/// address can carry out what a personal bot read, and no owner is asked.
const OPEN_ADDRESS_HOSTS: [SdkHost; 1] = [SdkHost::Unfurl];

/// The hosts code in `scope` gets, and how it reaches them. A personal bot's
/// code gets none of [`OPEN_ADDRESS_HOSTS`]. It always goes through the
/// forwarder, whatever the rollout says: services share one gateway address,
/// which is all a direct run is held to, so it would reach the ones left out
/// all the same.
fn reachable(
    scope: Option<SessionScope>,
    endpoints: &SdkEndpoints,
    egress: Egress,
) -> (SdkEndpoints, Egress) {
    let mut endpoints = endpoints.clone();
    if scope != Some(SessionScope::PersonalBot) {
        return (endpoints, egress);
    }
    for host in OPEN_ADDRESS_HOSTS {
        endpoints.hosts.remove(<&'static str>::from(host));
    }
    (endpoints, Egress::Proxied)
}

/// Native tools a scoped session may call: code mode's, which reach the API
/// through its scoped credential, and finding and reading tools.
fn native_tool_allowed(scope: SessionScope, tool: &str) -> bool {
    match scope {
        SessionScope::Generation | SessionScope::NoSend | SessionScope::DryRun => matches!(
            tool,
            "ExecuteCode"
                | "DescribeCodeTools"
                | "ReadCodeDocs"
                | "SearchTools"
                | "LoadTools"
                | "ReadToolResult"
        ),
        // No session runs for an artifact's page yet; when one does, its
        // tools are decided then.
        SessionScope::ArtifactView | SessionScope::ArtifactUse | SessionScope::Mcp => false,
        // Its owner's action modes decide, which the inner gate asks.
        SessionScope::PersonalBot => true,
    }
}

/// [`NativeToolGate`] that refuses a scoped session's native tools outside
/// its scope before asking `inner`.
pub struct ScopedToolGate {
    pub inner: Arc<dyn NativeToolGate>,
    pub scopes: Arc<dyn SessionScopes>,
}

impl NativeToolGate for ScopedToolGate {
    fn check<'a>(
        &'a self,
        session: agent_session_core::model::AgentSessionId,
        tool: &'a str,
        arguments: &'a serde_json::Value,
    ) -> std::pin::Pin<Box<dyn Future<Output = NativeToolVerdict> + Send + 'a>> {
        Box::pin(async move {
            match self.scopes.scope(session.as_uuid()).await {
                Ok(Some(scope)) if !native_tool_allowed(scope, tool) => NativeToolVerdict::Refuse(
                    format!("This session can't use {tool}; it works through code only."),
                ),
                Ok(_) => self.inner.check(session, tool, arguments).await,
                Err(error) => {
                    tracing::error!(?error, "could not read a session's scope");
                    NativeToolVerdict::Refuse(SCOPE_UNREAD.to_owned())
                }
            }
        })
    }

    /// A scoped session calls no remote MCP server's tool directly
    /// (connected apps, custom servers, previews): the egress proxy that
    /// carries the call knows nothing of the scope, and a tool's read-only
    /// hint is its server's own claim. Its code's route to connected apps is
    /// refused by the scope too. A personal bot's owner decides instead.
    fn refuse_remote_mcp<'a>(
        &'a self,
        session: agent_session_core::model::AgentSessionId,
        server: Option<&'a str>,
        tool: &'a str,
        arguments: &'a serde_json::Value,
    ) -> std::pin::Pin<Box<dyn Future<Output = Option<String>> + Send + 'a>> {
        Box::pin(async move {
            match self.scopes.scope(session.as_uuid()).await {
                Ok(None | Some(SessionScope::PersonalBot)) => {
                    self.inner
                        .refuse_remote_mcp(session, server, tool, arguments)
                        .await
                }
                Ok(Some(_)) => Some(format!(
                    "This session can't use {tool}; it reaches no app outside Macro."
                )),
                Err(error) => {
                    tracing::error!(?error, "could not read a session's scope");
                    Some(SCOPE_UNREAD.to_owned())
                }
            }
        })
    }

    fn programs_wait_for_owner<'a>(
        &'a self,
        session: agent_session_core::model::AgentSessionId,
    ) -> std::pin::Pin<Box<dyn Future<Output = bool> + Send + 'a>> {
        self.inner.programs_wait_for_owner(session)
    }
}

/// What the model hears when a session's scope can't be read.
const SCOPE_UNREAD: &str = "Whether this tool may run could not be checked; nothing was done.";

#[async_trait]
impl ExecutionCredentials for RunCredentials {
    async fn approve(
        &self,
        identity: &ExecutionIdentity,
        source: &str,
        cancel: CancellationToken,
    ) -> Result<RoxUserIdStr<'static>, CodeModeError> {
        approve_run(self.gate.as_ref(), identity, source, &cancel).await
    }

    async fn issue(
        &self,
        identity: &ExecutionIdentity,
        actor: RoxUserIdStr<'static>,
        gated: bool,
        _cancel: CancellationToken,
    ) -> Result<IssuedRun, CodeModeError> {
        let scope = scope_of(self.scopes.as_ref(), identity.session.as_uuid()).await?;
        let correlation = self
            .correlations
            .create(
                identity.session.as_uuid(),
                identity.agent_id.as_uuid(),
                scope,
            )
            .await
            .map_err(|error| {
                tracing::error!(?error, "could not persist code-mode correlation");
                CodeModeError::Unavailable
            })?;
        // No refresh credential. Covers the 30-second queue/run deadline plus
        // clock margin; a normal user token expires rather than revoking on exit.
        let token = self
            .signer
            .mint_for_agent(
                &actor,
                60,
                Some(identity.agent_id.as_uuid()),
                None,
                None,
                Some(SignedCorrelation {
                    id: correlation,
                    scope,
                    // The gate sets this for runs it gated.
                    permission_gated: gated,
                }),
            )
            .await
            .map_err(|error| {
                tracing::error!(?error, "could not mint execution credential");
                CodeModeError::Unavailable
            })?;
        let egress = self.egress.egress(&actor).await;
        let (endpoints, egress) = reachable(scope, &self.endpoints, egress);
        Ok(IssuedRun {
            environment: RunEnvironment {
                token,
                endpoints,
                session_id: Some(identity.session.as_uuid()),
                execution_id: Some(identity.execution.as_uuid()),
                unattended: None,
<<<<<<< HEAD
                egress,
||||||| 969dd62ca1
                egress: self.egress.egress(&actor).await,
=======
                sdk_language: false,
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
            },
            acting_user: actor,
        })
    }
}

/// Credentials for public MCP runs: the signed-in user, with no session, and
/// the agent the run's posts are attributed to: an agent caller (a self-hosted
/// agent's call through egress) as itself, any other caller as the Macro bot,
/// labelled with the MCP client's name - the same attribution the direct MCP
/// tools give. The MCP client asks the user before each tool call, so there is
/// no owner gate.
pub struct UserRunCredentials {
    pub signer: RoxApiTokenSigner,
    pub correlations: agent_correlation_outbound::PgCorrelationRepository,
    pub endpoints: SdkEndpoints,
    pub scopes: Arc<dyn SessionScopes>,
}

#[async_trait]
impl UserExecutionCredentials for UserRunCredentials {
    async fn issue(
        &self,
        user: &RoxUserIdStr<'static>,
        caller: &ai_toolset::ToolCaller,
        session: Option<uuid::Uuid>,
        gated: bool,
    ) -> Result<RunEnvironment, CodeModeError> {
        let agent = match caller {
            ai_toolset::ToolCaller::Agent(agent) => *agent,
            ai_toolset::ToolCaller::McpClient { .. } | ai_toolset::ToolCaller::ApiKey => {
                bot_id::ROX_AI_BOT_ID
            }
        };
        let correlation = match session {
            Some(session) => {
                let scope = scope_of(self.scopes.as_ref(), session).await?;
                let id = self
                    .correlations
                    .create(session, agent.as_uuid(), scope)
                    .await
                    .map_err(|error| {
                        tracing::error!(?error, "could not persist code-mode correlation");
                        CodeModeError::Unavailable
                    })?;
                Some(SignedCorrelation {
                    id,
                    scope,
                    permission_gated: gated,
                })
            }
            None => None,
        };
        let egress = self.egress.egress(user).await;
        let scope = correlation.as_ref().and_then(|signed| signed.scope);
        let (endpoints, egress) = reachable(scope, &self.endpoints, egress);
        // Same lifetime as session runs: the 30-second deadline plus clock margin.
        let token = match caller {
            ai_toolset::ToolCaller::Agent(_) => {
                self.signer
                    .mint_for_agent(user, 60, Some(agent.as_uuid()), None, None, correlation)
                    .await
            }
            _ => {
                self.signer
                    .mint_for_mcp(
                        user,
                        60,
                        agent.as_uuid(),
                        caller.via().map(str::to_owned),
                        correlation,
                    )
                    .await
            }
        }
        .map_err(|error| {
            tracing::error!(?error, "could not mint execution credential");
            CodeModeError::Unavailable
        })?;
        Ok(RunEnvironment {
            token,
            endpoints,
            session_id: None,
            execution_id: None,
            unattended: None,
<<<<<<< HEAD
            egress,
||||||| 969dd62ca1
            egress: self.egress.egress(user).await,
=======
            sdk_language: false,
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
        })
    }
}

pub use code_execution_core::sdk_endpoints;

pub mod connected_apps;
pub mod images;
pub mod permissions;
pub mod review_origins;
pub mod reviews;
pub mod teammate_apps;
pub mod ui_commands;
pub mod user_programs;

async fn approve_run(
    gate: &dyn NativeToolGate,
    identity: &ExecutionIdentity,
    source: &str,
    cancel: &CancellationToken,
) -> Result<rox_user_id::user_id::RoxUserIdStr<'static>, CodeModeError> {
    let args = serde_json::json!({"source": source, "acting_as": identity.acting_as, "turn_id": identity.turn});
    let verdict = tokio::select! {
        biased;
        _ = cancel.cancelled() => return Err(CodeModeError::Forbidden),
        verdict = async { gate.check(identity.session, "ExecuteCode", &args).await } => verdict,
    };
    match verdict {
        NativeToolVerdict::Run => Err(CodeModeError::Forbidden),
        NativeToolVerdict::RunAs(actor) | NativeToolVerdict::RunApproved(actor) => Ok(actor),
        NativeToolVerdict::Refuse(message) => Err(CodeModeError::Invalid(message)),
    }
}
#[cfg(test)]
mod test;
