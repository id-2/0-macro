//! Curator draft queue HTTP endpoints (v0.2, D16).
//!
//! Mounted under `/extensions/curator`:
//! - `POST /extensions/curator/drafts`: submit verified external index entries as `Draft` ONLY.
//! - `GET /extensions/curator/drafts`: list queued drafts (`draft` or `dismissed`).
//! - `POST /extensions/curator/drafts/{draft_id}/dismiss`: dismiss a queued draft.
//!
//! Notice there is NO `publish` or `install` endpoint here: external indexes can never auto-publish
//! or mutate the main Marketplace catalog.

use crate::domain::authority::ids::PackageId;
use crate::domain::authority::model::{Actor, ActorKind};
use crate::domain::curator_queue::{
    CuratorDraftRecord, CuratorQueueService, ProposeExternalDraftOutcome,
    ProposeExternalDraftRequest,
};
use crate::inbound::http::ports::ErrorCode;
use crate::inbound::http::router::{ApiError, csrf};
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, FromRef, Path, Query, State},
    http::{HeaderValue, header::CACHE_CONTROL},
    middleware::{from_fn, map_response},
    response::Response,
    routing::post,
};
use extension_catalog::queue::CuratorDraftState;
use rox_authorization_core::{models::CredentialAttribution, ports::RoxAuthorizationService};
use rox_authorization_inbound::{
    RoxAuthorizationExtractor, RoxAuthorizationState, UserOnly,
};
use serde::Deserialize;
use std::sync::Arc;
use uuid::Uuid;

/// Maximum JSON request body for external index draft submission (8 MiB).
const MAX_DRAFT_BODY_BYTES: usize = 8 * 1024 * 1024;

/// HTTP router state for the curator draft queue.
pub struct CuratorQueueRouterState<A> {
    /// Draft queue service (isolated from main Marketplace).
    pub queue: Arc<CuratorQueueService>,
    /// Shared Rox authorization boundary.
    pub authorization: RoxAuthorizationState<A>,
}

impl<A> Clone for CuratorQueueRouterState<A> {
    fn clone(&self) -> Self {
        Self {
            queue: self.queue.clone(),
            authorization: self.authorization.clone(),
        }
    }
}

impl<A> FromRef<CuratorQueueRouterState<A>> for RoxAuthorizationState<A> {
    fn from_ref(state: &CuratorQueueRouterState<A>) -> Self {
        state.authorization.clone()
    }
}

/// Request wrapper carrying the calling package id alongside the verified external index proposal.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProposeDraftHttpBody {
    /// Calling package id whose `catalog.propose` grant is checked by the broker.
    pub package_id: String,
    /// Verified external index payload.
    #[serde(flatten)]
    pub proposal: ProposeExternalDraftRequest,
}

/// Query filter for `GET /extensions/curator/drafts`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListDraftsQuery {
    /// Optional state filter (`draft` or `dismissed`).
    pub state: Option<CuratorDraftState>,
}

/// Request body for `POST /extensions/curator/drafts/{draft_id}/dismiss`.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DismissDraftBody {
    /// Human curator dismissal rationale.
    pub reason: String,
}

/// Build the curator draft queue router. Mounted under `/extensions/curator`.
pub fn curator_queue_router<A: RoxAuthorizationService, T: Send + Sync + 'static>(
    state: CuratorQueueRouterState<A>,
) -> Router<T> {
    Router::new()
        .route("/drafts", post(propose_draft::<A>).get(list_drafts::<A>))
        .route("/drafts/{draft_id}/dismiss", post(dismiss_draft::<A>))
        .layer(DefaultBodyLimit::max(MAX_DRAFT_BODY_BYTES))
        .layer(from_fn(csrf))
        .layer(map_response(add_no_store))
        .with_state(state)
}

async fn add_no_store(mut response: Response) -> Response {
    response
        .headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static("private, no-store"));
    response
}

fn require_person<A: RoxAuthorizationService>(
    user: RoxAuthorizationExtractor<A, UserOnly>,
) -> Result<Actor, ApiError> {
    if !user.authorization.is_human_session()
        || user.authorization.attribution() != CredentialAttribution::Person
    {
        return Err(ApiError::from(ErrorCode::Forbidden));
    }
    Ok(Actor {
        user: user.authorization.macro_user_id,
        kind: ActorKind::PersonInSession,
        session: None,
        operation: None,
    })
}

/// `POST /extensions/curator/drafts`: verify an external signed index and enqueue `Draft` items only.
pub async fn propose_draft<A: RoxAuthorizationService>(
    State(state): State<CuratorQueueRouterState<A>>,
    user: RoxAuthorizationExtractor<A, UserOnly>,
    Json(body): Json<ProposeDraftHttpBody>,
) -> Result<Json<ProposeExternalDraftOutcome>, ApiError> {
    let actor = require_person(user)?;
    let package =
        PackageId::parse(&body.package_id).map_err(|_| ApiError::from(ErrorCode::InvalidInput))?;
    let outcome = state
        .queue
        .propose_from_external_index(&actor, &package, body.proposal)
        .await
        .map_err(ErrorCode::from)?;
    Ok(Json(outcome))
}

/// `GET /extensions/curator/drafts`: list queued drafts (`draft` or `dismissed`).
pub async fn list_drafts<A: RoxAuthorizationService>(
    State(state): State<CuratorQueueRouterState<A>>,
    user: RoxAuthorizationExtractor<A, UserOnly>,
    Query(query): Query<ListDraftsQuery>,
) -> Result<Json<Vec<CuratorDraftRecord>>, ApiError> {
    let _actor = require_person(user)?;
    let drafts = state
        .queue
        .list_drafts(query.state)
        .await
        .map_err(ErrorCode::from)?;
    Ok(Json(drafts))
}

/// `POST /extensions/curator/drafts/{draft_id}/dismiss`: dismiss a draft entry.
pub async fn dismiss_draft<A: RoxAuthorizationService>(
    State(state): State<CuratorQueueRouterState<A>>,
    user: RoxAuthorizationExtractor<A, UserOnly>,
    Path(draft_id): Path<Uuid>,
    Json(body): Json<DismissDraftBody>,
) -> Result<Json<CuratorDraftRecord>, ApiError> {
    let _actor = require_person(user)?;
    let dismissed = state
        .queue
        .dismiss_draft(draft_id, body.reason)
        .await
        .map_err(ErrorCode::from)?;
    Ok(Json(dismissed))
}
