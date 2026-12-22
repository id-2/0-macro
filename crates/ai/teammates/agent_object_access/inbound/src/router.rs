//! Graded agent access routes. Agent routes take only the agent's own user
//! API key and ask its responsible human; owner routes take only a person's
//! session and act on that person's own objects and requests.
use agent_object_access_core::{
    models::{
        AccessLevel, AccessRequest, AgentDefault, Answer, Denial, DenyReason, FragmentSelector,
        ObjectKind, ObjectRef, RequestStatus,
    },
    ports::{AccessError, AccessRepository, AgentOwners},
    service::{AgentObjectAccess, NewAccessRequest},
};
use axum::{
    Json, Router,
    extract::{FromRef, Path, Query, State, rejection::JsonRejection},
    http::{HeaderValue, StatusCode, header::CACHE_CONTROL},
    middleware::map_response,
    response::{IntoResponse, Response},
    routing::{get, post, put},
};
use chrono::{DateTime, Utc};
use rox_authorization_core::{models::CredentialOrigin, ports::RoxAuthorizationService};
use rox_authorization_inbound::{RoxAuthorizationExtractor, RoxAuthorizationState, UserOnly};
use rox_user_id::{cowlike::CowLike, user_id::RoxUserIdStr};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use uuid::Uuid;

#[cfg(test)]
mod test;

/// The request a route names; other path parameters (the API version) are
/// ignored.
#[derive(Deserialize)]
pub struct RequestPath {
    request: Uuid,
}

/// Composition-owned service and authenticated transport state.
pub struct AccessRouterState<A, R> {
    /// Graded access use cases.
    pub service: Arc<AgentObjectAccess<R>>,
    /// Who each agent works for.
    pub owners: Arc<dyn AgentOwners>,
    /// Shared credential-validation boundary.
    pub authorization: RoxAuthorizationState<A>,
}

impl<A, R> Clone for AccessRouterState<A, R> {
    fn clone(&self) -> Self {
        Self {
            service: self.service.clone(),
            owners: self.owners.clone(),
            authorization: self.authorization.clone(),
        }
    }
}

impl<A, R> FromRef<AccessRouterState<A, R>> for RoxAuthorizationState<A> {
    fn from_ref(state: &AccessRouterState<A, R>) -> Self {
        state.authorization.clone()
    }
}

/// Agent routes, nested at `/agent-object-access/agent`.
pub fn agent_router<A: RoxAuthorizationService, R: AccessRepository, T: Send + Sync + 'static>(
    state: AccessRouterState<A, R>,
) -> Router<T> {
    Router::new()
        .route("/requests", post(request::<A, R>))
        .route("/requests/{request}", get(agent_request::<A, R>))
        .layer(map_response(no_store))
        .with_state(state)
}

/// Owner routes, nested at `/agent-requests/object-access`.
pub fn owner_router<A: RoxAuthorizationService, R: AccessRepository, T: Send + Sync + 'static>(
    state: AccessRouterState<A, R>,
) -> Router<T> {
    Router::new()
        .route("/requests", get(open_requests::<A, R>))
        .route("/requests/{request}/approve", post(approve::<A, R>))
        .route("/requests/{request}/deny", post(deny::<A, R>))
        .route("/defaults", put(set_default::<A, R>))
        .route("/denials", get(denials::<A, R>))
        .layer(map_response(no_store))
        .with_state(state)
}

async fn no_store(mut response: Response) -> Response {
    response
        .headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static("private, no-store"));
    response
}

/// Closed, payload-free failure codes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
#[schema(as = AgentObjectAccessFailureCode)]
pub enum FailureCode {
    /// The route needs another kind of credential.
    Unauthorized,
    /// The caller is not an admitted agent teammate.
    InvalidAgent,
    /// No such request for this caller.
    NotFound,
    /// Invalid body.
    InvalidRequest,
    /// An open request already asks for this, or it is no longer open.
    Conflict,
    /// A dependency is unavailable; retry.
    Unavailable,
}

/// A typed failure.
#[derive(Serialize, Deserialize, utoipa::ToSchema)]
#[schema(as = AgentObjectAccessFailure)]
pub struct Failure {
    /// Machine-readable category.
    pub code: FailureCode,
}

/// A failed call: its status and code.
#[derive(Debug)]
pub struct Failed(StatusCode, FailureCode);

impl IntoResponse for Failed {
    fn into_response(self) -> Response {
        (self.0, Json(Failure { code: self.1 })).into_response()
    }
}

fn failure(status: StatusCode, code: FailureCode) -> Failed {
    Failed(status, code)
}

