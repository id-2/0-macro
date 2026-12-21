//! Internal HTTP routes that give an agent running in another service the platform's management service and host
//! decision function.
//!
//! The platform, the tool handlers and the in-flight registry stay in one process; the agent's service reaches
//! them through these routes with `outbound::agent_link::AgentLinkClient`. Every route needs the internal key.
//! Every caller is a program: the request names the acting user and the session, never the caller kind, so an
//! agent cannot consent through this link. A run route asks the host decision function again before the handler
//! runs, so the client's own decision is never the permission.

use std::sync::Arc;

use axum::Router;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use rox_user_id::user_id::RoxUserIdStr;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::domain::models::ErrorCode;
use crate::inbound::agent_tools::ports::{
    ApplyRequest, Caller, DeleteDataRequest, ExtensionManagement, HealthQuery, HostToolDecision,
    ListQuery, ManagementError, PackageToolCall, PackageToolFacts, PackageToolRegistration,
    PlanRequest, ReadQuery, RevokeRequest, SearchQuery, SurfacesQuery, ToolDecision,
};

/// Where the composing service nests [`agent_link_router`].
pub const AGENT_LINK_PREFIX: &str = "/internal/extensions/agent";

/// Header that carries the internal key.
pub const INTERNAL_KEY_HEADER: &str = "x-internal-auth-key";

/// Route paths under [`AGENT_LINK_PREFIX`].
pub mod paths {
    /// `ExtensionManagement::search`.
    pub const SEARCH: &str = "/search";
    /// `ExtensionManagement::read`.
    pub const READ: &str = "/read";
    /// `ExtensionManagement::list`.
    pub const LIST: &str = "/list";
    /// `ExtensionManagement::health`.
    pub const HEALTH: &str = "/health";
    /// `ExtensionManagement::surfaces`.
    pub const SURFACES: &str = "/surfaces";
    /// `ExtensionManagement::plan`.
    pub const PLAN: &str = "/plan";
    /// `ExtensionManagement::apply`.
    pub const APPLY: &str = "/apply";
    /// `ExtensionManagement::revoke`.
    pub const REVOKE: &str = "/revoke";
    /// `ExtensionManagement::delete_data`.
    pub const DELETE_DATA: &str = "/delete-data";
    /// `ExtensionManagement::set_safe_mode`.
    pub const SET_SAFE_MODE: &str = "/set-safe-mode";
    /// `ExtensionManagement::package_tools`.
    pub const PACKAGE_TOOLS: &str = "/package-tools";
    /// `ExtensionManagement::validate_tool_input`.
    pub const VALIDATE_TOOL_INPUT: &str = "/validate-tool-input";
    /// `ExtensionManagement::run_package_tool`.
    pub const RUN_PACKAGE_TOOL: &str = "/run-package-tool";
    /// `HostToolDecision::decide`.
    pub const DECIDE: &str = "/decide";
    /// `ExtensionManagement::package_agent_context`.
    pub const PACKAGE_AGENT_CONTEXT: &str = "/package-agent-context";
}

/// One request: the acting user and session from the agent's turn, and the method's input.
#[derive(Debug, Serialize, Deserialize)]
pub struct LinkRequest<T> {
    /// The acting user of the turn.
    pub user_id: RoxUserIdStr<'static>,
    /// The agent session, when known.
    #[serde(default)]
    pub session_id: Option<Uuid>,
    /// The method's input.
    pub body: T,
}

/// One reply: the method's output or its refusal.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LinkReply<T> {
    /// The method's output.
    Ok(T),
    /// The refusal a model reads.
    Err(ManagementError),
}

impl<T> From<Result<T, ManagementError>> for LinkReply<T> {
    fn from(result: Result<T, ManagementError>) -> Self {
        match result {
            Ok(value) => Self::Ok(value),
            Err(error) => Self::Err(error),
        }
    }
}

impl<T> From<LinkReply<T>> for Result<T, ManagementError> {
    fn from(reply: LinkReply<T>) -> Self {
        match reply {
            LinkReply::Ok(value) => Ok(value),
            LinkReply::Err(error) => Err(error),
        }
    }
}

/// Input of [`paths::VALIDATE_TOOL_INPUT`].
#[derive(Debug, Serialize, Deserialize)]
pub struct ValidateBody {
    /// The listed tool.
    pub registration: PackageToolRegistration,
    /// The arguments.
    pub input: serde_json::Value,
}

/// Input of [`paths::RUN_PACKAGE_TOOL`].
#[derive(Debug, Serialize, Deserialize)]
pub struct RunBody {
    /// The listed tool.
    pub registration: PackageToolRegistration,
    /// Call id.
    pub call_id: Uuid,
    /// The validated arguments.
    pub input: serde_json::Value,
}

#[derive(Clone)]
struct LinkState {
    management: Arc<dyn ExtensionManagement>,
    decision: Arc<dyn HostToolDecision>,
    key: Arc<[u8]>,
}

/// Constant-time comparison, so the key is not guessed byte by byte.
fn same_key(given: &[u8], expected: &[u8]) -> bool {
    given.len() == expected.len()
        && given
            .iter()
            .zip(expected)
            .fold(0_u8, |diff, (a, b)| diff | (a ^ b))
            == 0
}

impl LinkState {
    /// The program caller and input of an admitted request, or the response that refuses it.
    #[allow(clippy::result_large_err)]
    fn admit<T: DeserializeOwned>(
        &self,
        headers: &HeaderMap,
        body: &Bytes,
    ) -> Result<(Caller, T), Response> {
        let given = headers
            .get(INTERNAL_KEY_HEADER)
            .map(|value| value.as_bytes())
            .unwrap_or_default();
        if self.key.is_empty() || !same_key(given, &self.key) {
            return Err(StatusCode::UNAUTHORIZED.into_response());
        }
        let request: LinkRequest<T> =
            serde_json::from_slice(body).map_err(|_| StatusCode::BAD_REQUEST.into_response())?;
        Ok((
            Caller::program(request.user_id, request.session_id),
            request.body,
        ))
    }
}

