use axum::{Json, extract::State};
use entity_access_core::ports::EntityAccessService;
use {
    rox_authorization_core::ports::RoxAuthorizationService,
    rox_authorization_inbound::RoxAuthorizationExtractor,
    rox_authorization_inbound::UserOrInternal,
};

use teams_core::{
    model::{CreateTeamError, CreateTeamOptions, Team, TeamVisibility},
    team_repo::TeamService,
};

use super::TeamRouterState;

/// The request body to create a new team
#[derive(serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct CreateTeamRequest {
    /// The name of the team
    pub name: String,
    /// Whether colleagues who sign up with the owner's work email domain join
    /// the team automatically. Ignored for generic email providers (including `rox.one`).
    #[serde(default = "default_allow_domain_join")]
    pub allow_domain_join: bool,
    /// Optional public `@handle` for the team (validated via `MailboxHandle::parse_normalized`,
    /// separate from the internal `slug`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handle: Option<String>,
    /// Optional initial profile visibility (`"private"` or `"public"`). Defaults to `"private"`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visibility: Option<String>,
    /// Optional explicit storage contribution cap in bytes toward the team's shared drive.
    /// Defaults to `0` until explicit consent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub storage_contribution_cap_bytes: Option<i64>,
}

fn default_allow_domain_join() -> bool {
    true
}

/// Creates a new team.
#[utoipa::path(
    post,
    path = "/team",
    operation_id = "create_team",
    responses(
        (status = 200, body = Team),
        (status = 400, body = model_error_response::ErrorResponse),
        (status = 403, body = model_error_response::ErrorResponse),
        (status = 409, body = model_error_response::ErrorResponse),
        (status = 500, body = model_error_response::ErrorResponse),
    ),
)]
#[tracing::instrument(skip_all, err)]
pub async fn handler<
    T: TeamService<stripe_sdk_types::StripeSdk>,
    Eas: EntityAccessService,
    Auth: RoxAuthorizationService,
>(
    State(state): State<TeamRouterState<T, Eas, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Json(req): Json<CreateTeamRequest>,
) -> Result<Json<Team>, crate::axum_router::TeamHttpError<CreateTeamError>> {
    let user = &user.authorization.user;
    let visibility = match req.visibility.as_deref() {
        Some(raw) => TeamVisibility::parse(raw)?,
        None => TeamVisibility::Private,
    };
    let storage_contribution_cap_bytes = req.storage_contribution_cap_bytes.unwrap_or(0);
    if storage_contribution_cap_bytes < 0 {
        return Err(crate::axum_router::TeamHttpError(
            CreateTeamError::InvalidStorageContribution(storage_contribution_cap_bytes),
        ));
    }

    let options = CreateTeamOptions {
        handle: req.handle,
        visibility,
        storage_contribution_cap_bytes,
    };

    // Team creation and membership do not require a subscription. Link the
    // owner's existing subscription when present for paid billing/entitlements.
    let subscription_id = state
        .service
        .is_user_premium(&user.macro_user_id)
        .await
        .map_err(|e| CreateTeamError::StorageLayerError(e.into()))?;

    let team = state
        .service
        .create_team_with_options(
            &user.macro_user_id,
            &req.name,
            subscription_id.as_ref(),
            req.allow_domain_join,
            options,
        )
        .await?;

    Ok(Json(team))
}
