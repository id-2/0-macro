//! Thin Axum HTTP adapters for personal calendar sharing (`free_busy` / `view` / `edit`)
//! and unauthenticated public calendar links.

use std::sync::Arc;

use axum::{
    Json, Router,
    extract::{FromRef, Path, Query, State},
    http::{HeaderValue, StatusCode, header::CACHE_CONTROL},
    middleware::map_response,
    response::{IntoResponse, Response},
    routing::{get, patch, post, put},
};
use calendar_events_core::{
    models::{
        CalendarEvent, CalendarEventDraft, CalendarEventPatch, EventTime, EventTransparency,
        EventVisibility,
    },
    ports::{
        CalendarDeletionScope, CalendarMutationError, CalendarMutationService, CalendarUpdateScope,
    },
    sharing::{
        CalendarShare, CalendarShareRole, CalendarShareSettings, CalendarSharingError,
        CalendarSharingService, PublicCalendarFeed, PublicCalendarLink, SharedCalendarOccurrence,
    },
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use {
    rox_authorization_core::ports::RoxAuthorizationService,
    rox_authorization_inbound::RoxAuthorizationExtractor,
    rox_authorization_inbound::RoxAuthorizationState, rox_authorization_inbound::UserOrInternal,
};

/// Router state for authenticated calendar sharing routes and delegated edit writes.
pub struct CalendarSharingRouterState<S, M, Auth> {
    sharing: Arc<S>,
    mutations: Arc<M>,
    authorization_state: RoxAuthorizationState<Auth>,
}

impl<S, M, Auth> Clone for CalendarSharingRouterState<S, M, Auth> {
    fn clone(&self) -> Self {
        Self {
            sharing: Arc::clone(&self.sharing),
            mutations: Arc::clone(&self.mutations),
            authorization_state: self.authorization_state.clone(),
        }
    }
}

impl<S, M, Auth> CalendarSharingRouterState<S, M, Auth> {
    /// Construct authenticated calendar sharing router state.
    pub fn new(
        sharing: Arc<S>,
        mutations: Arc<M>,
        authorization_state: RoxAuthorizationState<Auth>,
    ) -> Self {
        Self {
            sharing,
            mutations,
            authorization_state,
        }
    }
}

impl<S, M, Auth> FromRef<CalendarSharingRouterState<S, M, Auth>> for RoxAuthorizationState<Auth> {
    fn from_ref(state: &CalendarSharingRouterState<S, M, Auth>) -> Self {
        state.authorization_state.clone()
    }
}

/// Router state for unauthenticated public calendar links.
pub struct PublicCalendarRouterState<S> {
    sharing: Arc<S>,
}

impl<S> Clone for PublicCalendarRouterState<S> {
    fn clone(&self) -> Self {
        Self {
            sharing: Arc::clone(&self.sharing),
        }
    }
}

impl<S> PublicCalendarRouterState<S> {
    /// Construct public calendar router state.
    pub fn new(sharing: Arc<S>) -> Self {
        Self { sharing }
    }
}

/// Build the authenticated personal-sharing and public-link management router.
pub fn calendar_sharing_router<S, M, Auth, T>(
    state: CalendarSharingRouterState<S, M, Auth>,
) -> Router<T>
where
    S: CalendarSharingService,
    M: CalendarMutationService,
    Auth: RoxAuthorizationService,
    T: Send + Sync + 'static,
{
    Router::new()
        .route(
            "/sharing/calendars/{calendar_id}",
            get(get_calendar_share_settings::<S, M, Auth>),
        )
        .route(
            "/sharing/calendars/{calendar_id}/shares",
            post(create_calendar_share::<S, M, Auth>),
        )
        .route(
            "/sharing/shares/{share_id}",
            patch(update_calendar_share_role::<S, M, Auth>)
                .delete(revoke_calendar_share::<S, M, Auth>),
        )
        .route(
            "/sharing/calendars/{calendar_id}/public-link",
            put(upsert_public_calendar_link::<S, M, Auth>)
                .delete(revoke_public_calendar_link::<S, M, Auth>),
        )
        .route(
            "/sharing/incoming",
            get(list_incoming_calendar_shares::<S, M, Auth>),
        )
        .route(
            "/sharing/shares/{share_id}/accept",
            post(accept_calendar_share::<S, M, Auth>),
        )
        .route(
            "/sharing/invites/{token}/accept",
            post(accept_calendar_share_by_token::<S, M, Auth>),
        )
        .route(
            "/sharing/shares/{share_id}/occurrences",
            get(list_shared_calendar_occurrences::<S, M, Auth>),
        )
        .route(
            "/sharing/shares/{share_id}/events",
            post(create_shared_calendar_event::<S, M, Auth>),
        )
        .route(
            "/sharing/shares/{share_id}/events/{event_id}",
            patch(update_shared_calendar_event::<S, M, Auth>)
                .delete(delete_shared_calendar_event::<S, M, Auth>),
        )
        .layer(map_response(private_no_store))
        .with_state(state)
}

/// Build the unauthenticated public calendar read router (`/public-calendar/{token}`).
pub fn public_calendar_router<S, T>(state: PublicCalendarRouterState<S>) -> Router<T>
where
    S: CalendarSharingService,
    T: Send + Sync + 'static,
{
    Router::new()
        .route(
            "/public-calendar/{token}",
            get(get_public_calendar_feed::<S>),
        )
        .layer(map_response(public_no_store))
        .with_state(state)
}

async fn private_no_store(mut response: Response) -> Response {
    response
        .headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static("private, no-store"));
    response
}

