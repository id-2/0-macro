//! What a team's admins let its members' personal bots spend in a day, for the
//! team's settings. The owner console and the platform's size stay above it.

#[cfg(test)]
mod test;

use ai_admission::pg_team_limits::{TeamLimitError, TeamLimits, set_team_limit, team_limits};
use axum::extract::{FromRef, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use rox_authorization_core::ports::RoxAuthorizationService;
use rox_authorization_inbound::{
    RoxAuthorizationExtractor, RoxAuthorizationState, UserOnly, is_in_person,
};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;

/// `/team/bot-limits`, for a state that has the database and authorization.
pub fn router<Auth, St>() -> Router<St>
where
    Auth: RoxAuthorizationService,
    St: Clone + Send + Sync + 'static,
    PgPool: FromRef<St>,
    RoxAuthorizationState<Auth>: FromRef<St>,
{
    Router::new().route(
        "/team/bot-limits",
        get(get_handler::<Auth>).put(put_handler::<Auth>),
    )
}

/// One person's daily limit for bots, as their team's admins set it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TeamMemberBotLimit {
    /// The person.
    pub user_id: String,
    /// The size set for them alone, in micro-dollars; absent when they have
    /// the team's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pub limit_micros: Option<i64>,
    /// The most that can be set for them.
    pub allowed_micros: i64,
}

/// The daily limits for bots of a team's people.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TeamBotLimits {
    /// The size for everyone without one of their own, in micro-dollars;
    /// absent when the admins set none and what Rox allows holds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pub limit_micros: Option<i64>,
    /// The most that can be set for the team.
    pub allowed_micros: i64,
    /// The team's people.
    pub members: Vec<TeamMemberBotLimit>,
}

impl From<TeamLimits> for TeamBotLimits {
    fn from(limits: TeamLimits) -> Self {
        Self {
            limit_micros: limits.limit_micros,
            allowed_micros: limits.allowed_micros,
            members: limits
                .members
                .into_iter()
                .map(|member| TeamMemberBotLimit {
                    user_id: member.user_id,
                    limit_micros: member.limit_micros,
                    allowed_micros: member.allowed_micros,
                })
                .collect(),
        }
    }
}

/// A new size.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SetTeamBotLimit {
    /// Whom it is for; the whole team when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pub user_id: Option<String>,
    /// The size in micro-dollars, `null` to remove it.
    #[schema(required)]
    pub limit_micros: Option<i64>,
}

/// Why a team's limits can't be shown or changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum TeamBotLimitErrorCode {
    /// The caller administers no team.
    NotTeamAdmin,
    /// Only the admin in person changes a limit, not a program of theirs.
    PersonOnly,
    /// Nobody of that id in the team.
    NotInTeam,
    /// Below zero or above what Rox allows.
    LimitOutOfRange,
    /// The limits couldn't be read or saved.
    Unavailable,
}

/// The body of a refusal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TeamBotLimitRefused {
    /// The reason, for the app.
    pub code: TeamBotLimitErrorCode,
    /// The reason, in words.
    pub message: String,
    /// The most that can be set, when the size was out of range.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pub allowed_micros: Option<i64>,
}

/// [`TeamBotLimitRefused`] with its status.
#[derive(Debug)]
pub struct Refusal(StatusCode, TeamBotLimitRefused);

impl IntoResponse for Refusal {
    fn into_response(self) -> Response {
        (self.0, Json(self.1)).into_response()
    }
}

impl From<TeamLimitError> for Refusal {
    fn from(error: TeamLimitError) -> Self {
        use TeamBotLimitErrorCode as Code;
        let (status, code, allowed_micros) = match &error {
            TeamLimitError::NotAdmin => (StatusCode::FORBIDDEN, Code::NotTeamAdmin, None),
            TeamLimitError::NotMember => (StatusCode::NOT_FOUND, Code::NotInTeam, None),
            TeamLimitError::OutOfRange { allowed_micros } => (
                StatusCode::BAD_REQUEST,
                Code::LimitOutOfRange,
                Some(*allowed_micros),
            ),
            TeamLimitError::Store(error) => {
                tracing::error!(?error, "a team's limits for bots are unavailable");
                (StatusCode::INTERNAL_SERVER_ERROR, Code::Unavailable, None)
            }
        };
        Self(
            status,
            TeamBotLimitRefused {
                code,
                message: error.to_string(),
                allowed_micros,
            },
        )
    }
}

/// The daily limits for bots of the team the caller administers.
#[utoipa::path(
    get,
    operation_id = "get_team_bot_limits",
    path = "/team/bot-limits",
    responses(
        (status = 200, body = TeamBotLimits),
        (status = 401, description = "Not signed in"),
        (status = 403, body = TeamBotLimitRefused),
        (status = 500, body = TeamBotLimitRefused),
    ),
)]
#[tracing::instrument(skip_all)]
pub async fn get_handler<Auth>(
    State(db): State<PgPool>,
    caller: RoxAuthorizationExtractor<Auth, UserOnly>,
) -> Result<Json<TeamBotLimits>, Refusal>
where
    Auth: RoxAuthorizationService,
{
    let admin = &caller.authorization.rox_user_id;
    Ok(Json(team_limits(&db, admin).await?.into()))
}

/// Set or remove the daily limit for bots of a member, or of the whole team.
#[utoipa::path(
    put,
    operation_id = "set_team_bot_limit",
    path = "/team/bot-limits",
    request_body = SetTeamBotLimit,
    responses(
        (status = 200, body = TeamBotLimits),
        (status = 400, body = TeamBotLimitRefused),
        (status = 401, description = "Not signed in"),
        (status = 403, body = TeamBotLimitRefused),
        (status = 404, body = TeamBotLimitRefused),
        (status = 500, body = TeamBotLimitRefused),
    ),
)]
#[tracing::instrument(skip_all)]
pub async fn put_handler<Auth>(
    State(db): State<PgPool>,
    headers: HeaderMap,
    caller: RoxAuthorizationExtractor<Auth, UserOnly>,
    Json(size): Json<SetTeamBotLimit>,
) -> Result<Json<TeamBotLimits>, Refusal>
where
    Auth: RoxAuthorizationService,
{
    let user = &caller.authorization;
    if !is_in_person(user, &headers) {
        return Err(Refusal(
            StatusCode::FORBIDDEN,
            TeamBotLimitRefused {
                code: TeamBotLimitErrorCode::PersonOnly,
                message: "Only you can change this, not a program.".to_owned(),
                allowed_micros: None,
            },
        ));
    }
    let admin = &user.rox_user_id;
    let member = size.user_id.as_deref();
    let limits = set_team_limit(&db, admin, member, size.limit_micros).await?;
    Ok(Json(limits.into()))
}
