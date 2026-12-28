//! [`NativeToolGate`] over the egress proxy's approvals.
//!
//! Native calls resolve their explicit account choice just like sandbox MCP
//! tool calls. A choice that differs from the verified requester waits for
//! owner approval, using the same session approval record.
//!
//! A personal bot is also held to the action modes its owner chose
//! ([`OwnerApprovalGate::with_bot_actions`]); any other agent's calls are
//! decided as if there were none.

use std::pin::Pin;
use std::sync::Arc;

use agent_session_core::model::{AgentSessionId, TurnPrompter};
use agent_session_core::ports::AgentSessionRepo;
use ai_toolset::action_policy::Action;
use bots_core::action_modes::BotActions;
use rox_user_id::user_id::RoxUserIdStr;
use {
    agent_egress_core::approval::InProcessCall, agent_egress_core::approval::OwnerApprovals,
    agent_egress_core::approval::ROX_SERVER_SLUG, agent_egress_core::approval::ToolApprovalService,
    agent_egress_core::approval::refusal, agent_egress_core::approval::spends_owner_access,
};
use {
    agent_egress_core::ports::ToolApprovalAnnouncer, agent_egress_core::ports::ToolApprovalSignals,
    agent_egress_core::ports::ToolApprovalStore,
};

use agent_inmem_core::tool_gate::{NativeToolGate, NativeToolVerdict};

mod bots;
#[cfg(test)]
mod test;

use bots::BotVerdict;
pub use bots::{HeldBotCalls, ProgramApprovals};

/// What the model hears when the gate itself could not decide.
const UNDECIDED: &str = "This tool did not run: whether it may run in this turn could not be \
    checked. Tell the person who asked, and do not try to do the same thing another way.";

const NO_TURN: &str = "There is no active turn authorizing this tool; nothing was done.";
const TURN_ENDED: &str = "The original turn ended; this tool did not run.";

/// Whose access a native call uses.
enum Resolved {
    /// Nobody's.
    Nobody,
    /// An account's, in the turn somebody started.
    Account(Box<Account>),
}

/// The account a call uses, and what decides whether its owner is asked.
struct Account {
    user: RoxUserIdStr<'static>,
    owner: RoxUserIdStr<'static>,
    prompter: TurnPrompter,
}

/// Resolve native actors and hold calls that need owner approval. A personal
/// bot's calls also go by the modes its owner chose for it.
pub struct OwnerApprovalGate<Sessions, Store, Signals, Announcer> {
    sessions: Sessions,
    approvals: Arc<ToolApprovalService<Store, Signals, Announcer>>,
    bots: Option<BotGate<Store, Signals, Announcer>>,
}

/// The action modes of personal bots, and the approvals their questions are
/// asked through.
struct BotGate<Store, Signals, Announcer> {
    actions: Arc<dyn BotActions>,
    approvals: Arc<ToolApprovalService<Store, Signals, Announcer>>,
}

impl<Sessions, Store, Signals, Announcer> OwnerApprovalGate<Sessions, Store, Signals, Announcer> {
    /// Gate over `sessions`' rows and `approvals`.
    pub fn new(
        sessions: Sessions,
        approvals: Arc<ToolApprovalService<Store, Signals, Announcer>>,
    ) -> Self {
        Self {
            sessions,
            approvals,
            bots: None,
        }
    }

    /// Hold personal bots to `actions`. What they ask is held by `approvals`,
    /// which waits as long as an approval is good for.
    #[must_use]
    pub fn with_bot_actions(
        mut self,
        actions: Arc<dyn BotActions>,
        approvals: Arc<ToolApprovalService<Store, Signals, Announcer>>,
    ) -> Self {
        self.bots = Some(BotGate { actions, approvals });
        self
    }
}

