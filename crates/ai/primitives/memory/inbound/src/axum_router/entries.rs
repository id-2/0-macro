use super::{MemoryErrorBody, memory_error_response};
use axum::{
    Json,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use bot_id::BotId;
use memory_core::{
    BotMemoryService, MemoryError, MemoryService,
    models::{BotMemoryEntry, GeneralMemoryEntries},
};
use rox_authorization_core::{models::RoxAuthorization, ports::RoxAuthorizationService};
use rox_authorization_inbound::{
    ActingUser, ActingUserAuthorization, RoxAuthorizationExtractor, is_in_person,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

/// Whose agent memory a request may reach, from its verified credential alone.
#[derive(Clone, Copy)]
enum EntryCaller {
    /// The person: every agent of theirs.
    Owner,
    /// One of their agents: only its own.
    Bot(BotId),
    /// Another program acting for them, such as an artifact's page, a
    /// routine's code or whatever holds an API key: none.
    Program,
}

impl EntryCaller {
    fn of(authorization: &ActingUserAuthorization, headers: &HeaderMap) -> Self {
        let user = &authorization.user;
        match &authorization.principal {
            RoxAuthorization::Bot(bot) => return Self::Bot(bot.bot_id),
            RoxAuthorization::Harness(_) => return Self::Program,
            RoxAuthorization::User(_) | RoxAuthorization::Internal(_) => {}
        }
        // An artifact's page never counts as an agent, whatever else it signs.
        if user.artifact_id.is_some() {
            return Self::Program;
        }
        if let Some(bot) = user.agent_id {
            return Self::Bot(bot);
        }
        if is_in_person(user, headers) {
            Self::Owner
        } else {
            Self::Program
        }
    }

    /// The agent an edit is limited to, or `None` for the owner's own edits.
    #[allow(clippy::result_large_err)]
    fn edit_scope(self) -> Result<Option<BotId>, Response> {
        match self {
            Self::Owner => Ok(None),
            Self::Bot(bot) => Ok(Some(bot)),
            Self::Program => Err(forbidden()),
        }
    }
}

fn forbidden() -> Response {
    (
        StatusCode::FORBIDDEN,
        Json(MemoryErrorBody {
            error: "this credential can't change an agent's memory".to_string(),
        }),
    )
        .into_response()
}

/// Which agent's memory to list beside the general one.
#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
#[serde(rename_all = "camelCase")]
pub struct MemoryEntriesParams {
    /// One of the caller's agents. Ignored when an agent calls, which always
    /// lists its own memory.
    pub bot_id: Option<Uuid>,
}

/// Both memories an agent works with, entry by entry.
#[derive(Serialize, ToSchema)]
pub struct MemoryEntriesResponse {
    /// The user's general memory, which every agent of theirs reads. Edit a
    /// line through `PATCH /memory/explicit` with this revision.
    pub general: GeneralMemoryEntries,
    /// The agent's own entries, oldest first; null when no agent was named or
    /// the calling agent has no memory of its own.
    pub bot: Option<Vec<BotMemoryEntry>>,
}

/// The content of a memory entry.
#[derive(Deserialize, ToSchema)]
pub struct MemoryEntryRequest {
    /// One nonempty line.
    pub content: String,
}

/// List the caller's general memory and one agent's own memory as entries.
#[utoipa::path(
    get,
    operation_id = "list_memory_entries",
    path = "/memory/entries",
    params(MemoryEntriesParams),
    responses(
        (status = 200, description = "Both memories as entries", body = MemoryEntriesResponse),
        (status = 404, description = "The named agent is not the caller's own", body = MemoryErrorBody),
        (status = 500, description = "Internal server error", body = MemoryErrorBody),
    ),
    tag = "memory"
)]
#[tracing::instrument(skip_all, fields(actor = %user.acting_entity()))]
pub async fn list_memory_entries_handler<
    T: MemoryService + BotMemoryService,
    Auth: RoxAuthorizationService,
>(
    State(service): State<Arc<T>>,
    user: RoxAuthorizationExtractor<Auth, ActingUser>,
    headers: HeaderMap,
    Query(params): Query<MemoryEntriesParams>,
) -> Response {
    let caller = EntryCaller::of(&user.authorization, &headers);
    let owner = &user.authorization.user.rox_user_id;
    let bot = match caller {
        EntryCaller::Owner => params.bot_id.map(BotId::new_from_uuid),
        EntryCaller::Bot(bot) => Some(bot),
        EntryCaller::Program => None,
    };

    let bot = match bot {
        Some(bot) => match service.bot_entries(owner, bot).await {
            Ok(None) if matches!(caller, EntryCaller::Owner) => {
                return memory_error_response(MemoryError::NoBotMemory);
            }
            Ok(entries) => entries,
            Err(error) => return memory_error_response(error),
        },
        None => None,
    };

    match service.explicit(owner).await {
        Ok(memory) => Json(MemoryEntriesResponse {
            general: memory.into(),
            bot,
        })
        .into_response(),
        Err(error) => memory_error_response(error),
    }
}

