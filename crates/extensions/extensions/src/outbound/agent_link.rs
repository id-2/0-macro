//! The agent's side of `inbound::agent_link`: the management service and host decision function of a platform
//! that runs in another service.
//!
//! A failed or slow request becomes `host_unavailable`, so a turn goes on without extension tools instead of
//! failing. Dropping a call's future drops its request, so a cancelled turn stops the call.

use std::pin::Pin;
use std::time::Duration;

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::domain::models::ErrorCode;
use crate::inbound::agent_link::{
    AGENT_LINK_PREFIX, INTERNAL_KEY_HEADER, LinkReply, LinkRequest, RunBody, ValidateBody, paths,
};
use crate::inbound::agent_tools::ports::{
    ApplyOutcome, ApplyRequest, Caller, DeleteDataOutcome, DeleteDataRequest, ExtensionManagement,
    HealthQuery, HealthReport, HostToolDecision, ListQuery, ManagementError, PackageAgentContext,
    PackageDetails, PackageToolCall, PackageToolFacts, PackageToolRegistration, PackageToolResult,
    Plan, PlanRequest, ProfileInstalls, ReadQuery, RevokeOutcome, RevokeRequest, SafeModeOutcome,
    SearchQuery, SearchResult, SurfacesQuery, SurfacesReport, ToolDecision,
};

/// How long a turn waits for its package tool listing.
pub const LISTING_TIMEOUT: Duration = Duration::from_millis(500);

/// How long a management call or a decision may take.
pub const CALL_TIMEOUT: Duration = Duration::from_secs(30);

/// How long a package tool run may take; the handler's own bound is shorter.
pub const RUN_TIMEOUT: Duration = Duration::from_secs(35);

/// `ExtensionManagement` and `HostToolDecision` over the internal link.
#[derive(Clone)]
pub struct AgentLinkClient {
    http: reqwest::Client,
    base: String,
    key: String,
}

impl AgentLinkClient {
    /// A client of the service at `service_url` (scheme, host and port), authenticated by `internal_key`.
    #[must_use]
    pub fn new(service_url: &str, internal_key: impl Into<String>) -> Self {
        Self {
            http: reqwest::Client::new(),
            base: format!("{}{AGENT_LINK_PREFIX}", service_url.trim_end_matches('/')),
            key: internal_key.into(),
        }
    }

    async fn call<B: Serialize, T: DeserializeOwned>(
        &self,
        path: &str,
        caller: &Caller,
        body: B,
        timeout: Duration,
    ) -> Result<T, ManagementError> {
        let request = LinkRequest {
            user_id: caller.user_id.clone(),
            session_id: caller.session_id,
            body,
        };
        let bytes = serde_json::to_vec(&request).map_err(|_| unavailable())?;
        let response = self
            .http
            .post(format!("{}{path}", self.base))
            .header(INTERNAL_KEY_HEADER, &self.key)
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .body(bytes)
            .timeout(timeout)
            .send()
            .await
            .map_err(|error| {
                tracing::warn!(error = %error.without_url(), "extension link request failed");
                unavailable()
            })?;
        if !response.status().is_success() {
            tracing::warn!(status = %response.status(), "extension link refused the request");
            return Err(unavailable());
        }
        let bytes = response.bytes().await.map_err(|_| unavailable())?;
        let reply: LinkReply<T> = serde_json::from_slice(&bytes).map_err(|_| unavailable())?;
        reply.into()
    }
}

fn unavailable() -> ManagementError {
    ManagementError::new(
        ErrorCode::HostUnavailable,
        "The extension service is unavailable. Try again later.",
    )
}

#[async_trait::async_trait]
impl ExtensionManagement for AgentLinkClient {
    async fn search(
        &self,
        caller: &Caller,
        query: SearchQuery,
    ) -> Result<SearchResult, ManagementError> {
        self.call(paths::SEARCH, caller, query, CALL_TIMEOUT).await
    }

    async fn read(
        &self,
        caller: &Caller,
        query: ReadQuery,
    ) -> Result<PackageDetails, ManagementError> {
        self.call(paths::READ, caller, query, CALL_TIMEOUT).await
    }