impl<Sessions, Store, Signals, Announcer> OwnerApprovalGate<Sessions, Store, Signals, Announcer>
where
    Sessions: AgentSessionRepo,
    Store: ToolApprovalStore,
    Signals: ToolApprovalSignals,
    Announcer: ToolApprovalAnnouncer,
{
    /// Whose access the call uses, resolved from its account choice and the
    /// turn's verified identities. `Err` is what the model is told instead.
    async fn resolve(
        &self,
        session: AgentSessionId,
        tool: &str,
        arguments: &serde_json::Value,
    ) -> anyhow::Result<Result<Resolved, String>> {
        if !spends_owner_access(ROX_SERVER_SLUG, tool) {
            return Ok(Ok(Resolved::Nobody));
        }
        let row = self.sessions.get(session).await?;
        let Some(owner) = row.owner_id.as_user().cloned() else {
            return Ok(Err(UNDECIDED.to_owned()));
        };
        let Some(prompter) = self.sessions.turn_prompter(session).await? else {
            return Ok(Err(NO_TURN.to_owned()));
        };
        if tool == "ExecuteCode"
            && arguments.get("turn_id").and_then(serde_json::Value::as_str)
                != Some(prompter.action_id.to_string().as_str())
        {
            return Ok(Err(
                "The original execution turn is no longer active; nothing was done.".to_owned(),
            ));
        }
        let (actor, _) = match ai_toolset::actor::ToolActor::take(arguments) {
            Ok(selection) => selection,
            Err(error) => return Ok(Err(error.to_string())),
        };
        let user = match actor.resolve(&owner, prompter.acting_user()) {
            Ok(user) => user.clone(),
            Err(error) => return Ok(Err(error.to_string())),
        };
        tracing::info!(%session, tool, ?actor, "resolved tool actor");
        Ok(Ok(Resolved::Account(Box::new(Account {
            user,
            owner,
            prompter,
        }))))
    }

    async fn decide(
        &self,
        session: AgentSessionId,
        tool: &str,
        arguments: &serde_json::Value,
    ) -> anyhow::Result<NativeToolVerdict> {
        let resolved = match self.resolve(session, tool, arguments).await? {
            Ok(resolved) => resolved,
            Err(refusal) => return Ok(NativeToolVerdict::Refuse(refusal)),
        };
        let permit = match self
            .ask_bots_owner(session, tool, &Action::tool(tool, arguments))
            .await?
        {
            BotVerdict::Stop(reason) => return Ok(NativeToolVerdict::Refuse(reason)),
            BotVerdict::Run(permit) => Some(permit),
            BotVerdict::NotPersonal => None,
        };
        // Approved by the owner just now, so there is nobody else to ask.
        let approved = permit
            .as_ref()
            .is_some_and(|permit| permit.request().is_some());
        let verdict = match resolved {
            Resolved::Nobody => NativeToolVerdict::Run,
            Resolved::Account(account) if approved => NativeToolVerdict::RunApproved(account.user),
            Resolved::Account(account) => {
                self.ask_for_access(session, tool, arguments, *account)
                    .await?
            }
        };
        if let Some(permit) = permit
            && !matches!(verdict, NativeToolVerdict::Refuse(_))
        {
            self.begin(&permit).await?;
        }
        Ok(verdict)
    }

    /// Hold a call that uses the owner's access in somebody else's turn.
    async fn ask_for_access(
        &self,
        session: AgentSessionId,
        tool: &str,
        arguments: &serde_json::Value,
        account: Account,
    ) -> anyhow::Result<NativeToolVerdict> {
        let Account {
            user,
            owner,
            prompter,
        } = account;
        if prompter.acting_user() == Some(&user) {
            return Ok(NativeToolVerdict::RunAs(user));
        }
        let original_turn = prompter.clone();
        let status = self
            .approvals
            .hold_in_process(InProcessCall {
                session,
                owner: owner.clone(),
                prompter,
                server_slug: ROX_SERVER_SLUG.to_owned(),
                server_name: "Rox".to_owned(),
                tool_name: tool.to_owned(),
                arguments: arguments.clone(),
            })
            .await?;
        if self.sessions.turn_prompter(session).await?.as_ref() != Some(&original_turn) {
            return Ok(NativeToolVerdict::Refuse(TURN_ENDED.to_owned()));
        }
        Ok(match refusal(status, owner.email_str(), tool) {
            None => NativeToolVerdict::RunAs(user),
            Some(text) => NativeToolVerdict::Refuse(text),
        })
    }
}

impl<Sessions, Store, Signals, Announcer> NativeToolGate
    for OwnerApprovalGate<Sessions, Store, Signals, Announcer>
where
    Sessions: AgentSessionRepo,
    Store: ToolApprovalStore,
    Signals: ToolApprovalSignals,
    Announcer: ToolApprovalAnnouncer,
{
    fn check<'a>(
        &'a self,
        session: AgentSessionId,
        tool: &'a str,
        arguments: &'a serde_json::Value,
    ) -> Pin<Box<dyn Future<Output = NativeToolVerdict> + Send + 'a>> {
        Box::pin(async move {
            self.decide(session, tool, arguments)
                .await
                .unwrap_or_else(|error| {
                    tracing::error!(error = ?error, %session, tool, "could not gate a native tool call");
                    NativeToolVerdict::Refuse(UNDECIDED.to_owned())
                })
        })
    }

    /// The egress proxy resolves a remote call's account and holds it for the
    /// owner itself. Only a personal bot's modes are asked here.
    fn refuse_remote_mcp<'a>(
        &'a self,
        session: AgentSessionId,
        server: Option<&'a str>,
        tool: &'a str,
        arguments: &'a serde_json::Value,
    ) -> Pin<Box<dyn Future<Output = Option<String>> + Send + 'a>> {
        Box::pin(async move {
            self.decide_remote(session, server, tool, arguments)
                .await
                .unwrap_or_else(|error| {
                    tracing::error!(error = ?error, %session, tool, "could not gate a connected tool call");
                    Some(UNDECIDED.to_owned())
                })
        })
    }

    fn programs_wait_for_owner<'a>(
        &'a self,
        session: AgentSessionId,
    ) -> Pin<Box<dyn Future<Output = bool> + Send + 'a>> {
        Box::pin(async move {
            let Some(bots) = &self.bots else {
                return false;
            };
            bots.actions
                .is_personal(session.as_uuid())
                .await
                .unwrap_or_else(|error| {
                    // The turn then only gives up on the owner sooner.
                    tracing::warn!(error = ?error, %session, "could not read whose bot a session runs");
                    false
                })
        })
    }
}
