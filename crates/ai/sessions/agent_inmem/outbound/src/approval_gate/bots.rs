//! Holding a personal bot to its owner's action modes.

use std::pin::Pin;
use std::sync::Arc;

use agent_egress_core::approval::{InProcessCall, ROX_SERVER_SLUG, ToolApprovalService};
use agent_egress_core::ports::{ToolApprovalAnnouncer, ToolApprovalSignals, ToolApprovalStore};
use agent_runtime_protocol_core::tool_approval::ToolApprovalStatus;
use agent_session_core::model::{AgentSessionId, PrompterKind, TurnPrompter};
use agent_session_core::ports::AgentSessionRepo;
use ai_toolset::action_policy::Action;
use async_trait::async_trait;
use bots_core::action_modes::{
    BotActions, HeldAnswer, Origin, Permit, Review, models::ActionRequest, ports::HeldCalls,
};
use chrono::{DateTime, Utc};
use rootcause::Report;
use rox_user_id::user_id::RoxUserIdStr;

use super::{BotGate, NO_TURN, OwnerApprovalGate, TURN_ENDED};

/// What a bot's owner lets become of a call.
pub(super) enum BotVerdict {
    /// The agent is no personal bot.
    NotPersonal,
    /// It may run once it is recorded.
    Run(Box<Permit>),
    /// It does not run; this is what the model is told instead.
    Stop(String),
}

/// Asks the owner about what a program was refused, once the program ended.
/// Object-safe: the host that runs programs holds it erased.
pub trait ProgramApprovals: Send + Sync + 'static {
    /// Hold every request `session`'s programs made since `since` that needs
    /// the owner, until it is answered. One line for the model per request;
    /// none when nothing was asked.
    fn settle<'a>(
        &'a self,
        session: AgentSessionId,
        since: DateTime<Utc>,
    ) -> Pin<Box<dyn Future<Output = Vec<String>> + Send + 'a>>;
}

/// Withdraws a question whose waiter went away before it was answered.
struct WithdrawOnDrop {
    waiting: Option<(Arc<dyn BotActions>, ActionRequest)>,
}

impl Drop for WithdrawOnDrop {
    fn drop(&mut self) {
        let Some((actions, request)) = self.waiting.take() else {
            return;
        };
        tokio::spawn(async move {
            let withdrawn = actions
                .resolve_request(&request, HeldAnswer::Withdrawn)
                .await;
            let resumed = actions.set_waiting(request.session_id, false).await;
            if let Err(error) = withdrawn.and(resumed) {
                tracing::warn!(error = ?error, request = %request.id, "could not withdraw an abandoned question");
            }
        });
    }
}

fn heard(status: ToolApprovalStatus) -> HeldAnswer {
    match status {
        ToolApprovalStatus::Approved => HeldAnswer::Approved,
        ToolApprovalStatus::Denied => HeldAnswer::Denied,
        ToolApprovalStatus::Cancelled => HeldAnswer::Withdrawn,
        ToolApprovalStatus::Expired | ToolApprovalStatus::Pending => HeldAnswer::Unanswered,
    }
}

fn told(answer: HeldAnswer) -> ToolApprovalStatus {
    match answer {
        HeldAnswer::Approved => ToolApprovalStatus::Approved,
        HeldAnswer::Denied => ToolApprovalStatus::Denied,
        HeldAnswer::Withdrawn => ToolApprovalStatus::Cancelled,
        HeldAnswer::Unanswered => ToolApprovalStatus::Expired,
    }
}

/// [`HeldCalls`] over the approvals that personal bots' calls wait in, so an
/// answer given where the owner reads the request lets the turn go on.
pub struct HeldBotCalls<Store, Signals, Announcer>(
    pub Arc<ToolApprovalService<Store, Signals, Announcer>>,
);