/// Save an entry to the calling agent's own memory.
///
/// Only an agent may call this; the entry goes to the agent its credential
/// signs. Saving content it already remembers returns the existing entry.
#[utoipa::path(
    post,
    operation_id = "create_memory_entry",
    path = "/memory/entries",
    request_body = MemoryEntryRequest,
    responses(
        (status = 200, description = "The saved entry", body = BotMemoryEntry),
        (status = 400, description = "Invalid content, or the memory is full", body = MemoryErrorBody),
        (status = 403, description = "The caller is not an agent", body = MemoryErrorBody),
        (status = 404, description = "The agent has no memory of its own", body = MemoryErrorBody),
        (status = 422, description = "Rejected by privacy review", body = MemoryErrorBody),
        (status = 500, description = "Internal server error", body = MemoryErrorBody),
        (status = 503, description = "Privacy review is unavailable; nothing was saved", body = MemoryErrorBody),
    ),
    tag = "memory"
)]
#[tracing::instrument(skip_all, fields(actor = %user.acting_entity()))]
pub async fn create_memory_entry_handler<T: BotMemoryService, Auth: RoxAuthorizationService>(
    State(service): State<Arc<T>>,
    user: RoxAuthorizationExtractor<Auth, ActingUser>,
    headers: HeaderMap,
    Json(request): Json<MemoryEntryRequest>,
) -> Response {
    let EntryCaller::Bot(bot) = EntryCaller::of(&user.authorization, &headers) else {
        return forbidden();
    };
    let source = agent_attribution::context::current_session();
    let owner = user.authorization.user.rox_user_id;

    match service.remember(owner, bot, &request.content, source).await {
        Ok(entry) => Json(entry).into_response(),
        Err(error) => memory_error_response(error),
    }
}

/// Replace the content of one entry in an agent's own memory.
///
/// The owner may edit any of their agents' entries, an agent only its own.
#[utoipa::path(
    patch,
    operation_id = "update_memory_entry",
    path = "/memory/entries/{id}",
    params(("id" = Uuid, Path, description = "The entry's id")),
    request_body = MemoryEntryRequest,
    responses(
        (status = 200, description = "The edited entry", body = BotMemoryEntry),
        (status = 400, description = "Invalid content, or the memory is full", body = MemoryErrorBody),
        (status = 403, description = "The credential can't change an agent's memory", body = MemoryErrorBody),
        (status = 404, description = "The entry does not exist for this caller", body = MemoryErrorBody),
        (status = 422, description = "Rejected by privacy review", body = MemoryErrorBody),
        (status = 500, description = "Internal server error", body = MemoryErrorBody),
        (status = 503, description = "Privacy review is unavailable; nothing was saved", body = MemoryErrorBody),
    ),
    tag = "memory"
)]
#[tracing::instrument(skip_all, fields(actor = %user.acting_entity(), entry = %id))]
pub async fn update_memory_entry_handler<T: BotMemoryService, Auth: RoxAuthorizationService>(
    State(service): State<Arc<T>>,
    user: RoxAuthorizationExtractor<Auth, ActingUser>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(request): Json<MemoryEntryRequest>,
) -> Response {
    let bot = match EntryCaller::of(&user.authorization, &headers).edit_scope() {
        Ok(bot) => bot,
        Err(refusal) => return refusal,
    };
    let source = agent_attribution::context::current_session();
    let owner = user.authorization.user.rox_user_id;

    match service
        .replace_entry(owner, bot, id, &request.content, source)
        .await
    {
        Ok(entry) => Json(entry).into_response(),
        Err(error) => memory_error_response(error),
    }
}

/// Delete one entry from an agent's own memory.
///
/// The owner may delete any of their agents' entries, an agent only its own.
#[utoipa::path(
    delete,
    operation_id = "delete_memory_entry",
    path = "/memory/entries/{id}",
    params(("id" = Uuid, Path, description = "The entry's id")),
    responses(
        (status = 204, description = "The entry is deleted"),
        (status = 403, description = "The credential can't change an agent's memory", body = MemoryErrorBody),
        (status = 404, description = "The entry does not exist for this caller", body = MemoryErrorBody),
        (status = 500, description = "Internal server error", body = MemoryErrorBody),
    ),
    tag = "memory"
)]
#[tracing::instrument(skip_all, fields(actor = %user.acting_entity(), entry = %id))]
pub async fn delete_memory_entry_handler<T: BotMemoryService, Auth: RoxAuthorizationService>(
    State(service): State<Arc<T>>,
    user: RoxAuthorizationExtractor<Auth, ActingUser>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Response {
    let bot = match EntryCaller::of(&user.authorization, &headers).edit_scope() {
        Ok(bot) => bot,
        Err(refusal) => return refusal,
    };

    match service
        .delete_entry(&user.authorization.user.rox_user_id, bot, id)
        .await
    {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(error) => memory_error_response(error),
    }
}