fn error(error: AccessError) -> Failed {
    match error {
        AccessError::NotFound => failure(StatusCode::NOT_FOUND, FailureCode::NotFound),
        AccessError::Conflict => failure(StatusCode::CONFLICT, FailureCode::Conflict),
        AccessError::Invalid(_) => failure(StatusCode::BAD_REQUEST, FailureCode::InvalidRequest),
        AccessError::Unavailable => {
            failure(StatusCode::SERVICE_UNAVAILABLE, FailureCode::Unavailable)
        }
    }
}

fn caller<A: RoxAuthorizationService>(
    user: RoxAuthorizationExtractor<A, UserOnly>,
    origin: CredentialOrigin,
) -> Result<RoxUserIdStr<'static>, Failed> {
    if user.authorization.origin != origin {
        return Err(failure(StatusCode::UNAUTHORIZED, FailureCode::Unauthorized));
    }
    Ok(user.authorization.rox_user_id)
}

fn body<T>(body: Result<Json<T>, JsonRejection>) -> Result<T, Failed> {
    body.map(|Json(body)| body)
        .map_err(|_| failure(StatusCode::BAD_REQUEST, FailureCode::InvalidRequest))
}

/// What an agent asks its responsible human for.
#[derive(Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = AgentObjectAccessRequestBody)]
pub struct RequestBody {
    /// The kind of object.
    pub object_kind: ObjectKind,
    /// Its id.
    pub object_id: String,
    /// The level; `read_fragment` needs `fragment`.
    pub level: AccessLevel,
    /// `{part: "body"|"attachment", attachment_id?}` or `{range: {start, end}}`.
    #[serde(default)]
    pub fragment: Option<FragmentSelector>,
    /// Also ask to send what it reads to an external model.
    #[serde(default)]
    pub external_model: bool,
    /// The task it is for.
    pub task_id: Uuid,
    /// Why; 1 to 500 characters, shown quoted.
    pub reason: String,
}

/// A request as its agent and its person see it.
#[derive(Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = AgentObjectAccessRequest)]
pub struct RequestView {
    /// Request id.
    pub id: Uuid,
    /// The asking agent.
    pub agent_id: String,
    /// The kind of object.
    pub object_kind: ObjectKind,
    /// Its id.
    pub object_id: String,
    /// The level asked for.
    pub level: AccessLevel,
    /// The fragment, for `read_fragment`.
    pub fragment: Option<FragmentSelector>,
    /// Whether it also asks to send content to an external model.
    pub external_model: bool,
    /// The task.
    pub task_id: Uuid,
    /// The agent's words; untrusted, show quoted.
    pub reason: String,
    /// Status as of now.
    pub status: RequestStatus,
    /// When it was made.
    pub created_at: DateTime<Utc>,
    /// When an unanswered request lapses.
    pub expires_at: DateTime<Utc>,
}

impl RequestView {
    fn of(request: AccessRequest, now: DateTime<Utc>) -> Self {
        Self {
            status: request.status_at(now),
            id: request.id,
            agent_id: request.agent.to_string(),
            object_kind: request.object.kind,
            object_id: request.object.id,
            level: request.level,
            fragment: request.fragment,
            external_model: request.external_model,
            task_id: request.task,
            reason: request.reason,
            created_at: request.created_at,
            expires_at: request.expires_at,
        }
    }
}

#[utoipa::path(
    operation_id = "agent_object_access_agent_request",
    post,
    path = "/agent-object-access/agent/requests",
    request_body = RequestBody,
    responses(
        (status = 201, body = RequestView),
        (status = 400, body = Failure),
        (status = 401, body = Failure),
        (status = 403, body = Failure, description = "`invalid_agent`"),
        (status = 409, body = Failure, description = "An open request already asks for this"),
        (status = 503, body = Failure)
    ),
    tag = "agent_object_access"
)]
pub async fn request<A: RoxAuthorizationService, R: AccessRepository>(
    State(state): State<AccessRouterState<A, R>>,
    user: RoxAuthorizationExtractor<A, UserOnly>,
    payload: Result<Json<RequestBody>, JsonRejection>,
) -> Result<Response, Failed> {
    let agent = caller(user, CredentialOrigin::UserApiKey)?;
    let owner = state
        .owners
        .responsible_human(&agent)
        .await
        .map_err(error)?
        .ok_or_else(|| failure(StatusCode::FORBIDDEN, FailureCode::InvalidAgent))?;
    let body = body(payload)?;
    let created = state
        .service
        .request(NewAccessRequest {
            agent,
            owner,
            object: ObjectRef {
                kind: body.object_kind,
                id: body.object_id,
            },
            level: body.level,
            fragment: body.fragment,
            external_model: body.external_model,
            task: body.task_id,
            reason: body.reason,
        })
        .await
        .map_err(error)?;
    Ok((
        StatusCode::CREATED,
        Json(RequestView::of(created, Utc::now())),
    )
        .into_response())
}