#[async_trait]
impl<Store, Signals, Announcer> HeldCalls for HeldBotCalls<Store, Signals, Announcer>
where
    Store: ToolApprovalStore,
    Signals: ToolApprovalSignals,
    Announcer: ToolApprovalAnnouncer,
{
    async fn answer(
        &self,
        request: &ActionRequest,
        approved: bool,
        by: &RoxUserIdStr<'static>,
    ) -> Result<(), Report> {
        let status = if approved {
            ToolApprovalStatus::Approved
        } else {
            ToolApprovalStatus::Denied
        };
        self.0
            .answer_question(
                AgentSessionId::new_from_uuid(request.session_id),
                request.id,
                status,
                by,
            )
            .await
            .map_err(|error| rootcause::report!(error).into_dynamic())
    }
}

impl<Store, Signals, Announcer> BotGate<Store, Signals, Announcer>
where
    Store: ToolApprovalStore,
    Signals: ToolApprovalSignals,
    Announcer: ToolApprovalAnnouncer,
{
    /// Show the owner `request` as a held call and wait for their answer, to
    /// the card or to the request itself ([`HeldBotCalls`]). The bot asks, not
    /// whoever started the turn, so it can't be approved for good: that is
    /// what modes and grants are for.
    async fn hold(
        &self,
        request: &ActionRequest,
        owner: RoxUserIdStr<'static>,
        turn: &TurnPrompter,
        tool_name: String,
    ) -> anyhow::Result<HeldAnswer> {
        let session = request.session_id;
        self.actions.set_waiting(session, true).await?;
        let mut guard = WithdrawOnDrop {
            waiting: Some((Arc::clone(&self.actions), request.clone())),
        };
        let call = InProcessCall {
            session: AgentSessionId::new_from_uuid(session),
            owner,
            prompter: TurnPrompter {
                kind: PrompterKind::System,
                action_id: turn.action_id,
                user: None,
                client: None,
            },
            server_slug: ROX_SERVER_SLUG.to_owned(),
            server_name: "Rox".to_owned(),
            tool_name,
            arguments: request.content.clone(),
        };
        let answered = || async {
            let answer = self.actions.answer_to(request).await?;
            anyhow::Ok(answer.map(told))
        };
        let status = self
            .approvals
            .hold_question(call, request.id, answered)
            .await?;
        guard.waiting = None;
        self.actions.set_waiting(session, false).await?;
        Ok(heard(status))
    }
}