async fn public_no_store(mut response: Response) -> Response {
    response
        .headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

/// Request body to invite a user by email to a calendar.
#[derive(Debug, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreateCalendarShareBody {
    /// Recipient email address (`@rox.one` or signup email).
    pub recipient_email: String,
    /// Access level granted to the recipient (`free_busy`, `view`, `edit`).
    pub role: CalendarShareRole,
}

/// Request body to change a share's permission level.
#[derive(Debug, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCalendarShareRoleBody {
    /// Replacement role.
    pub role: CalendarShareRole,
}

/// Request body to enable, configure, or rotate a public calendar link.
#[derive(Debug, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpsertPublicCalendarLinkBody {
    /// Whether the public link is active.
    pub enabled: bool,
    /// When false (default), only busy/free blocks are exposed.
    #[serde(default)]
    pub show_event_titles: bool,
    /// When true, rotate the public token immediately invalidating older links.
    #[serde(default)]
    pub regenerate_token: bool,
}

/// Bounded viewport query parameters for shared and public calendar reads.
#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[serde(rename_all = "camelCase")]
pub struct SharedCalendarWindowQuery {
    /// Inclusive window start.
    pub start: DateTime<Utc>,
    /// Exclusive window end.
    pub end: DateTime<Utc>,
}

/// Response wrapper for incoming personal calendar shares.
#[derive(Debug, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct IncomingCalendarSharesResponse {
    /// Pending and accepted shares addressed to the requester.
    pub shares: Vec<CalendarShare>,
}

/// Response wrapper for occurrences on an accepted shared calendar.
#[derive(Debug, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SharedCalendarOccurrencesResponse {
    /// Privacy-projected occurrences within the requested window.
    pub occurrences: Vec<SharedCalendarOccurrence>,
}

/// Request body to create an event on an `edit`-shared calendar.
#[derive(Debug, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreateSharedCalendarEventBody {
    /// Event title.
    pub title: String,
    /// Optional event description.
    pub description: Option<String>,
    /// Optional event location.
    pub location: Option<String>,
    /// Timed or all-day interval.
    pub time: EventTime,
    /// Optional visibility.
    pub visibility: Option<EventVisibility>,
    /// Optional busy/free transparency.
    pub transparency: Option<EventTransparency>,
}

/// Request body to update an event on an `edit`-shared calendar.
#[derive(Debug, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateSharedCalendarEventBody {
    /// Replacement title.
    pub title: Option<String>,
    /// Replacement description.
    pub description: Option<String>,
    /// Replacement location.
    pub location: Option<String>,
    /// Replacement interval.
    pub time: Option<EventTime>,
    /// Replacement visibility.
    pub visibility: Option<EventVisibility>,
    /// Replacement transparency.
    pub transparency: Option<EventTransparency>,
}

