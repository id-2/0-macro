//! Read the signed-in user's live integrations and request a human connection.
//! No provider redirect, token, or account identifiers leave this boundary.

use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, State, rejection::JsonRejection},
    http::StatusCode,
    routing::get,
};
use integrations_core::models::{ConnectorKey, Status};
use integrations_core::service::ConnectionManagementService;
use rox_user_id::user_id::RoxUserIdStr;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use utoipa::ToSchema;
use uuid::Uuid;

use super::agent_onboarding::{AgentOnboardingFailure, AgentUser, agent_owner, enforce_rate_limit};
use super::context::ApiContext;

const PROVIDERS: [(&str, &str); 8] = [
    ("gmail", "Gmail"),
    ("google_calendar", "Google Calendar"),
    ("outlook", "Outlook"),
    ("microsoft_calendar", "Microsoft Calendar"),
    ("notion", "Notion"),
    ("linear", "Linear"),
    ("github", "GitHub"),
    ("slack", "Slack"),
];

#[derive(Debug, Serialize, ToSchema)]
pub struct AgentOnboardingProvider {
    id: &'static str,
    label: &'static str,
    connected: bool,
    requested: bool,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AgentOnboardingConnectionsResponse {
    providers: Vec<AgentOnboardingProvider>,
    setup_url: String,
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RequestAgentOnboardingConnections {
    run_id: Uuid,
    providers: Vec<String>,
}

pub(super) fn router() -> Router<ApiContext> {
    Router::new()
        .route(
            "/onboarding/agent/connections",
            get(get_agent_onboarding_connections).post(request_agent_onboarding_connections),
        )
        .layer(DefaultBodyLimit::max(4096))
}

fn internal(_: impl std::fmt::Debug) -> AgentOnboardingFailure {
    tracing::warn!("onboarding connection status failed");
    AgentOnboardingFailure::new(
        StatusCode::SERVICE_UNAVAILABLE,
        "connections_unavailable",
        "Connection status is temporarily unavailable",
    )
}

fn validated_providers(providers: &[String]) -> Result<Vec<&'static str>, AgentOnboardingFailure> {
    let invalid = || {
        AgentOnboardingFailure::new(
            StatusCode::BAD_REQUEST,
            "invalid_providers",
            "Choose between one and eight supported provider IDs",
        )
    };
    if providers.is_empty() || providers.len() > PROVIDERS.len() {
        return Err(invalid());
    }
    let ids: BTreeSet<_> = providers
        .iter()
        .map(|id| {
            PROVIDERS
                .iter()
                .find_map(|&(allowed, _)| (allowed == id).then_some(allowed))
                .ok_or_else(&invalid)
        })
        .collect::<Result<_, _>>()?;
    Ok(ids.into_iter().collect())
}

fn wizard_url(origin: &url::Url) -> Option<String> {
    if !matches!(origin.scheme(), "http" | "https")
        || origin.host().is_none()
        || !origin.username().is_empty()
        || origin.password().is_some()
    {
        return None;
    }
    origin
        .join("/app/home?agentSetup=1")
        .ok()
        .map(|url| url.into())
}

fn provider_status(
    id: &'static str,
    label: &'static str,
    connected: bool,
    requested: bool,
) -> AgentOnboardingProvider {
    AgentOnboardingProvider {
        id,
        label,
        connected,
        requested: requested && !connected,
    }
}

async fn native_status(
    db: &sqlx::PgPool,
    owner: &RoxUserIdStr<'static>,
) -> Result<(bool, bool, bool, bool, bool), sqlx::Error> {
    sqlx::query_as(
        r#"WITH links AS (
               SELECT id, provider, grant_generation FROM email_links
               WHERE rox_id = $1 AND is_sync_active AND needs_reauth IS FALSE
                 AND deleting_at IS NULL AND provider IN ('GMAIL', 'OUTLOOK')
           )
           SELECT EXISTS(SELECT 1 FROM links WHERE provider = 'GMAIL'),
                  EXISTS(SELECT 1 FROM links l JOIN email_link_google_scopes g ON g.link_id = l.id
                    WHERE l.provider = 'GMAIL' AND g.calendar_disabled_at IS NULL
                      AND (g.granted_scopes @> $2::text[] OR g.granted_scopes @> ARRAY[$3]::text[])),
                  EXISTS(SELECT 1 FROM links WHERE provider = 'OUTLOOK'),
                  EXISTS(SELECT 1 FROM links l JOIN email_link_microsoft_scopes m ON m.link_id = l.id
                    WHERE l.provider = 'OUTLOOK' AND m.grant_generation = l.grant_generation
                      AND m.calendar_disabled_at IS NULL AND m.granted_scopes @> ARRAY['Calendars.ReadWrite']::text[]),
                  EXISTS(SELECT 1 FROM github_links WHERE rox_id = $1)"#,
    )
    .bind(owner.as_ref())
    .bind(calendar_events_core::models::GOOGLE_CALENDAR_SCOPES.as_slice())
    .bind(calendar_events_core::models::GOOGLE_CALENDAR_FULL_SCOPE)
    .fetch_one(db)
    .await
}