#[utoipa::path(
    operation_id = "agent_object_access_agent_get",
    get,
    path = "/agent-object-access/agent/requests/{request}",
    params(("request" = Uuid, Path)),
    responses(
        (status = 200, body = RequestView),
        (status = 401, body = Failure),
        (status = 404, body = Failure),
        (status = 503, body = Failure)
    ),
    tag = "agent_object_access"
)]
pub async fn agent_request<A: RoxAuthorizationService, R: AccessRepository>(
    State(state): State<AccessRouterState<A, R>>,
    user: RoxAuthorizationExtractor<A, UserOnly>,
    Path(RequestPath { request }): Path<RequestPath>,
) -> Result<Json<RequestView>, Failed> {
    let agent = caller(user, CredentialOrigin::UserApiKey)?;
    let found = state
        .service
        .agent_request(&agent, request)
        .await
        .map_err(error)?;
    Ok(Json(RequestView::of(found, Utc::now())))
}

#[utoipa::path(
    operation_id = "agent_object_access_open_requests",
    get,
    path = "/agent-requests/object-access/requests",
    responses(
        (status = 200, body = Vec<RequestView>),
        (status = 401, body = Failure),
        (status = 503, body = Failure)
    ),
    tag = "agent_object_access"
)]
pub async fn open_requests<A: RoxAuthorizationService, R: AccessRepository>(
    State(state): State<AccessRouterState<A, R>>,
    user: RoxAuthorizationExtractor<A, UserOnly>,
) -> Result<Json<Vec<RequestView>>, Failed> {
    let owner = caller(user, CredentialOrigin::Session)?;
    let now = Utc::now();
    let open = state
        .service
        .open_requests(&owner, 100)
        .await
        .map_err(error)?;
    Ok(Json(
        open.into_iter()
            .map(|request| RequestView::of(request, now))
            .collect(),
    ))
}

/// How long an approval lasts.
#[derive(Default, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = AgentObjectAccessApproveBody)]
pub struct ApproveBody {
    /// When the grant stops counting; none: until revoked.
    #[serde(default)]
    pub expires_at: Option<DateTime<Utc>>,
}

#[utoipa::path(
    operation_id = "agent_object_access_approve",
    post,
    path = "/agent-requests/object-access/requests/{request}/approve",
    params(("request" = Uuid, Path)),
    request_body = ApproveBody,
    responses(
        (status = 200, body = RequestView, description = "Granted for the request's task only"),
        (status = 400, body = Failure),
        (status = 401, body = Failure),
        (status = 404, body = Failure),
        (status = 409, body = Failure, description = "No longer open"),
        (status = 503, body = Failure)
    ),
    tag = "agent_object_access"
)]
pub async fn approve<A: RoxAuthorizationService, R: AccessRepository>(
    State(state): State<AccessRouterState<A, R>>,
    user: RoxAuthorizationExtractor<A, UserOnly>,
    Path(RequestPath { request }): Path<RequestPath>,
    payload: Result<Json<ApproveBody>, JsonRejection>,
) -> Result<Json<RequestView>, Failed> {
    let owner = caller(user, CredentialOrigin::Session)?;
    let ApproveBody { expires_at } = body(payload)?;
    answer(&state, &owner, request, Answer::Approve { expires_at }).await
}

#[utoipa::path(
    operation_id = "agent_object_access_deny",
    post,
    path = "/agent-requests/object-access/requests/{request}/deny",
    params(("request" = Uuid, Path)),
    responses(
        (status = 200, body = RequestView),
        (status = 401, body = Failure),
        (status = 404, body = Failure),
        (status = 409, body = Failure, description = "No longer open"),
        (status = 503, body = Failure)
    ),
    tag = "agent_object_access"
)]
pub async fn deny<A: RoxAuthorizationService, R: AccessRepository>(
    State(state): State<AccessRouterState<A, R>>,
    user: RoxAuthorizationExtractor<A, UserOnly>,
    Path(RequestPath { request }): Path<RequestPath>,
) -> Result<Json<RequestView>, Failed> {
    let owner = caller(user, CredentialOrigin::Session)?;
    answer(&state, &owner, request, Answer::Deny).await
}