impl<Sessions, Store, Signals, Announcer> OwnerApprovalGate<Sessions, Store, Signals, Announcer>
where
    Sessions: AgentSessionRepo,
    Store: ToolApprovalStore,
    Signals: ToolApprovalSignals,
    Announcer: ToolApprovalAnnouncer,
{
    /// The session's owner and the turn in progress.
    async fn turn(
        &self,
        session: AgentSessionId,
    ) -> anyhow::Result<Option<(RoxUserIdStr<'static>, TurnPrompter)>> {
        let row = self.sessions.get(session).await?;
        let prompter = self.sessions.turn_prompter(session).await?;
        Ok(row.owner_id.as_user().cloned().zip(prompter))
    }

    /// Hold `action` to the modes of the bot `session` runs, asking its owner
    /// and waiting for them where the modes say so.
    pub(super) async fn ask_bots_owner(
        &self,
        session: AgentSessionId,
        tool: &str,
        action: &Action,
    ) -> anyhow::Result<BotVerdict> {
        let Some(bots) = &self.bots else {
            return Ok(BotVerdict::NotPersonal);
        };
        // A route handling a program's request runs a tool for it: the owner
        // allowed the request, tool and all.
        if agent_attribution::context::owner_allowed() {
            return Ok(BotVerdict::NotPersonal);
        }
        let request = match bots
            .actions
            .review(session.as_uuid(), action, Origin::Tool)
            .await?
        {
            Review::NotPersonal => return Ok(BotVerdict::NotPersonal),
            Review::Run(permit) => return Ok(BotVerdict::Run(permit)),
            Review::Stop(stop) => return Ok(BotVerdict::Stop(stop.message)),
            Review::Ask(request) => request,
        };
        let Some((owner, turn)) = self.turn(session).await? else {
            return Ok(BotVerdict::Stop(NO_TURN.to_owned()));
        };
        let answer = bots.hold(&request, owner, &turn, tool.to_owned()).await?;
        if self.sessions.turn_prompter(session).await?.as_ref() != Some(&turn) {
            bots.actions
                .resolve_request(&request, HeldAnswer::Withdrawn)
                .await?;
            return Ok(BotVerdict::Stop(TURN_ENDED.to_owned()));
        }
        Ok(
            match bots
                .actions
                .answered(session.as_uuid(), action, &request, answer)
                .await?
            {
                Review::Run(permit) => BotVerdict::Run(permit),
                Review::Stop(stop) => BotVerdict::Stop(stop.message),
                Review::Ask(_) | Review::NotPersonal => BotVerdict::Stop(TURN_ENDED.to_owned()),
            },
        )
    }

    /// Record that a permitted call is about to run.
    pub(super) async fn begin(&self, permit: &Permit) -> anyhow::Result<()> {
        if let Some(bots) = &self.bots {
            bots.actions.begin(permit).await?;
        }
        Ok(())
    }

    /// Why a connected app's tool may not run; `None` lets the egress proxy
    /// take it from here.
    pub(super) async fn decide_remote(
        &self,
        session: AgentSessionId,
        server: Option<&str>,
        tool: &str,
        arguments: &serde_json::Value,
    ) -> anyhow::Result<Option<String>> {
        // `mcp__server__tool`: the policy goes by the tool's own name.
        let own_name = tool.splitn(3, "__").nth(2).unwrap_or(tool);
        let action = Action::connected_tool(server.unwrap_or_default(), own_name, arguments);
        match self.ask_bots_owner(session, own_name, &action).await? {
            BotVerdict::NotPersonal => Ok(None),
            BotVerdict::Stop(reason) => Ok(Some(reason)),
            BotVerdict::Run(permit) => {
                self.begin(&permit).await?;
                Ok(None)
            }
        }
    }

    async fn settle_requests(
        &self,
        session: AgentSessionId,
        since: DateTime<Utc>,
    ) -> anyhow::Result<Vec<String>> {
        let Some(bots) = &self.bots else {
            return Ok(Vec::new());
        };
        let requests = bots
            .actions
            .program_requests(session.as_uuid(), since)
            .await?;
        if requests.is_empty() {
            return Ok(Vec::new());
        }
        let Some((owner, turn)) = self.turn(session).await? else {
            return Ok(Vec::new());
        };
        // All the cards at once: the owner answers them in any order.
        let answers = futures::future::try_join_all(requests.iter().map(async |request| {
            let answer = bots
                .hold(request, owner.clone(), &turn, request.summary.clone())
                .await?;
            bots.actions.resolve_request(request, answer).await?;
            let outcome = match answer {
                HeldAnswer::Approved => {
                    "the owner approved it. It is not done yet: send exactly the same request \
                     again to do it"
                }
                HeldAnswer::Denied | HeldAnswer::Withdrawn => {
                    "the owner did not approve it. Do not try another way"
                }
                HeldAnswer::Unanswered => {
                    "nobody answered in time, so it is not done. Do not try another way"
                }
            };
            anyhow::Ok(format!("{}: {outcome}.", request.summary))
        }))
        .await?;
        Ok(answers)
    }
}

impl<Sessions, Store, Signals, Announcer> ProgramApprovals
    for OwnerApprovalGate<Sessions, Store, Signals, Announcer>
where
    Sessions: AgentSessionRepo,
    Store: ToolApprovalStore,
    Signals: ToolApprovalSignals,
    Announcer: ToolApprovalAnnouncer,
{
    fn settle<'a>(
        &'a self,
        session: AgentSessionId,
        since: DateTime<Utc>,
    ) -> Pin<Box<dyn Future<Output = Vec<String>> + Send + 'a>> {
        Box::pin(async move {
            self.settle_requests(session, since)
                .await
                .unwrap_or_else(|error| {
                    // The requests stand: the owner can still answer them.
                    tracing::error!(error = ?error, %session, "could not ask about a program's requests");
                    Vec::new()
                })
        })
    }
}
