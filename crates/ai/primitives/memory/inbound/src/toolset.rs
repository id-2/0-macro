//! Memory edits, the user's general memory and the running agent's own, and
//! authorized professional activity reads.
use ai_toolset::{
    AsyncTool, AsyncToolCollection, RequestContext, ServiceContext, ToolAnnotated, ToolAnnotations,
    ToolCallError, ToolResult,
};
use bot_id::BotId;
use chrono::NaiveDate;
use memory_core::{
    BotMemoryRepo, MemoryError, MemoryService, models::*, ports::ComposedMemoryRepo,
    service::MemoryServiceImpl,
};
use schemars::JsonSchema;
use serde::Deserialize;
use std::sync::Arc;
use uuid::Uuid;

pub struct MemoryToolContext<R> {
    pub service: Arc<MemoryServiceImpl<R>>,
    /// The agent the tools run as, set by the host for an agent's session.
    /// Its own memory is the only one the tools reach.
    pub actor: Option<BotId>,
    /// The session the tools run in, set by the host per request and recorded
    /// as the source of what the agent saves.
    pub session: Option<Uuid>,
}
impl<R> MemoryToolContext<R> {
    /// Run as `actor`, so the tools reach that agent's own memory.
    #[must_use]
    pub fn with_actor(mut self, actor: BotId) -> Self {
        self.actor = Some(actor);
        self
    }

    /// Run inside `session`.
    #[must_use]
    pub fn with_session(mut self, session: Option<Uuid>) -> Self {
        self.session = session;
        self
    }

    fn acting_bot(&self) -> ToolResult<BotId> {
        self.actor
            .ok_or(MemoryError::NoBotMemory)
            .map_err(memory_error)
    }
}
impl<R> Clone for MemoryToolContext<R> {
    fn clone(&self) -> Self {
        Self {
            service: self.service.clone(),
            actor: self.actor,
            session: self.session,
        }
    }
}

pub fn memory_toolset<R: ComposedMemoryRepo + BotMemoryRepo>()
-> AsyncToolCollection<MemoryToolContext<R>> {
    AsyncToolCollection::new()
        .add_tool::<ReadMemory, MemoryToolContext<R>>()
        .add_tool::<UpdateMemory, MemoryToolContext<R>>()
        .add_tool::<GetUserActivity, MemoryToolContext<R>>()
}

/// Which memory a tool call works on.
#[derive(Debug, Clone, Copy, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MemoryScope {
    /// What the user asked every agent to remember about them.
    #[default]
    General,
    /// What the agent making this call remembers for itself. No other agent
    /// can read it.
    Own,
}

#[derive(Deserialize, JsonSchema)]
#[schemars(
    title = "ReadMemory",
    description = "Read a private memory and its revision before editing it: the user's general memory, or with scope `own` the memory of the agent you are. Content is one-based lines; use the returned revision for UpdateMemory. Generated activity and profiles are separate."
)]
pub struct ReadMemory {
    #[serde(default)]
    #[schemars(description = "`general` (the default) or `own`.")]
    pub scope: MemoryScope,
}
impl ToolAnnotated for ReadMemory {
    const ANNOTATIONS: ToolAnnotations = ToolAnnotations::read_only("Read memory");
}
#[async_trait::async_trait]
impl<R: ComposedMemoryRepo + BotMemoryRepo> AsyncTool<MemoryToolContext<R>> for ReadMemory {
    type Output = ExplicitMemory;
    async fn call(
        &self,
        ctx: ServiceContext<MemoryToolContext<R>>,
        req: RequestContext,
    ) -> ToolResult<Self::Output> {
        let memory = match self.scope {
            MemoryScope::General => ctx.service.explicit(&req.user_id).await,
            MemoryScope::Own => {
                let bot = ctx.acting_bot()?;
                ctx.service.bot_document(&req.user_id, bot).await
            }
        };
        memory.map_err(memory_error)
    }
}