/// HTTP error returned by calendar sharing routes.
#[derive(Debug)]
pub struct CalendarSharingApiError {
    status: StatusCode,
    message: String,
}

impl IntoResponse for CalendarSharingApiError {
    fn into_response(self) -> Response {
        (
            self.status,
            Json(serde_json::json!({ "message": self.message })),
        )
            .into_response()
    }
}

impl From<CalendarSharingError> for CalendarSharingApiError {
    fn from(error: CalendarSharingError) -> Self {
        let status = match &error {
            CalendarSharingError::NotFound => StatusCode::NOT_FOUND,
            CalendarSharingError::Forbidden(_) => StatusCode::FORBIDDEN,
            CalendarSharingError::Invalid(_) => StatusCode::BAD_REQUEST,
            CalendarSharingError::Conflict(_) => StatusCode::CONFLICT,
            CalendarSharingError::Internal(_) => {
                tracing::error!(error = ?error, "calendar sharing request failed");
                return Self {
                    status: StatusCode::INTERNAL_SERVER_ERROR,
                    message: "calendar sharing request failed".into(),
                };
            }
        };
        Self {
            status,
            message: error.to_string(),
        }
    }
}

impl From<CalendarMutationError> for CalendarSharingApiError {
    fn from(error: CalendarMutationError) -> Self {
        let (status, message) = match error {
            CalendarMutationError::NotFound => (StatusCode::NOT_FOUND, "event not found".into()),
            CalendarMutationError::ReadOnly => {
                (StatusCode::FORBIDDEN, "calendar is read-only".into())
            }
            CalendarMutationError::InvalidInput(msg) => (StatusCode::BAD_REQUEST, msg),
            CalendarMutationError::ReauthRequired(_) => (
                StatusCode::FORBIDDEN,
                "calendar owner needs to reconnect calendar permissions".into(),
            ),
            CalendarMutationError::ProviderRejected(msg) => (StatusCode::CONFLICT, msg),
            CalendarMutationError::Retryable(_) => (
                StatusCode::SERVICE_UNAVAILABLE,
                "calendar provider is temporarily unavailable".into(),
            ),
            other => {
                tracing::error!(error = ?other, "shared calendar mutation failed");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "shared calendar mutation failed".into(),
                )
            }
        };
        Self { status, message }
    }
}

/// Fetch sharing settings (personal shares + public link) for an owned calendar.
pub async fn get_calendar_share_settings<S, M, Auth>(
    State(state): State<CalendarSharingRouterState<S, M, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Path(calendar_id): Path<Uuid>,
) -> Result<Json<CalendarShareSettings>, CalendarSharingApiError>
where
    S: CalendarSharingService,
    M: CalendarMutationService,
    Auth: RoxAuthorizationService,
{
    let settings = state
        .sharing
        .get_settings(user.authorization.user.rox_user_id.as_ref(), calendar_id)
        .await?;
    Ok(Json(settings))
}

/// Invite a user by email to access an owned calendar.
pub async fn create_calendar_share<S, M, Auth>(
    State(state): State<CalendarSharingRouterState<S, M, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Path(calendar_id): Path<Uuid>,
    Json(body): Json<CreateCalendarShareBody>,
) -> Result<(StatusCode, Json<CalendarShare>), CalendarSharingApiError>
where
    S: CalendarSharingService,
    M: CalendarMutationService,
    Auth: RoxAuthorizationService,
{
    let share = state
        .sharing
        .create_share(
            user.authorization.user.rox_user_id.as_ref(),
            calendar_id,
            &body.recipient_email,
            body.role,
        )
        .await?;
    Ok((StatusCode::CREATED, Json(share)))
}

/// Update the role on an existing personal calendar share.
pub async fn update_calendar_share_role<S, M, Auth>(
    State(state): State<CalendarSharingRouterState<S, M, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Path(share_id): Path<Uuid>,
    Json(body): Json<UpdateCalendarShareRoleBody>,
) -> Result<Json<CalendarShare>, CalendarSharingApiError>
where
    S: CalendarSharingService,
    M: CalendarMutationService,
    Auth: RoxAuthorizationService,
{
    let share = state
        .sharing
        .update_share_role(
            user.authorization.user.rox_user_id.as_ref(),
            share_id,
            body.role,
        )
        .await?;
    Ok(Json(share))
}

