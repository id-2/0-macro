use ::axum::{
    extract::{FromRef, MatchedPath, OriginalUri},
    http::{HeaderMap, StatusCode, request::Parts},
};
use account_manager_scope::ScopeRefusal;
use rootcause::Report;
use rox_tower_layers::ResponseHooks;

use rox_authorization_core::models::AccountManagerCredential;
use rox_authorization_core::models::AccountManagerRequest;
use rox_authorization_core::models::AuthorizedUserApiKey;
use rox_authorization_core::models::CredentialOrigin;
use rox_authorization_core::models::RoxAuthorizationError;
use rox_authorization_core::models::RoxUserAuthentication;
use rox_authorization_core::ports::RoxAuthorizationService;

use super::{
    ACCOUNT_MANAGER_AGENT_ATTRIBUTE, ACCOUNT_MANAGER_GRANT_ATTRIBUTE, RoxAuthorizationRejection,
    RoxAuthorizationState, agent_telemetry_id, authenticated_user, log_authorization_failure,
    rejection, status_rejection,
};

/// Header carrying a user API key.
pub use rox_auth::credential::USER_API_KEY_HEADER;

/// Span attribute naming what an account manager refused outside its grant
/// lacked: the scopes, comma separated, or `never` when no scope reaches the
/// request.
pub const ACCOUNT_MANAGER_SCOPE_REFUSED_ATTRIBUTE: &str = "account_manager.scope_refused";

/// Header naming the account manager grant a user API key acts through.
pub use rox_auth::credential::ACCOUNT_MANAGER_GRANT_HEADER;

/// Authenticate a user API key, or, with an account manager grant
/// (`account_manager_grant`, from [`ACCOUNT_MANAGER_GRANT_HEADER`]), the
/// managed account an agent's key acts for. Both a delegated key and a legacy
/// manager key become the same [`CredentialOrigin::AccountManager`], so every
/// refusal and redaction keyed on it applies to both. A grant the key can't
/// act through is 401, never the key's own account.
pub(super) async fn authorize_user_api_key_request<S, Svc>(
    parts: &Parts,
    state: &S,
    account_manager_grant: Option<uuid::Uuid>,
) -> Result<RoxUserAuthentication, RoxAuthorizationRejection>
where
    RoxAuthorizationState<Svc>: FromRef<S>,
    Svc: RoxAuthorizationService,
{
    let api_key = user_api_key(&parts.headers)?;
    let authorization = RoxAuthorizationState::<Svc>::from_ref(state);
    let authorized = match account_manager_grant {
        // A delegated request is never answered from a cached resolution:
        // that would be the agent's own key, not the grant it acts through.
        Some(grant_id) => authorization
            .service
            .authorize_delegated_user_api_key(&api_key, grant_id)
            .await
            .map_err(user_api_key_authorization_rejection)?,
        None => match ResolvedUserApiKey::cached(parts, &api_key) {
            Some(authorized) => authorized,
            None => authorization
                .service
                .authorize_user_api_key(&api_key)
                .await
                .map_err(user_api_key_authorization_rejection)?,
        },
    };

    let origin = match authorized.account_manager {
        Some(credential) => {
            record_account_manager(parts, &authorization, &credential);
            refuse_out_of_scope(parts, &credential)?;
            CredentialOrigin::AccountManager(credential)
        }
        None => CredentialOrigin::UserApiKey,
    };

    authenticated_user(authorized.user_context, origin)
}

/// Holds a manager's credential to its grant's scopes, on every route of
/// every service that accepts user API keys: a request outside them is 403,
/// and so is any request the SDK doesn't make
/// ([`account_manager_scope::requirement`]). Nested routers strip their
/// prefix from `parts.uri`, so the path comes from [`OriginalUri`] when the
/// router recorded it.
fn refuse_out_of_scope(
    parts: &Parts,
    credential: &AccountManagerCredential,
) -> Result<(), RoxAuthorizationRejection> {
    use tracing_opentelemetry::OpenTelemetrySpanExt;

    let path = parts
        .extensions
        .get::<OriginalUri>()
        .map_or_else(|| parts.uri.path(), |original| original.0.path());
    let requirement = account_manager_scope::requirement(parts.method.as_str(), path);
    let Err(refusal) = requirement.check(credential.scopes) else {
        return Ok(());
    };

    let (refused, missing) = match refusal {
        ScopeRefusal::Needs(scopes) => (scopes.to_string(), Some(scopes)),
        ScopeRefusal::NotForManagers => ("never".to_owned(), None),
    };
    tracing::Span::current()
        .set_attribute(ACCOUNT_MANAGER_SCOPE_REFUSED_ATTRIBUTE, refused.clone());
    tracing::info!(
        grant_id = %credential.grant_id,
        method = %parts.method,
        scope_refused = %refused,
        "refused an account manager outside its grant's scopes"
    );
    Err(RoxAuthorizationRejection {
        status: StatusCode::FORBIDDEN,
        message: refusal.to_string().into(),
        account_manager_scope: missing,
    })
}

