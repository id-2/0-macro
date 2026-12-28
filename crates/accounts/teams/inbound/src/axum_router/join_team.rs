use axum::extract::{Path, State};
use entity_access_core::ports::EntityAccessService;
use model_error_response::ErrorResponse;
use {
    rox_authorization_core::ports::RoxAuthorizationService,
    rox_authorization_inbound::NotAccountManager,
    rox_authorization_inbound::RoxAuthorizationExtractor,
    rox_authorization_inbound::UserOrInternal,
};

use teams_core::{model::JoinTeamError, team_repo::TeamService};

use super::TeamRouterState;

/// Path parameters for join team endpoint.
#[derive(serde::Deserialize)]
pub struct TeamInvitePathParam {
    /// The team invite ID.
    pub team_invite_id: uuid::Uuid,
}

/// Joins a team by accepting an invite.
#[utoipa::path(
    get,
    path = "/team/join/{team_invite_id}",
    operation_id = "join_team",
    params(
        ("team_invite_id" = String, Path, description = "The team invite id")
    ),
    responses(
        (status = 200),
        (status = 400, body = ErrorResponse),
        (status = 401, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    ),
)]
#[tracing::instrument(skip_all, err)]
pub async fn handler<
    T: TeamService<stripe_sdk_types::StripeSdk>,
    Eas: EntityAccessService,
    Auth: RoxAuthorizationService,
>(
    State(state): State<TeamRouterState<T, Eas, Auth>>,
    authorization: RoxAuthorizationExtractor<Auth, NotAccountManager<UserOrInternal>>,
    Path(TeamInvitePathParam { team_invite_id }): Path<TeamInvitePathParam>,
) -> Result<(), crate::axum_router::TeamHttpError<JoinTeamError>> {
    state
        .service
        .join_team(
            &team_invite_id,
            &authorization.authorization.user.rox_user_id,
        )
        .await?;
    Ok(())
}