/// Revoke a share (owner) or remove a shared calendar (recipient).
pub async fn revoke_calendar_share<S, M, Auth>(
    State(state): State<CalendarSharingRouterState<S, M, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Path(share_id): Path<Uuid>,
) -> Result<StatusCode, CalendarSharingApiError>
where
    S: CalendarSharingService,
    M: CalendarMutationService,
    Auth: RoxAuthorizationService,
{
    state
        .sharing
        .revoke_share(user.authorization.user.rox_user_id.as_ref(), share_id)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Enable, update, or rotate the public link for an owned calendar.
pub async fn upsert_public_calendar_link<S, M, Auth>(
    State(state): State<CalendarSharingRouterState<S, M, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Path(calendar_id): Path<Uuid>,
    Json(body): Json<UpsertPublicCalendarLinkBody>,
) -> Result<Json<PublicCalendarLink>, CalendarSharingApiError>
where
    S: CalendarSharingService,
    M: CalendarMutationService,
    Auth: RoxAuthorizationService,
{
    let link = state
        .sharing
        .upsert_public_link(
            user.authorization.user.rox_user_id.as_ref(),
            calendar_id,
            body.enabled,
            body.show_event_titles,
            body.regenerate_token,
        )
        .await?;
    Ok(Json(link))
}

/// Revoke and delete the public link for an owned calendar.
pub async fn revoke_public_calendar_link<S, M, Auth>(
    State(state): State<CalendarSharingRouterState<S, M, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Path(calendar_id): Path<Uuid>,
) -> Result<StatusCode, CalendarSharingApiError>
where
    S: CalendarSharingService,
    M: CalendarMutationService,
    Auth: RoxAuthorizationService,
{
    state
        .sharing
        .revoke_public_link(user.authorization.user.rox_user_id.as_ref(), calendar_id)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// List pending and accepted incoming calendar shares for the requester.
pub async fn list_incoming_calendar_shares<S, M, Auth>(
    State(state): State<CalendarSharingRouterState<S, M, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
) -> Result<Json<IncomingCalendarSharesResponse>, CalendarSharingApiError>
where
    S: CalendarSharingService,
    M: CalendarMutationService,
    Auth: RoxAuthorizationService,
{
    let shares = state
        .sharing
        .list_incoming_shares(user.authorization.user.rox_user_id.as_ref())
        .await?;
    Ok(Json(IncomingCalendarSharesResponse { shares }))
}

/// Accept a pending incoming share by share ID («Добавить в Rox»).
pub async fn accept_calendar_share<S, M, Auth>(
    State(state): State<CalendarSharingRouterState<S, M, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Path(share_id): Path<Uuid>,
) -> Result<Json<CalendarShare>, CalendarSharingApiError>
where
    S: CalendarSharingService,
    M: CalendarMutationService,
    Auth: RoxAuthorizationService,
{
    let share = state
        .sharing
        .accept_share(user.authorization.user.rox_user_id.as_ref(), share_id)
        .await?;
    Ok(Json(share))
}

/// Accept a pending incoming share via its direct invite token.
pub async fn accept_calendar_share_by_token<S, M, Auth>(
    State(state): State<CalendarSharingRouterState<S, M, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Path(token): Path<String>,
) -> Result<Json<CalendarShare>, CalendarSharingApiError>
where
    S: CalendarSharingService,
    M: CalendarMutationService,
    Auth: RoxAuthorizationService,
{
    let share = state
        .sharing
        .accept_share_by_token(user.authorization.user.rox_user_id.as_ref(), &token)
        .await?;
    Ok(Json(share))
}

/// Read projected occurrences for an accepted shared calendar.
pub async fn list_shared_calendar_occurrences<S, M, Auth>(
    State(state): State<CalendarSharingRouterState<S, M, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Path(share_id): Path<Uuid>,
    Query(query): Query<SharedCalendarWindowQuery>,
) -> Result<Json<SharedCalendarOccurrencesResponse>, CalendarSharingApiError>
where
    S: CalendarSharingService,
    M: CalendarMutationService,
    Auth: RoxAuthorizationService,
{
    let occurrences = state
        .sharing
        .list_shared_occurrences(
            user.authorization.user.rox_user_id.as_ref(),
            share_id,
            query.start,
            query.end,
        )
        .await?;
    Ok(Json(SharedCalendarOccurrencesResponse { occurrences }))
}

/// Create an event on an `edit`-shared calendar.
pub async fn create_shared_calendar_event<S, M, Auth>(
    State(state): State<CalendarSharingRouterState<S, M, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Path(share_id): Path<Uuid>,
    Json(body): Json<CreateSharedCalendarEventBody>,
) -> Result<(StatusCode, Json<CalendarEvent>), CalendarSharingApiError>
where
    S: CalendarSharingService,
    M: CalendarMutationService,
    Auth: RoxAuthorizationService,
{
    let target = state
        .sharing
        .authorize_shared_write(user.authorization.user.rox_user_id.as_ref(), share_id)
        .await?;
    let draft = CalendarEventDraft {
        idempotency_key: None,
        title: body.title,
        description: body.description,
        location: body.location,
        time: body.time,
        attendees: Vec::new(),
        recurrence_lines: Vec::new(),
        visibility: body.visibility,
        transparency: body.transparency,
        reminders: None,
        conference: None,
        out_of_office: None,
        guest_policy: None,
    };
    let event = state
        .mutations
        .create_event(&target.owner_user_id, None, Some(target.calendar_id), draft)
        .await?;
    Ok((StatusCode::CREATED, Json(event)))
}

/// Update a non-private event on an `edit`-shared calendar.
pub async fn update_shared_calendar_event<S, M, Auth>(
    State(state): State<CalendarSharingRouterState<S, M, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Path((share_id, event_id)): Path<(Uuid, Uuid)>,
    Json(body): Json<UpdateSharedCalendarEventBody>,
) -> Result<Json<CalendarEvent>, CalendarSharingApiError>
where
    S: CalendarSharingService,
    M: CalendarMutationService,
    Auth: RoxAuthorizationService,
{
    let target = state
        .sharing
        .authorize_shared_event_write(
            user.authorization.user.rox_user_id.as_ref(),
            share_id,
            event_id,
        )
        .await?;
    let patch = CalendarEventPatch {
        title: body.title,
        description: body.description,
        location: body.location,
        time: body.time,
        attendees: None,
        recurrence_lines: None,
        visibility: body.visibility,
        transparency: body.transparency,
        reminders: None,
        conference: None,
        out_of_office: None,
        guest_policy: None,
    };
    let event = state
        .mutations
        .update_event(
            &target.owner_user_id,
            event_id,
            Some(target.calendar_id),
            patch,
            CalendarUpdateScope::All,
        )
        .await?;
    Ok(Json(event))
}

/// Delete a non-private event on an `edit`-shared calendar.
pub async fn delete_shared_calendar_event<S, M, Auth>(
    State(state): State<CalendarSharingRouterState<S, M, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Path((share_id, event_id)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode, CalendarSharingApiError>
where
    S: CalendarSharingService,
    M: CalendarMutationService,
    Auth: RoxAuthorizationService,
{
    let target = state
        .sharing
        .authorize_shared_event_write(
            user.authorization.user.rox_user_id.as_ref(),
            share_id,
            event_id,
        )
        .await?;
    state
        .mutations
        .delete_event(
            &target.owner_user_id,
            event_id,
            Some(target.calendar_id),
            CalendarDeletionScope::All,
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Read an unauthenticated public calendar feed by its public token.
pub async fn get_public_calendar_feed<S>(
    State(state): State<PublicCalendarRouterState<S>>,
    Path(token): Path<String>,
    Query(query): Query<SharedCalendarWindowQuery>,
) -> Result<Json<PublicCalendarFeed>, CalendarSharingApiError>
where
    S: CalendarSharingService,
{
    let feed = state
        .sharing
        .get_public_calendar_feed(&token, query.start, query.end)
        .await?;
    Ok(Json(feed))
}