/// Key under which a request registers its manager activity record, so a
/// route that authenticates twice records once.
const ACCOUNT_MANAGER_REQUEST_HOOK: &str = "rox_authorization.account_manager_request";

/// Puts the grant and its manager on the request span, and queues the
/// request for the grant's activity record once its response is ready.
/// Recorded here, where the credential is resolved, so every route served to
/// a manager is recorded, including ones that go on to refuse it.
fn record_account_manager<Svc>(
    parts: &Parts,
    authorization: &RoxAuthorizationState<Svc>,
    credential: &AccountManagerCredential,
) where
    Svc: RoxAuthorizationService,
{
    use tracing_opentelemetry::OpenTelemetrySpanExt;

    let span = tracing::Span::current();
    span.set_attribute(
        ACCOUNT_MANAGER_GRANT_ATTRIBUTE,
        credential.grant_id.to_string(),
    );
    if let Some(agent) = agent_telemetry_id(credential.manager_user_id.as_ref()) {
        span.set_attribute(ACCOUNT_MANAGER_AGENT_ATTRIBUTE, agent);
    }

    let request = AccountManagerRequest {
        grant_id: credential.grant_id,
        method: parts.method.as_str().to_owned(),
        route: parts
            .extensions
            .get::<MatchedPath>()
            .map(|route| route.as_str().to_owned()),
        status_code: None,
        occurred_at: chrono::Utc::now(),
    };
    let Some(hooks) = parts.extensions.get::<ResponseHooks>() else {
        // A service without `RoxRequestIdAndTracingLayer` reports no
        // status, but still records the request.
        authorization
            .service
            .record_account_manager_request(request);
        return;
    };
    let service = authorization.service.clone();
    hooks.register_once(ACCOUNT_MANAGER_REQUEST_HOOK, move |status| {
        service.record_account_manager_request(AccountManagerRequest {
            status_code: status.map(|status| status.as_u16()),
            ..request
        });
    });
}

/// A user API key a middleware already resolved for this request
/// (`request_is_program`), so the route's own authorization reuses it rather
/// than looking the key up again. Only server code writes request
/// extensions, and the entry holds the key it resolved, so it never answers
/// for another key.
#[derive(Clone)]
pub(super) struct ResolvedUserApiKey {
    api_key: String,
    authorized: AuthorizedUserApiKey,
}

impl ResolvedUserApiKey {
    /// Resolve the request's user API key through the authorization service
    /// and keep the answer for the route. `None` when the request carries no
    /// key; the lookup's own error otherwise.
    pub(super) async fn resolve<Svc: RoxAuthorizationService>(
        parts: &mut Parts,
        service: &Svc,
    ) -> Option<Result<AuthorizedUserApiKey, Report<RoxAuthorizationError>>> {
        let api_key = user_api_key(&parts.headers).ok()?;
        if let Some(authorized) = Self::cached(parts, &api_key) {
            return Some(Ok(authorized));
        }
        let resolved = service.authorize_user_api_key(&api_key).await;
        if let Ok(authorized) = &resolved {
            parts.extensions.insert(Self {
                api_key,
                authorized: authorized.clone(),
            });
        }
        Some(resolved)
    }

    fn cached(parts: &Parts, api_key: &str) -> Option<AuthorizedUserApiKey> {
        parts
            .extensions
            .get::<Self>()
            .filter(|resolved| resolved.api_key == api_key)
            .map(|resolved| resolved.authorized.clone())
    }
}

fn user_api_key(headers: &HeaderMap) -> Result<String, RoxAuthorizationRejection> {
    let header = headers
        .get(USER_API_KEY_HEADER)
        .ok_or_else(|| rejection("unauthorized"))?;
    let key = header.to_str().map_err(|_| rejection("unauthorized"))?;
    if key.trim().is_empty() {
        return Err(rejection("unauthorized"));
    }

    Ok(key.to_owned())
}

fn user_api_key_authorization_rejection(
    error: Report<RoxAuthorizationError>,
) -> RoxAuthorizationRejection {
    let rejection = match error.current_context() {
        RoxAuthorizationError::CredentialsExpired
        | RoxAuthorizationError::InvalidCredentials
        | RoxAuthorizationError::ActingUserNotAuthorized
        | RoxAuthorizationError::BotScopeNotAuthorized => rejection("unauthorized"),
        RoxAuthorizationError::Unavailable => {
            status_rejection(StatusCode::INTERNAL_SERVER_ERROR, "internal server error")
        }
    };
    log_authorization_failure(&error, "user api key authorization failed");
    rejection
}