#[derive(Deserialize, JsonSchema)]
#[schemars(
    title = "UpdateMemory",
    description = "Change one line of a private memory. Change the user's general memory only when they explicitly ask to remember, correct, or forget something, and never save inferred preferences there. With scope `own`, save what you, an agent with its own memory, need in later turns; inserted lines go to the end. ReadMemory first. Private/sensitive information is rejected. A stale revision makes no change: reread and reconcile before another edit."
)]
pub struct UpdateMemory {
    #[schemars(
        description = "The exact revision returned by ReadMemory or the last successful edit."
    )]
    pub revision: i64,
    pub edit: MemoryEdit,
    #[serde(default)]
    #[schemars(description = "`general` (the default) or `own`; the one you read.")]
    pub scope: MemoryScope,
}
impl ToolAnnotated for UpdateMemory {
    const ANNOTATIONS: ToolAnnotations =
        ToolAnnotations::destructive("Update memory").with_idempotent();
}
#[async_trait::async_trait]
impl<R: ComposedMemoryRepo + BotMemoryRepo> AsyncTool<MemoryToolContext<R>> for UpdateMemory {
    type Output = ExplicitMemory;
    async fn call(
        &self,
        ctx: ServiceContext<MemoryToolContext<R>>,
        req: RequestContext,
    ) -> ToolResult<Self::Output> {
        let memory = match self.scope {
            MemoryScope::General => {
                ctx.service
                    .update_memory(req.user_id, self.revision, &self.edit)
                    .await
            }
            MemoryScope::Own => {
                let bot = ctx.acting_bot()?;
                ctx.service
                    .update_bot_document(req.user_id, bot, ctx.session, self.revision, &self.edit)
                    .await
            }
        };
        memory.map_err(memory_error)
    }
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
#[schemars(
    title = "GetUserActivity",
    description = "Read privacy-reviewed professional activity for yourself or a current teammate. Reports use UTC calendar days, Monday-start weeks, and calendar months. Empty results mean no stored activity, not no work. At most 366 days per request."
)]
pub struct GetUserActivity {
    #[schemars(description = "A macro| user id, or omit for yourself.")]
    pub user_id: Option<String>,
    #[schemars(description = "Inclusive first UTC date (YYYY-MM-DD).")]
    pub start: NaiveDate,
    #[schemars(description = "Inclusive last UTC date (YYYY-MM-DD).")]
    pub end: NaiveDate,
}
impl ToolAnnotated for GetUserActivity {
    const ANNOTATIONS: ToolAnnotations = ToolAnnotations::read_only("Get user activity");
}
#[async_trait::async_trait]
impl<R: ComposedMemoryRepo + BotMemoryRepo> AsyncTool<MemoryToolContext<R>> for GetUserActivity {
    type Output = ActivityReports;
    async fn call(
        &self,
        ctx: ServiceContext<MemoryToolContext<R>>,
        req: RequestContext,
    ) -> ToolResult<Self::Output> {
        let user = match &self.user_id {
            Some(id) => rox_user_id::user_id::RoxUserIdStr::try_from(id.clone()).map_err(|e| {
                ToolCallError {
                    description: "Invalid Macro user id".into(),
                    internal_error: e.into(),
                }
            })?,
            None => req.user_id.clone(),
        };
        ctx.service
            .get_user_activity(req.user_id, user, self.start, self.end)
            .await
            .map(|reports| ActivityReports { reports })
            .map_err(memory_error)
    }
}

fn memory_error(error: memory_core::MemoryError) -> ToolCallError {
    let description = match &error {
        memory_core::MemoryError::Db(_)
        | memory_core::MemoryError::Other(_)
        | memory_core::MemoryError::AgentError(_) => "Memory is temporarily unavailable".to_owned(),
        _ => error.to_string(),
    };
    ToolCallError {
        description,
        internal_error: error.into(),
    }
}