fn reply<T: Serialize>(reply: impl Into<LinkReply<T>>) -> Response {
    match serde_json::to_vec(&reply.into()) {
        Ok(bytes) => (
            StatusCode::OK,
            [(axum::http::header::CONTENT_TYPE, "application/json")],
            bytes,
        )
            .into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

fn foreign() -> ManagementError {
    ManagementError::new(
        ErrorCode::Forbidden,
        "This extension tool belongs to another account.",
    )
}

macro_rules! management_route {
    ($name:ident, $input:ty, $method:ident) => {
        async fn $name(
            State(state): State<LinkState>,
            headers: HeaderMap,
            body: Bytes,
        ) -> Response {
            match state.admit::<$input>(&headers, &body) {
                Ok((caller, input)) => reply(state.management.$method(&caller, input).await),
                Err(refused) => refused,
            }
        }
    };
}

management_route!(search, SearchQuery, search);
management_route!(read, ReadQuery, read);
management_route!(list, ListQuery, list);
management_route!(health, HealthQuery, health);
management_route!(surfaces, SurfacesQuery, surfaces);
management_route!(plan, PlanRequest, plan);
management_route!(apply, ApplyRequest, apply);
management_route!(revoke, RevokeRequest, revoke);
management_route!(delete_data, DeleteDataRequest, delete_data);
management_route!(set_safe_mode, bool, set_safe_mode);

async fn package_tools(
    State(state): State<LinkState>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    match state.admit::<()>(&headers, &body) {
        Ok((caller, ())) => reply(state.management.package_tools(&caller).await),
        Err(refused) => refused,
    }
}

async fn package_agent_context(
    State(state): State<LinkState>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    match state.admit::<()>(&headers, &body) {
        Ok((caller, ())) => reply(state.management.package_agent_context(&caller).await),
        Err(refused) => refused,
    }
}

async fn validate_tool_input(
    State(state): State<LinkState>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    match state.admit::<ValidateBody>(&headers, &body) {
        Ok((caller, input)) if input.registration.user_id == caller.user_id => reply(
            state
                .management
                .validate_tool_input(&input.registration, &input.input)
                .await,
        ),
        Ok(_) => reply::<()>(Err(foreign())),
        Err(refused) => refused,
    }
}

async fn run_package_tool(
    State(state): State<LinkState>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let (caller, input) = match state.admit::<RunBody>(&headers, &body) {
        Ok(admitted) => admitted,
        Err(refused) => return refused,
    };
    let registration = &input.registration;
    if registration.user_id != caller.user_id {
        return reply::<()>(Err(foreign()));
    }
    // The decision is taken here again; a hold was settled by the person before the client asked to run.
    let facts = PackageToolFacts {
        session_id: caller.session_id,
        user_id: caller.user_id.clone(),
        profile_id: registration.profile_id,
        install_id: registration.install_id,
        contribution_id: registration.contribution_id.clone(),
        generation: registration.generation,
        authority_epoch: registration.authority_epoch,
        requires: registration.requires.clone(),
        class: registration.hint.into(),
        tool_call_id: input.call_id,
    };
    if let ToolDecision::Refuse { code } = state.decision.decide(&facts).await {
        return reply::<()>(Err(ManagementError::new(
            code,
            "The extension service refused this call. Do not retry it unchanged.",
        )));
    }
    reply(
        state
            .management
            .run_package_tool(
                &caller,
                PackageToolCall {
                    registration,
                    call_id: input.call_id,
                    input: &input.input,
                },
            )
            .await,
    )
}

async fn decide(State(state): State<LinkState>, headers: HeaderMap, body: Bytes) -> Response {
    match state.admit::<PackageToolFacts>(&headers, &body) {
        Ok((caller, facts)) if facts.user_id == caller.user_id => {
            reply::<ToolDecision>(Ok(state.decision.decide(&facts).await))
        }
        Ok(_) => reply::<ToolDecision>(Err(foreign())),
        Err(refused) => refused,
    }
}

/// The link routes over `management` and `decision`, for nesting under [`AGENT_LINK_PREFIX`]. An empty
/// `internal_key` refuses every request.
pub fn agent_link_router(
    management: Arc<dyn ExtensionManagement>,
    decision: Arc<dyn HostToolDecision>,
    internal_key: &str,
) -> Router {
    Router::new()
        .route(paths::SEARCH, post(search))
        .route(paths::READ, post(read))
        .route(paths::LIST, post(list))
        .route(paths::HEALTH, post(health))
        .route(paths::SURFACES, post(surfaces))
        .route(paths::PLAN, post(plan))
        .route(paths::APPLY, post(apply))
        .route(paths::REVOKE, post(revoke))
        .route(paths::DELETE_DATA, post(delete_data))
        .route(paths::SET_SAFE_MODE, post(set_safe_mode))
        .route(paths::PACKAGE_TOOLS, post(package_tools))
        .route(paths::PACKAGE_AGENT_CONTEXT, post(package_agent_context))
        .route(paths::VALIDATE_TOOL_INPUT, post(validate_tool_input))
        .route(paths::RUN_PACKAGE_TOOL, post(run_package_tool))
        .route(paths::DECIDE, post(decide))
        .with_state(LinkState {
            management,
            decision,
            key: Arc::from(internal_key.as_bytes()),
        })
}