async fn answer<A, R: AccessRepository>(
    state: &AccessRouterState<A, R>,
    owner: &RoxUserIdStr<'static>,
    request: Uuid,
    answer: Answer,
) -> Result<Json<RequestView>, Failed> {
    let answered = state
        .service
        .answer(owner, request, answer)
        .await
        .map_err(error)?;
    Ok(Json(RequestView::of(answered, Utc::now())))
}

/// A person's standing level for one agent and kind of object.
#[derive(Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = AgentObjectAccessDefaultBody)]
pub struct DefaultBody {
    /// The agent.
    pub agent_id: String,
    /// The kind of object.
    pub object_kind: ObjectKind,
    /// At most `read_content`, never `read_fragment`: a default only lowers
    /// what the agent had.
    pub level: AccessLevel,
    /// Whether content may go to an external model.
    pub external_model: bool,
}

#[utoipa::path(
    operation_id = "agent_object_access_set_default",
    put,
    path = "/agent-requests/object-access/defaults",
    request_body = DefaultBody,
    responses(
        (status = 204),
        (status = 400, body = Failure),
        (status = 401, body = Failure),
        (status = 404, body = Failure, description = "Not one of the caller's agents"),
        (status = 503, body = Failure)
    ),
    tag = "agent_object_access"
)]
pub async fn set_default<A: RoxAuthorizationService, R: AccessRepository>(
    State(state): State<AccessRouterState<A, R>>,
    user: RoxAuthorizationExtractor<A, UserOnly>,
    payload: Result<Json<DefaultBody>, JsonRejection>,
) -> Result<StatusCode, Failed> {
    let owner = caller(user, CredentialOrigin::Session)?;
    let body = body(payload)?;
    // Only for the caller's own agents, and the same answer for any other id.
    let not_found = || failure(StatusCode::NOT_FOUND, FailureCode::NotFound);
    let agent = RoxUserIdStr::parse_from_str(&body.agent_id)
        .map(CowLike::into_owned)
        .map_err(|_| not_found())?;
    let responsible = state
        .owners
        .responsible_human(&agent)
        .await
        .map_err(error)?;
    if responsible.as_ref() != Some(&owner) {
        return Err(not_found());
    }
    state
        .service
        .set_default(&AgentDefault {
            agent,
            owner,
            kind: body.object_kind,
            level: body.level,
            external_model: body.external_model,
        })
        .await
        .map_err(error)?;
    Ok(StatusCode::NO_CONTENT)
}

/// A logged refusal; never content.
#[derive(Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = AgentObjectAccessDenial)]
pub struct DenialView {
    /// Denial id.
    pub id: Uuid,
    /// The agent.
    pub agent_id: String,
    /// The kind of object.
    pub object_kind: ObjectKind,
    /// Its id.
    pub object_id: String,
    /// What was refused.
    pub need: String,
    /// Why.
    pub reason: DenyReason,
    /// The task the agent was working on.
    pub task_id: Option<Uuid>,
    /// When.
    pub decided_at: DateTime<Utc>,
}

impl From<Denial> for DenialView {
    fn from(denial: Denial) -> Self {
        Self {
            id: denial.id,
            agent_id: denial.agent.to_string(),
            object_kind: denial.object.kind,
            object_id: denial.object.id,
            need: denial.need,
            reason: denial.reason,
            task_id: denial.task,
            decided_at: denial.decided_at,
        }
    }
}

/// How many denials to list.
#[derive(Deserialize, utoipa::IntoParams)]
pub struct DenialsQuery {
    /// 1 to 200; default 50.
    pub limit: Option<i64>,
}

#[utoipa::path(
    operation_id = "agent_object_access_denials",
    get,
    path = "/agent-requests/object-access/denials",
    params(DenialsQuery),
    responses(
        (status = 200, body = Vec<DenialView>),
        (status = 401, body = Failure),
        (status = 503, body = Failure)
    ),
    tag = "agent_object_access"
)]
pub async fn denials<A: RoxAuthorizationService, R: AccessRepository>(
    State(state): State<AccessRouterState<A, R>>,
    user: RoxAuthorizationExtractor<A, UserOnly>,
    Query(query): Query<DenialsQuery>,
) -> Result<Json<Vec<DenialView>>, Failed> {
    let owner = caller(user, CredentialOrigin::Session)?;
    let logged = state
        .service
        .denials(&owner, query.limit.unwrap_or(50))
        .await
        .map_err(error)?;
    Ok(Json(logged.into_iter().map(DenialView::from).collect()))
}