async fn connection_status(
    state: &ApiContext,
    owner: &RoxUserIdStr<'static>,
    requested: &[String],
    setup_url: String,
) -> Result<Json<AgentOnboardingConnectionsResponse>, AgentOnboardingFailure> {
    let (native, connectors) = tokio::join!(
        native_status(&state.db, owner),
        state.connectors.list(owner)
    );
    let (gmail, google_calendar, outlook, microsoft_calendar, github) = native.map_err(internal)?;
    let connectors = connectors.map_err(internal)?;
    let providers = PROVIDERS
        .into_iter()
        .map(|(id, label)| {
            let featured = || {
                connectors.iter().any(|connector| {
                    matches!(connector.key(), ConnectorKey::App(app) if app.as_str() == id)
                        && connector.status() == Status::Connected
                })
            };
            let connected = match id {
                "gmail" => gmail,
                "google_calendar" => google_calendar,
                "outlook" => outlook,
                "microsoft_calendar" => microsoft_calendar,
                "github" => github || featured(),
                _ => featured(),
            };
            provider_status(
                id,
                label,
                connected,
                requested.iter().any(|value| value == id),
            )
        })
        .collect();
    Ok(Json(AgentOnboardingConnectionsResponse {
        providers,
        setup_url,
    }))
}

fn setup_url() -> Result<String, AgentOnboardingFailure> {
    let origin = service_urls::AppServiceUrl::new().map_err(internal)?;
    let origin = url::Url::parse(origin.as_str()).map_err(internal)?;
    wizard_url(&origin).ok_or_else(|| internal("invalid configured app origin"))
}

#[utoipa::path(get, path = "/onboarding/agent/connections", tag = "agent-onboarding", operation_id = "get_agent_onboarding_connections",
    responses((status = 200, body = AgentOnboardingConnectionsResponse), (status = 401), (status = 429), (status = 503)))]
pub(super) async fn get_agent_onboarding_connections(
    State(state): State<ApiContext>,
    user: AgentUser,
) -> Result<Json<AgentOnboardingConnectionsResponse>, AgentOnboardingFailure> {
    let owner_id = agent_owner(&user.authorization)?;
    let owner = &user.authorization.rox_user_id;
    enforce_rate_limit(&state, owner_id, "byo-connections-read", 2000).await?;
    let requested: Vec<String> = sqlx::query_scalar(
        "SELECT requested_providers FROM byo_onboarding_run
         WHERE user_id = $1 AND state IN ('active', 'complete')
         ORDER BY updated_at DESC LIMIT 1",
    )
    .bind(owner.as_ref())
    .fetch_optional(&state.db)
    .await
    .map_err(internal)?
    .unwrap_or_default();
    connection_status(&state, owner, &requested, setup_url()?).await
}

#[utoipa::path(post, path = "/onboarding/agent/connections", tag = "agent-onboarding", operation_id = "request_agent_onboarding_connections",
    request_body = RequestAgentOnboardingConnections,
    responses((status = 200, body = AgentOnboardingConnectionsResponse), (status = 400), (status = 401),
              (status = 404), (status = 409), (status = 413), (status = 429), (status = 503)))]
pub(super) async fn request_agent_onboarding_connections(
    State(state): State<ApiContext>,
    user: AgentUser,
    body: Result<Json<RequestAgentOnboardingConnections>, JsonRejection>,
) -> Result<Json<AgentOnboardingConnectionsResponse>, AgentOnboardingFailure> {
    let owner_id = agent_owner(&user.authorization)?;
    let owner = &user.authorization.rox_user_id;
    enforce_rate_limit(&state, owner_id, "byo-connections-write", 60).await?;
    let Json(body) = body.map_err(|error| {
        let status = if error.status() == StatusCode::PAYLOAD_TOO_LARGE {
            StatusCode::PAYLOAD_TOO_LARGE
        } else {
            StatusCode::BAD_REQUEST
        };
        AgentOnboardingFailure::new(
            status,
            "invalid_connections_request",
            "Expected a run ID and a list of provider IDs",
        )
    })?;
    let requested = validated_providers(&body.providers)?;
    let url = setup_url()?;
    let mut tx = state.db.begin().await.map_err(internal)?;
    onboarding_outbound::pg_agent_run::lock_active(&mut tx, owner.as_ref(), body.run_id).await?;
    let requested: Vec<String> = sqlx::query_scalar(
        "UPDATE byo_onboarding_run SET requested_providers = ARRAY(
             SELECT DISTINCT unnest(requested_providers || $2::text[]) ORDER BY 1
         ), updated_at = clock_timestamp() WHERE id = $1 RETURNING requested_providers",
    )
    .bind(body.run_id)
    .bind(&requested)
    .fetch_one(&mut *tx)
    .await
    .map_err(internal)?;
    tx.commit().await.map_err(internal)?;
    connection_status(&state, owner, &requested, url).await
}

#[cfg(test)]
mod test;