    async fn list(
        &self,
        caller: &Caller,
        query: ListQuery,
    ) -> Result<ProfileInstalls, ManagementError> {
        self.call(paths::LIST, caller, query, CALL_TIMEOUT).await
    }

    async fn health(
        &self,
        caller: &Caller,
        query: HealthQuery,
    ) -> Result<HealthReport, ManagementError> {
        self.call(paths::HEALTH, caller, query, CALL_TIMEOUT).await
    }

    async fn surfaces(
        &self,
        caller: &Caller,
        query: SurfacesQuery,
    ) -> Result<SurfacesReport, ManagementError> {
        self.call(paths::SURFACES, caller, query, CALL_TIMEOUT)
            .await
    }

    async fn plan(&self, caller: &Caller, request: PlanRequest) -> Result<Plan, ManagementError> {
        self.call(paths::PLAN, caller, request, CALL_TIMEOUT).await
    }

    async fn apply(
        &self,
        caller: &Caller,
        request: ApplyRequest,
    ) -> Result<ApplyOutcome, ManagementError> {
        self.call(paths::APPLY, caller, request, CALL_TIMEOUT).await
    }

    async fn revoke(
        &self,
        caller: &Caller,
        request: RevokeRequest,
    ) -> Result<RevokeOutcome, ManagementError> {
        self.call(paths::REVOKE, caller, request, CALL_TIMEOUT)
            .await
    }

    async fn delete_data(
        &self,
        caller: &Caller,
        request: DeleteDataRequest,
    ) -> Result<DeleteDataOutcome, ManagementError> {
        self.call(paths::DELETE_DATA, caller, request, CALL_TIMEOUT)
            .await
    }

    async fn set_safe_mode(
        &self,
        caller: &Caller,
        on: bool,
    ) -> Result<SafeModeOutcome, ManagementError> {
        self.call(paths::SET_SAFE_MODE, caller, on, CALL_TIMEOUT)
            .await
    }

    async fn package_tools(
        &self,
        caller: &Caller,
    ) -> Result<Vec<PackageToolRegistration>, ManagementError> {
        self.call(paths::PACKAGE_TOOLS, caller, (), LISTING_TIMEOUT)
            .await
    }

    async fn package_agent_context(
        &self,
        caller: &Caller,
    ) -> Result<PackageAgentContext, ManagementError> {
        self.call(paths::PACKAGE_AGENT_CONTEXT, caller, (), LISTING_TIMEOUT)
            .await
    }

    async fn validate_tool_input(
        &self,
        registration: &PackageToolRegistration,
        input: &serde_json::Value,
    ) -> Result<(), ManagementError> {
        let caller = Caller::program(registration.user_id.clone(), None);
        self.call(
            paths::VALIDATE_TOOL_INPUT,
            &caller,
            ValidateBody {
                registration: registration.clone(),
                input: input.clone(),
            },
            CALL_TIMEOUT,
        )
        .await
    }

    async fn run_package_tool(
        &self,
        caller: &Caller,
        call: PackageToolCall<'_>,
    ) -> Result<PackageToolResult, ManagementError> {
        self.call(
            paths::RUN_PACKAGE_TOOL,
            caller,
            RunBody {
                registration: call.registration.clone(),
                call_id: call.call_id,
                input: call.input.clone(),
            },
            RUN_TIMEOUT,
        )
        .await
    }
}

impl HostToolDecision for AgentLinkClient {
    fn decide<'a>(
        &'a self,
        facts: &'a PackageToolFacts,
    ) -> Pin<Box<dyn Future<Output = ToolDecision> + Send + 'a>> {
        Box::pin(async move {
            let caller = Caller::program(facts.user_id.clone(), facts.session_id);
            match self
                .call::<_, ToolDecision>(paths::DECIDE, &caller, facts, CALL_TIMEOUT)
                .await
            {
                Ok(decision) => decision,
                Err(error) => ToolDecision::Refuse { code: error.code },
            }
        })
    }
}
