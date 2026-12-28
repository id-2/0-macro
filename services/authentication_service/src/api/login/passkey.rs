use std::marker::PhantomData;

use axum::{
    Json,
    extract::{self, FromRef, FromRequestParts, State},
    http::{HeaderMap, StatusCode, request::Parts},
    response::{IntoResponse, Response},
};
use chrono::Duration;
use rox_auth::{
    constant::{ROX_REGISTRATION_SESSION_COOKIE, SessionCookieScope},
    credential::{CredentialKind, TokenSource, request_credential},
};
use rox_authorization_core::{models::RoxUserAuthentication, ports::RoxAuthorizationService};
use rox_authorization_inbound::{
    OptionalMacroAuthorizationExtractor, RoxAuthorizationRejection, RoxAuthorizationState, UserOnly,
};
use rox_db_client::user::{account::AccountStatus, handles::HandleError};
use rox_user_id::handle::MailboxHandle;
use tower_cookies::Cookies;
use uuid::Uuid;

use crate::{
    api::{
        context::{ApiContext, AuthorizationService},
        utils::{
            clear_legacy_domain_session_cookies, clear_registration_session_cookie,
            create_access_token_cookie, create_refresh_token_cookie,
        },
    },
    service::{
        activation::{
            ActivationError, CompleteRegistrationInput, PERSONAL_QUOTA_BYTES,
            complete_registration_in_tx,
        },
        owner_directory::accept_invitation,
        owner_reporting::{
            self, FunnelStageInput, SIGNIN_ATTEMPT, SIGNIN_REFUSED, SIGNIN_SUCCESS,
            STAGE_ACTIVATED, STAGE_PASSKEY_REGISTERED, SigninInput,
        },
        webauthn::{
            self, AssertionInput, CHALLENGE_TTL_SECONDS, ChallengeCeremony, RegistrationInput,
            RegistrationSessionStore, WebAuthnConfig, WebAuthnError,
        },
    },
};

#[derive(serde::Deserialize, utoipa::ToSchema)]
pub(in crate::api) struct LookupRequest {
    email: String,
}

#[derive(serde::Deserialize, utoipa::ToSchema)]
pub(in crate::api) struct ChallengeRequest {
    email: String,
    #[serde(default)]
    ceremony: Option<String>,
    #[serde(default)]
    attempt_id: Option<Uuid>,
}

#[derive(serde::Deserialize, utoipa::ToSchema)]
pub(in crate::api) struct RegisterPasskeyRequest {
    email: String,
    credential_id: String,
    client_data_json: String,
    attestation_object: String,
    #[serde(default)]
    attempt_id: Option<Uuid>,
    #[serde(default)]
    transports: Option<Vec<String>>,
    #[serde(default)]
    label: Option<String>,
}

#[derive(serde::Deserialize, utoipa::ToSchema)]
pub(in crate::api) struct AssertPasskeyRequest {
    email: String,
    credential_id: String,
    client_data_json: String,
    authenticator_data: String,
    signature: String,
    #[serde(default)]
    attempt_id: Option<Uuid>,
}

/// The signed-in user calling a passkey step, if there is one.
///
/// A browser keeps sending its previous session's cookie while it signs in
/// again, and that cookie may have expired or been signed with a key since
/// replaced. It says nothing about the sign-in in progress, which the
/// registration session proves, so a refused cookie counts as no caller
/// instead of refusing the step. A credential the client chose to send (a
/// bearer, query token or API key) is still refused when it isn't valid.
pub(in crate::api) struct PasskeyCaller<Svc> {
    user: Option<RoxUserAuthentication>,
    _service: PhantomData<fn() -> Svc>,
}

impl<S, Svc> FromRequestParts<S> for PasskeyCaller<Svc>
where
    RoxAuthorizationState<Svc>: FromRef<S>,
    Svc: RoxAuthorizationService,
    S: Send + Sync + 'static,
{
    type Rejection = RoxAuthorizationRejection;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let optional =
            OptionalMacroAuthorizationExtractor::<Svc, UserOnly>::from_request_parts(parts, state)
                .await;
        let user = match optional {
            Ok(extracted) => extracted.authorization,
            Err(refused)
                if refused.status == StatusCode::UNAUTHORIZED && authenticates_by_cookie(parts) =>
            {
                tracing::info!("ignored a refused session cookie on a passkey step");
                None
            }
            Err(refused) => return Err(refused),
        };
        Ok(Self {
            user,
            _service: PhantomData,
        })
    }
}

/// Whether a session cookie is the credential this request authenticates with.
/// A cookie that can't be read as one stays refused, as on every other route.
fn authenticates_by_cookie(parts: &mut Parts) -> bool {
    request_credential(parts).is_ok_and(|credential| {
        matches!(
            credential.kind,
            CredentialKind::UserToken {
                source: TokenSource::Cookie,
                ..
            }
        )
    })
}

/// Best-effort owner reporting for passkey sign-in outcomes. Never blocks the
/// request and never changes its result; failures are only logged.
fn note_signin(
    db: &sqlx::PgPool,
    source: &'static str,
    kind: &str,
    account_id: Option<Uuid>,
    reason: Option<&str>,
) {
    owner_reporting::capture_signin(
        db,
        SigninInput {
            event_id: Uuid::now_v7().to_string(),
            kind: kind.to_owned(),
            account_id,
            profile_id: None,
            reason: reason.map(str::to_owned),
            occurred_at: chrono::Utc::now(),
            source: source.to_owned(),
            properties: std::collections::BTreeMap::new(),
        },
    );
}

fn text(status: StatusCode, body: &'static str) -> Response {
    (status, body).into_response()
}

fn map_webauthn_error(err: WebAuthnError) -> Response {
    match err {
        WebAuthnError::Database(_) => {
            tracing::error!(error = ?err, "webauthn database error");
            text(StatusCode::INTERNAL_SERVER_ERROR, "webauthn storage error")
        }
        WebAuthnError::CredentialNotFound => text(StatusCode::NOT_FOUND, "no passkey"),
        WebAuthnError::AccountNotFound => text(StatusCode::NOT_FOUND, "account not found"),
        WebAuthnError::DuplicateCredential => {
            text(StatusCode::CONFLICT, "credential already registered")
        }
        WebAuthnError::CannotRevokeLastCredential => {
            text(StatusCode::CONFLICT, "cannot revoke last passkey")
        }
        WebAuthnError::ChallengeNotFoundOrExpired => {
            text(StatusCode::BAD_REQUEST, "challenge expired")
        }
        WebAuthnError::RegistrationSessionNotFoundOrExpired => {
            text(StatusCode::UNAUTHORIZED, "registration session expired")
        }
        WebAuthnError::RegistrationSessionMismatch => {
            text(StatusCode::BAD_REQUEST, "registration session mismatch")
        }
        WebAuthnError::UnexpectedClientDataType {
            expected: "webauthn.create",
            ..
        } => text(StatusCode::BAD_REQUEST, "not a registration"),
        WebAuthnError::UnexpectedClientDataType {
            expected: "webauthn.get",
            ..
        } => text(StatusCode::BAD_REQUEST, "not an assertion"),
        WebAuthnError::ChallengeMismatch => text(StatusCode::BAD_REQUEST, "challenge mismatch"),
        WebAuthnError::OriginMismatch { .. } | WebAuthnError::CrossOriginNotAllowed => {
            text(StatusCode::BAD_REQUEST, "origin mismatch")
        }
        WebAuthnError::RpIdHashMismatch => text(StatusCode::BAD_REQUEST, "rpIdHash mismatch"),
        WebAuthnError::UserPresenceRequired => {
            text(StatusCode::BAD_REQUEST, "user presence required")
        }
        WebAuthnError::UserVerificationRequired => {
            text(StatusCode::BAD_REQUEST, "user verification required")
        }
        WebAuthnError::InvalidSignature => text(StatusCode::BAD_REQUEST, "invalid signature"),
        WebAuthnError::SignCountRegression { .. } => {
            text(StatusCode::BAD_REQUEST, "cloned authenticator detected")
        }
        WebAuthnError::CredentialIdMismatch => text(StatusCode::BAD_REQUEST, "credential mismatch"),
        WebAuthnError::UnsupportedAlgorithm => {
            text(StatusCode::BAD_REQUEST, "unsupported public key algorithm")
        }
        WebAuthnError::MalformedBase64
        | WebAuthnError::MalformedClientDataJson
        | WebAuthnError::MalformedCbor(_)
        | WebAuthnError::MalformedAttestationObject(_)
        | WebAuthnError::MalformedAuthenticatorData(_)
        | WebAuthnError::InvalidAuthenticatorFlags
        | WebAuthnError::MissingAttestedCredentialData
        | WebAuthnError::InvalidPublicKey(_)
        | WebAuthnError::UnexpectedClientDataType { .. } => {
            text(StatusCode::BAD_REQUEST, "invalid webauthn payload")
        }
    }
}

fn registration_session_token(cookies: &Cookies) -> Option<String> {
    cookies
        .get(ROX_REGISTRATION_SESSION_COOKIE)
        .map(|c| c.value().to_owned())
        .filter(|v| !v.trim().is_empty())
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum PasskeyRegistrationAuth {
    /// Valid `__Host-rox-reg-session` cookie bound to `(email, Register, attempt_id)`.
    RegistrationSession { attempt_id: Uuid },
    /// Active authenticated human session owned by the same `email` (adding 2nd+ passkey).
    AuthenticatedHumanSession { attempt_id: Option<Uuid> },
}

fn authenticated_human_email(user: &RoxUserAuthentication) -> Option<String> {
    if !user.is_human_session() || user.routine_id.is_some() {
        return None;
    }
    let email = user
        .user_context
        .user_id
        .strip_prefix("macro|")
        .unwrap_or(&user.user_context.user_id)
        .trim()
        .to_ascii_lowercase();
    (!email.is_empty()).then_some(email)
}

/// Strictly authorizes passkey registration (`challenge` with `register` ceremony and
/// `register_passkey`).
///
/// Requires either:
/// 1. A valid `__Host-rox-reg-session` cookie bound to the same `email`, `Register` ceremony,
///    and matching `attempt_id` (if provided); OR
/// 2. An active authenticated human session owned by `email` (for enrolling a 2nd+ passkey).
///
/// Never falls back to a client-supplied `attempt_id` without one of these proofs.
#[cfg_attr(not(test), allow(dead_code))]
fn authorize_passkey_registration(
    store: &RegistrationSessionStore,
    reg_token: Option<&str>,
    authenticated_user: Option<&RoxUserAuthentication>,
    email: &str,
    requested_attempt_id: Option<Uuid>,
) -> Result<PasskeyRegistrationAuth, Response> {
    if let Some(tok) = reg_token {
        let Some(session) = store.peek(tok) else {
            return Err(text(
                StatusCode::UNAUTHORIZED,
                "registration session expired",
            ));
        };
        if session.email != email || session.required_ceremony != ChallengeCeremony::Register {
            return Err(text(
                StatusCode::BAD_REQUEST,
                "registration session mismatch",
            ));
        }
        if let Some(requested_attempt) = requested_attempt_id
            && requested_attempt != session.attempt_id
        {
            return Err(text(
                StatusCode::BAD_REQUEST,
                "registration session mismatch",
            ));
        }
        return Ok(PasskeyRegistrationAuth::RegistrationSession {
            attempt_id: session.attempt_id,
        });
    }

    if let Some(user) = authenticated_user
        && authenticated_human_email(user).as_deref() == Some(email)
    {
        return Ok(PasskeyRegistrationAuth::AuthenticatedHumanSession {
            attempt_id: requested_attempt_id,
        });
    }

    Err(text(
        StatusCode::UNAUTHORIZED,
        "registration session or authenticated session required",
    ))
}

async fn authorize_passkey_registration_async(
    store: &RegistrationSessionStore,
    reg_token: Option<&str>,
    authenticated_user: Option<&RoxUserAuthentication>,
    email: &str,
    requested_attempt_id: Option<Uuid>,
) -> Result<PasskeyRegistrationAuth, Response> {
    if let Some(tok) = reg_token {
        let Some(session) = store
            .validate_async(tok)
            .await
            .map_err(map_webauthn_error)?
        else {
            return Err(text(
                StatusCode::UNAUTHORIZED,
                "registration session expired",
            ));
        };
        if session.email != email || session.required_ceremony != ChallengeCeremony::Register {
            return Err(text(
                StatusCode::BAD_REQUEST,
                "registration session mismatch",
            ));
        }
        if let Some(requested_attempt) = requested_attempt_id
            && !session.attempt_id.is_nil()
            && requested_attempt != session.attempt_id
        {
            return Err(text(
                StatusCode::BAD_REQUEST,
                "registration session mismatch",
            ));
        }
        let attempt_id = if session.attempt_id.is_nil() {
            requested_attempt_id.unwrap_or_else(Uuid::now_v7)
        } else {
            session.attempt_id
        };
        return Ok(PasskeyRegistrationAuth::RegistrationSession { attempt_id });
    }

    if let Some(user) = authenticated_user
        && authenticated_human_email(user).as_deref() == Some(email)
    {
        return Ok(PasskeyRegistrationAuth::AuthenticatedHumanSession {
            attempt_id: requested_attempt_id,
        });
    }

    Err(text(
        StatusCode::UNAUTHORIZED,
        "registration session or authenticated session required",
    ))
}

/// Allows `active`, `pending`, or unlinked accounts to register a passkey and blocks
/// `suspended`/`closed` accounts. `pending` accounts are atomically activated inside the same
/// PostgreSQL transaction as passkey storage before session cookies are released.
fn ensure_account_status_allows_direct_passkey_register(
    status: Option<AccountStatus>,
) -> Result<(), Response> {
    match status {
        Some(AccountStatus::Suspended | AccountStatus::Closed) => {
            Err(text(StatusCode::FORBIDDEN, "account is inactive"))
        }
        Some(AccountStatus::Active) | Some(AccountStatus::Pending) | None => Ok(()),
    }
}

fn map_activation_error(err: ActivationError) -> Response {
    match err {
        ActivationError::AccountNotFound => text(StatusCode::NOT_FOUND, "account not found"),
        ActivationError::AccountSuspended | ActivationError::AccountClosed => {
            text(StatusCode::FORBIDDEN, "account is inactive")
        }
        ActivationError::Handle(
            HandleError::AlreadyTaken
            | HandleError::ReservationExpired
            | HandleError::AlreadyHasActiveHandle
            | HandleError::HandleChangeDisabled,
        ) => text(StatusCode::CONFLICT, "handle conflict during registration"),
        ActivationError::Handle(HandleError::InvalidOrReserved) => {
            text(StatusCode::BAD_REQUEST, "invalid or reserved handle")
        }
        ActivationError::Handle(HandleError::RateLimited) => {
            text(StatusCode::TOO_MANY_REQUESTS, "too many handle requests")
        }
        ActivationError::Handle(HandleError::Database(_))
        | ActivationError::Provisioning(_)
        | ActivationError::AccountState(_)
        | ActivationError::Database(_)
        | ActivationError::Serialization(_) => {
            tracing::error!(error = ?err, "failed to activate account during passkey registration");
            text(
                StatusCode::INTERNAL_SERVER_ERROR,
                "unable to complete registration",
            )
        }
    }
}

/// Resolves an immutable `account_id` for a verified `email`, lazily provisioning a missing
/// FusionAuth user into `roxdb` (`rox_user` + `accounts` + `account_user_links`) when needed.
async fn ensure_account_id_for_verified_email(
    ctx: &ApiContext,
    email: &str,
) -> Result<Option<Uuid>, Response> {
    if let Some(account_id) = webauthn::resolve_or_ensure_account_id_for_email(&ctx.db, email)
        .await
        .map_err(map_webauthn_error)?
    {
        return Ok(Some(account_id));
    }

    let fusionauth_user_id = match ctx.auth_client.get_user_id_by_email(email).await {
        Ok(user_id) => user_id,
        Err(err) => {
            tracing::warn!(
                email = %email,
                error = ?err,
                "verified passkey email has no account in roxdb or FusionAuth"
            );
            return Ok(None);
        }
    };

    tracing::info!(
        email = %email,
        fusionauth_user_id = %fusionauth_user_id,
        "lazily provisioning FusionAuth user into roxdb before passkey registration"
    );
    if let Err(err) = crate::service::user::create_user::create_user(
        &fusionauth_user_id,
        email,
        email,
        true,
        &ctx.db,
        &ctx.stripe_client,
        false,
    )
    .await
    {
        tracing::warn!(
            email = %email,
            error = ?err,
            "lazy roxdb provisioning returned error; re-checking account link"
        );
    }

    webauthn::resolve_or_ensure_account_id_for_email(&ctx.db, email)
        .await
        .map_err(map_webauthn_error)
}

async fn upgrade_registration_session(
    cookies: &Cookies,
    email: &str,
    attempt_id: Uuid,
    ceremony: ChallengeCeremony,
) -> Result<Option<String>, Response> {
    let Some(reg_token) = registration_session_token(cookies) else {
        return Ok(None);
    };
    let held = RegistrationSessionStore::global()
        .consume_async(&reg_token, email, Some(attempt_id), ceremony)
        .await
        .map_err(map_webauthn_error)?;

    cookies.add(create_access_token_cookie(&held.access_token));
    cookies.add(create_refresh_token_cookie(&held.refresh_token));
    if SessionCookieScope::from_env().is_host_only() {
        for cleared in clear_legacy_domain_session_cookies() {
            cookies.add(cleared);
        }
    }
    cookies.add(clear_registration_session_cookie());
    Ok(Some(held.access_token))
}

async fn record_passkey_stepups(
    db: &sqlx::PgPool,
    headers: &HeaderMap,
    issued_access_token: Option<&str>,
    account_id: Uuid,
) -> Result<(), Response> {
    let ttl = Duration::seconds(webauthn::SESSION_STEPUP_TTL_SECONDS);
    if let Some(issued) = issued_access_token.filter(|t| !t.trim().is_empty()) {
        let issued_fp = webauthn::session_stepup_fingerprint_for_token(issued);
        webauthn::record_session_stepup(db, &issued_fp, account_id, ttl)
            .await
            .map_err(map_webauthn_error)?;
    }
    if let Some(caller_fp) = webauthn::session_stepup_fingerprint(headers) {
        webauthn::record_session_stepup(db, &caller_fp, account_id, ttl)
            .await
            .map_err(map_webauthn_error)?;
    }
    Ok(())
}

/// Reports whether this email already has an active passkey in PostgreSQL.
#[utoipa::path(
    post,
    operation_id = "passkey_lookup",
    path = "/login/passwordless/passkey/lookup",
    responses(
        (status = 200, body = String),
        (status = 400, body = String),
        (status = 500, body = String),
    )
)]
#[tracing::instrument(skip(ctx, req), err(Debug))]
pub(in crate::api) async fn lookup(
    State(ctx): State<ApiContext>,
    extract::Json(req): extract::Json<LookupRequest>,
) -> Result<Response, Response> {
    let email = req.email.trim();
    if email.is_empty() {
        return Err(text(StatusCode::BAD_REQUEST, "email is required"));
    }

    let stored = webauthn::has_active_credentials_for_email(&ctx.db, email)
        .await
        .map_err(map_webauthn_error)?;

    Ok((
        StatusCode::OK,
        Json(serde_json::json!({ "stored": stored })),
    )
        .into_response())
}

/// Starts a passkey ceremony by persisting a one-time challenge bound to
/// `(attempt_id, email, ceremony)` in PostgreSQL.
#[utoipa::path(
    post,
    operation_id = "passkey_challenge",
    path = "/login/passwordless/passkey/challenge",
    responses(
        (status = 200, body = String),
        (status = 400, body = String),
        (status = 401, body = String),
        (status = 500, body = String),
    )
)]
#[tracing::instrument(skip(ctx, caller, cookies, req), err(Debug))]
pub(in crate::api) async fn challenge(
    State(ctx): State<ApiContext>,
    caller: PasskeyCaller<AuthorizationService>,
    cookies: Cookies,
    extract::Json(req): extract::Json<ChallengeRequest>,
) -> Result<Response, Response> {
    let email = req.email.trim().to_ascii_lowercase();
    if email.is_empty() {
        return Err(text(StatusCode::BAD_REQUEST, "email is required"));
    }

    let reg_token = registration_session_token(&cookies);
    let held_session = match reg_token.as_deref() {
        Some(tok) => RegistrationSessionStore::global()
            .validate_async(tok)
            .await
            .map_err(map_webauthn_error)?
            .filter(|session| session.email == email),
        None => None,
    };

    let ceremony = if let Some(raw_ceremony) = req.ceremony.as_deref() {
        ChallengeCeremony::parse(raw_ceremony)
            .ok_or_else(|| text(StatusCode::BAD_REQUEST, "invalid ceremony"))?
    } else if let Some(session) = &held_session {
        session.required_ceremony
    } else if webauthn::has_active_credentials_for_email(&ctx.db, &email)
        .await
        .map_err(map_webauthn_error)?
    {
        ChallengeCeremony::Assert
    } else {
        ChallengeCeremony::Register
    };

    let attempt_id = if ceremony == ChallengeCeremony::Register {
        match authorize_passkey_registration_async(
            RegistrationSessionStore::global(),
            reg_token.as_deref(),
            caller.user.as_ref(),
            &email,
            req.attempt_id,
        )
        .await?
        {
            PasskeyRegistrationAuth::RegistrationSession { attempt_id } => attempt_id,
            PasskeyRegistrationAuth::AuthenticatedHumanSession { attempt_id } => {
                attempt_id.unwrap_or_else(Uuid::now_v7)
            }
        }
    } else if let Some(session) = &held_session {
        if let Some(requested_attempt) = req.attempt_id
            && !session.attempt_id.is_nil()
            && requested_attempt != session.attempt_id
        {
            return Err(text(
                StatusCode::BAD_REQUEST,
                "registration session mismatch",
            ));
        }
        if session.attempt_id.is_nil() {
            req.attempt_id.unwrap_or_else(Uuid::now_v7)
        } else {
            session.attempt_id
        }
    } else {
        req.attempt_id.unwrap_or_else(Uuid::now_v7)
    };

    let account_id = webauthn::resolve_account_id_for_email(&ctx.db, &email)
        .await
        .map_err(map_webauthn_error)?;

    let stored = webauthn::create_challenge(
        &ctx.db,
        attempt_id,
        account_id,
        &email,
        ceremony,
        Duration::seconds(CHALLENGE_TTL_SECONDS),
    )
    .await
    .map_err(map_webauthn_error)?;

    let allow_credentials = if ceremony == ChallengeCeremony::Assert {
        webauthn::list_active_credential_ids_for_email(&ctx.db, &email)
            .await
            .map_err(map_webauthn_error)?
    } else {
        Vec::new()
    };

    let config = WebAuthnConfig::from_env();
    Ok((
        StatusCode::OK,
        Json(serde_json::json!({
            "challenge": stored.challenge_b64,
            "attempt_id": stored.attempt_id,
            "ceremony": ceremony.as_str(),
            "rp_id": config.rp_id,
            "allow_credentials": allow_credentials,
        })),
    )
        .into_response())
}

// This endpoint also completes first registration for clients that do not
// submit a handle. Never redeem an invitation when adding a second Passkey.
async fn activate_pending_registration(
    conn: &mut sqlx::PgConnection,
    account_id: Uuid,
    email: &str,
    auth: &PasskeyRegistrationAuth,
) -> Result<(), Response> {
    if !matches!(auth, PasskeyRegistrationAuth::RegistrationSession { .. }) {
        return Err(text(
            StatusCode::UNAUTHORIZED,
            "registration session required",
        ));
    }
    let database_error = |err| map_activation_error(ActivationError::Database(err));
    let user = sqlx::query!(
        "SELECT r.id, r.username FROM accounts a
         JOIN account_user_links l ON l.account_id=a.id
         JOIN rox_user r ON r.id=l.rox_user_id
         WHERE a.id=$1 AND a.status='pending' AND lower(r.email)=$2
           AND EXISTS(SELECT FROM webauthn_credentials w WHERE w.account_id=a.id AND w.revoked_at IS NULL)
         ORDER BY l.is_primary DESC, l.created_at LIMIT 1 FOR UPDATE OF a,l,r",
        account_id, email,
    )
    .fetch_optional(&mut *conn)
    .await
    .map_err(database_error)?
    .ok_or_else(|| text(StatusCode::CONFLICT, "registration subject changed"))?;

    let claimed = if let Ok(handle) = MailboxHandle::parse_normalized(&user.username) {
        // A stored username can predate the admission policy. Let the claim gate
        // reconcile existing ownership. Activation writes before claiming, so
        // undo that attempt before falling back to registration without a handle.
        let protected = handle.reserved_for_claim();
        let input = CompleteRegistrationInput {
            account_id,
            handle: handle.into_string(),
            reservation_id: None,
            rox_user_id: Some(user.id),
        };
        if protected {
            let mut tx = sqlx::Connection::begin(&mut *conn)
                .await
                .map_err(database_error)?;
            match complete_registration_in_tx(&mut tx, &input).await {
                Ok(_) => {
                    tx.commit().await.map_err(database_error)?;
                    true
                }
                Err(ActivationError::Handle(HandleError::InvalidOrReserved)) => {
                    tx.rollback().await.map_err(database_error)?;
                    false
                }
                Err(error) => return Err(map_activation_error(error)),
            }
        } else {
            complete_registration_in_tx(conn, &input)
                .await
                .map_err(map_activation_error)?;
            true
        }
    } else {
        false
    };
    if !claimed {
        sqlx::query!(
            "UPDATE accounts SET status='active', activated_at=coalesce(activated_at,now()) WHERE id=$1",
            account_id,
        )
        .execute(&mut *conn)
        .await
        .map_err(database_error)?;
        sqlx::query!(
            "INSERT INTO public_profiles(owner_kind,owner_id) VALUES ('account',$1)
             ON CONFLICT (owner_kind,owner_id) DO NOTHING",
            account_id,
        )
        .execute(&mut *conn)
        .await
        .map_err(database_error)?;
        sqlx::query!(
            "INSERT INTO storage_accounts(owner_kind,owner_id,quota_bytes) VALUES ('account',$1,$2)
             ON CONFLICT (owner_kind,owner_id) DO NOTHING",
            account_id,
            PERSONAL_QUOTA_BYTES,
        )
        .execute(&mut *conn)
        .await
        .map_err(database_error)?;
    }
    sqlx::query!(
        "UPDATE rox_user SET signup_confirmed=TRUE WHERE id=$1 AND NOT signup_confirmed",
        user.id,
    )
    .execute(&mut *conn)
    .await
    .map_err(database_error)?;
    accept_invitation(conn, account_id, email)
        .await
        .map_err(database_error)
}

/// Verifies registration, stores the Passkey and completes any pending
/// activation in one transaction before issuing the held session cookies.
#[utoipa::path(
    post,
    operation_id = "passkey_register",
    path = "/login/passwordless/passkey",
    responses(
        (status = 200, body = String),
        (status = 400, body = String),
        (status = 401, body = String),
        (status = 403, body = String),
        (status = 404, body = String),
        (status = 500, body = String),
    )
)]
#[tracing::instrument(skip(ctx, caller, cookies, headers, req), err(Debug))]
pub(in crate::api) async fn register_passkey(
    State(ctx): State<ApiContext>,
    caller: PasskeyCaller<AuthorizationService>,
    cookies: Cookies,
    headers: HeaderMap,
    extract::Json(req): extract::Json<RegisterPasskeyRequest>,
) -> Result<Response, Response> {
    let email = req.email.trim().to_ascii_lowercase();
    if email.is_empty() {
        return Err(text(StatusCode::BAD_REQUEST, "email is required"));
    }
    note_signin(&ctx.db, "passkey_register", SIGNIN_ATTEMPT, None, None);

    let reg_token = registration_session_token(&cookies);
    let registration_auth = match authorize_passkey_registration_async(
        RegistrationSessionStore::global(),
        reg_token.as_deref(),
        caller.user.as_ref(),
        &email,
        req.attempt_id,
    )
    .await
    {
        Ok(registration_auth) => registration_auth,
        Err(response) => {
            let reason = match response.status() {
                StatusCode::BAD_REQUEST => "registration_session_mismatch",
                StatusCode::UNAUTHORIZED => "registration_session_expired",
                _ => "upstream_unavailable",
            };
            note_signin(
                &ctx.db,
                "passkey_register",
                SIGNIN_REFUSED,
                None,
                Some(reason),
            );
            return Err(response);
        }
    };

    let effective_attempt_id = match registration_auth {
        PasskeyRegistrationAuth::RegistrationSession { attempt_id } => Some(attempt_id),
        PasskeyRegistrationAuth::AuthenticatedHumanSession { attempt_id } => attempt_id,
    };

    let passkey_state = webauthn::get_account_passkey_state_for_email(&ctx.db, &email)
        .await
        .map_err(map_webauthn_error)?;
    if let Err(response) =
        ensure_account_status_allows_direct_passkey_register(passkey_state.status)
    {
        let reason = match passkey_state.status {
            Some(AccountStatus::Suspended) => "account_suspended",
            Some(AccountStatus::Closed) => "account_closed",
            _ => "account_inactive",
        };
        note_signin(
            &ctx.db,
            "passkey_register",
            SIGNIN_REFUSED,
            passkey_state.account_id,
            Some(reason),
        );
        return Err(response);
    }

    let challenge = match webauthn::consume_challenge(
        &ctx.db,
        effective_attempt_id,
        &email,
        ChallengeCeremony::Register,
    )
    .await
    {
        Ok(challenge) => challenge,
        Err(error) => {
            note_signin(
                &ctx.db,
                "passkey_register",
                SIGNIN_REFUSED,
                passkey_state.account_id,
                Some("challenge_expired"),
            );
            return Err(map_webauthn_error(error));
        }
    };

    let config = WebAuthnConfig::from_env();
    let verified = match webauthn::verify_registration(
        &config,
        &challenge.challenge_b64,
        &RegistrationInput {
            credential_id: Some(&req.credential_id),
            client_data_json: &req.client_data_json,
            attestation_object: &req.attestation_object,
        },
    ) {
        Ok(verified) => verified,
        Err(error) => {
            note_signin(
                &ctx.db,
                "passkey_register",
                SIGNIN_REFUSED,
                passkey_state.account_id,
                Some("verification_failed"),
            );
            return Err(map_webauthn_error(error));
        }
    };

    let account_id = match ensure_account_id_for_verified_email(&ctx, &email).await {
        Ok(Some(account_id)) => account_id,
        Ok(None) => {
            note_signin(
                &ctx.db,
                "passkey_register",
                SIGNIN_REFUSED,
                passkey_state.account_id,
                Some("account_not_found"),
            );
            return Err(text(StatusCode::NOT_FOUND, "account not found"));
        }
        Err(response) => return Err(response),
    };

    if challenge.account_id.is_some_and(|id| id != account_id) {
        note_signin(
            &ctx.db,
            "passkey_register",
            SIGNIN_REFUSED,
            Some(account_id),
            Some("subject_changed"),
        );
        return Err(text(StatusCode::CONFLICT, "registration subject changed"));
    }

    // Re-verify persisted status after resolve/ensure so suspended/closed accounts stay blocked.
    let refreshed_state = webauthn::get_account_passkey_state_for_email(&ctx.db, &email)
        .await
        .map_err(map_webauthn_error)?;
    if let Err(response) =
        ensure_account_status_allows_direct_passkey_register(refreshed_state.status)
    {
        let reason = match refreshed_state.status {
            Some(AccountStatus::Suspended) => "account_suspended",
            Some(AccountStatus::Closed) => "account_closed",
            _ => "account_inactive",
        };
        note_signin(
            &ctx.db,
            "passkey_register",
            SIGNIN_REFUSED,
            Some(account_id),
            Some(reason),
        );
        return Err(response);
    }

    let transports = req.transports.unwrap_or_default();
    let mut tx = ctx
        .db
        .begin()
        .await
        .map_err(|e| map_webauthn_error(WebAuthnError::Database(e.to_string())))?;

    webauthn::store_verified_credential_in_tx(
        &mut tx,
        account_id,
        &verified,
        &transports,
        req.label.as_deref(),
    )
    .await
    .map_err(map_webauthn_error)?;

    if refreshed_state.status == Some(AccountStatus::Pending) {
        activate_pending_registration(&mut tx, account_id, &email, &registration_auth).await?;
    }

    tx.commit()
        .await
        .map_err(|e| map_webauthn_error(WebAuthnError::Database(e.to_string())))?;

    let issued_access_token = upgrade_registration_session(
        &cookies,
        &email,
        challenge.attempt_id,
        ChallengeCeremony::Register,
    )
    .await?;
    let session_upgraded = issued_access_token.is_some();

    record_passkey_stepups(
        &ctx.db,
        &headers,
        issued_access_token.as_deref(),
        account_id,
    )
    .await?;

    // Confirmed stages only: a stored credential proves the passkey step, and
    // an upgraded session is an interactive login. Activation is recorded
    // exactly where it ran, never speculated.
    if session_upgraded {
        note_signin(
            &ctx.db,
            "passkey_register",
            SIGNIN_SUCCESS,
            Some(account_id),
            None,
        );
        let stage = |stage: &'static str| FunnelStageInput {
            event_id: Uuid::now_v7().to_string(),
            stage,
            account_id: Some(account_id),
            profile_id: None,
            occurred_at: chrono::Utc::now(),
            source: "passkey_register".to_owned(),
            properties: std::collections::BTreeMap::new(),
        };
        owner_reporting::capture_funnel_stage(&ctx.db, stage(STAGE_PASSKEY_REGISTERED));
        if refreshed_state.status == Some(AccountStatus::Pending) {
            owner_reporting::capture_funnel_stage(&ctx.db, stage(STAGE_ACTIVATED));
        }
    }

    Ok((
        StatusCode::OK,
        Json(serde_json::json!({
            "stored": true,
            "credential_id": verified.credential_id_b64,
            "session_upgraded": session_upgraded,
        })),
    )
        .into_response())
}

/// Cryptographically verifies a WebAuthn assertion (W3C §7.2) against the stored
/// COSE public key in PostgreSQL, updates `sign_count`, and upgrades any held
/// registration session into real session cookies.
#[utoipa::path(
    post,
    operation_id = "passkey_assert",
    path = "/login/passwordless/passkey/assert",
    responses(
        (status = 200, body = String),
        (status = 400, body = String),
        (status = 404, body = String),
        (status = 500, body = String),
    )
)]
#[tracing::instrument(skip(ctx, cookies, headers, req), err(Debug))]
pub(in crate::api) async fn assert_passkey(
    State(ctx): State<ApiContext>,
    cookies: Cookies,
    headers: HeaderMap,
    extract::Json(req): extract::Json<AssertPasskeyRequest>,
) -> Result<Response, Response> {
    let email = req.email.trim().to_ascii_lowercase();
    if email.is_empty() {
        return Err(text(StatusCode::BAD_REQUEST, "email is required"));
    }
    note_signin(&ctx.db, "passkey_assert", SIGNIN_ATTEMPT, None, None);

    let effective_attempt_id = if let Some(tok) = registration_session_token(&cookies) {
        let session = match RegistrationSessionStore::global()
            .validate_async(&tok)
            .await
        {
            Ok(Some(session)) => session,
            Ok(None) => {
                note_signin(
                    &ctx.db,
                    "passkey_assert",
                    SIGNIN_REFUSED,
                    None,
                    Some("registration_session_expired"),
                );
                return Err(text(
                    StatusCode::UNAUTHORIZED,
                    "registration session expired",
                ));
            }
            Err(error) => return Err(map_webauthn_error(error)),
        };
        if session.email != email || session.required_ceremony != ChallengeCeremony::Assert {
            note_signin(
                &ctx.db,
                "passkey_assert",
                SIGNIN_REFUSED,
                None,
                Some("registration_session_mismatch"),
            );
            return Err(text(
                StatusCode::BAD_REQUEST,
                "registration session mismatch",
            ));
        }
        if let Some(requested_attempt) = req.attempt_id
            && !session.attempt_id.is_nil()
            && requested_attempt != session.attempt_id
        {
            note_signin(
                &ctx.db,
                "passkey_assert",
                SIGNIN_REFUSED,
                None,
                Some("registration_session_mismatch"),
            );
            return Err(text(
                StatusCode::BAD_REQUEST,
                "registration session mismatch",
            ));
        }
        if session.attempt_id.is_nil() {
            req.attempt_id
        } else {
            Some(session.attempt_id)
        }
    } else {
        req.attempt_id
    };

    let challenge = match webauthn::consume_challenge(
        &ctx.db,
        effective_attempt_id,
        &email,
        ChallengeCeremony::Assert,
    )
    .await
    {
        Ok(challenge) => challenge,
        Err(error) => {
            note_signin(
                &ctx.db,
                "passkey_assert",
                SIGNIN_REFUSED,
                None,
                Some("challenge_expired"),
            );
            return Err(map_webauthn_error(error));
        }
    };

    let cred_id_bytes =
        webauthn::decode_b64_bytes(&req.credential_id).map_err(map_webauthn_error)?;
    let stored =
        match webauthn::find_active_credential_for_email_and_id(&ctx.db, &email, &cred_id_bytes)
            .await
        {
            Ok(Some(stored)) => stored,
            Ok(None) => {
                note_signin(
                    &ctx.db,
                    "passkey_assert",
                    SIGNIN_REFUSED,
                    None,
                    Some("credential_not_found"),
                );
                return Err(text(StatusCode::NOT_FOUND, "no passkey"));
            }
            Err(error) => return Err(map_webauthn_error(error)),
        };

    let config = WebAuthnConfig::from_env();
    let verified = match webauthn::verify_assertion(
        &config,
        &challenge.challenge_b64,
        &stored,
        &AssertionInput {
            credential_id: &req.credential_id,
            client_data_json: &req.client_data_json,
            authenticator_data: &req.authenticator_data,
            signature: &req.signature,
        },
    ) {
        Ok(verified) => verified,
        Err(error) => {
            note_signin(
                &ctx.db,
                "passkey_assert",
                SIGNIN_REFUSED,
                Some(stored.account_id),
                Some("verification_failed"),
            );
            return Err(map_webauthn_error(error));
        }
    };

    webauthn::update_credential_after_assertion(&ctx.db, stored.id, &verified)
        .await
        .map_err(map_webauthn_error)?;

    let issued_access_token = upgrade_registration_session(
        &cookies,
        &email,
        challenge.attempt_id,
        ChallengeCeremony::Assert,
    )
    .await?;
    let session_upgraded = issued_access_token.is_some();

    record_passkey_stepups(
        &ctx.db,
        &headers,
        issued_access_token.as_deref(),
        stored.account_id,
    )
    .await?;

    // Only a session upgrade is an interactive login; a bare assertion (for
    // example a step-up check) is not recorded as one.
    if session_upgraded {
        note_signin(
            &ctx.db,
            "passkey_assert",
            SIGNIN_SUCCESS,
            Some(stored.account_id),
            None,
        );
    }

    Ok((
        StatusCode::OK,
        Json(serde_json::json!({
            "ok": true,
            "session_upgraded": session_upgraded,
        })),
    )
        .into_response())
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use axum::{
        Router,
        body::{Body, to_bytes},
        http::{Request, header},
        routing::post,
    };
    use rootcause::Report;
    use rox_auth::credential::{USER_API_KEY_HEADER, access_token_cookie_name};
    use rox_authorization_core::models::{
        InternalIdentityClaims, RoxAuthorizationError, ValidatedCredential,
    };
    use shared_types::user::UserContext;
    use tower::ServiceExt;

    use super::*;

    /// Accepts the token `current` and refuses the rest, `expired` as expired.
    #[derive(Clone)]
    struct FakeSessions;

    impl RoxAuthorizationService for FakeSessions {
        async fn authorize(&self, jwt: &str) -> Result<UserContext, Report<RoxAuthorizationError>> {
            match jwt {
                "current" => Ok(UserContext {
                    user_id: "macro|person@example.com".to_owned(),
                    ..UserContext::default()
                }),
                "expired" => Err(Report::new(RoxAuthorizationError::CredentialsExpired)),
                _ => Err(Report::new(RoxAuthorizationError::InvalidCredentials)),
            }
        }

        async fn authorize_identity(
            &self,
            jwt: &str,
        ) -> Result<ValidatedCredential, Report<RoxAuthorizationError>> {
            self.authorize(jwt).await.map(ValidatedCredential::session)
        }

        async fn authorize_internal(
            &self,
            _: &str,
            _: InternalIdentityClaims,
        ) -> Result<Option<UserContext>, Report<RoxAuthorizationError>> {
            Err(Report::new(RoxAuthorizationError::InvalidCredentials))
        }
    }

    #[test]
    fn both_registration_steps_read_the_caller_through_passkey_caller() {
        let _: fn(
            State<ApiContext>,
            PasskeyCaller<AuthorizationService>,
            Cookies,
            extract::Json<ChallengeRequest>,
        ) -> _ = challenge;
        let _: fn(
            State<ApiContext>,
            PasskeyCaller<AuthorizationService>,
            Cookies,
            HeaderMap,
            extract::Json<RegisterPasskeyRequest>,
        ) -> _ = register_passkey;
    }

    /// The status a passkey step's caller check answers, and who it found.
    async fn passkey_caller(uri: &str, headers: &[(&str, String)]) -> (StatusCode, String) {
        async fn who(caller: PasskeyCaller<FakeSessions>) -> String {
            caller.user.map_or_else(
                || "nobody".to_owned(),
                |user| authenticated_human_email(&user).unwrap_or_default(),
            )
        }
        let app = Router::new()
            .route("/", post(who))
            .with_state(RoxAuthorizationState::new(Arc::new(FakeSessions)));
        let mut request = Request::post(uri);
        for (name, value) in headers {
            request = request.header(*name, value);
        }
        let response = app
            .oneshot(request.body(Body::empty()).expect("valid request"))
            .await
            .expect("infallible router");
        let status = response.status();
        let body = to_bytes(response.into_body(), 1024).await.expect("body");
        (status, String::from_utf8_lossy(&body).into_owned())
    }

    fn session_cookie(token: &str) -> (&'static str, String) {
        (
            header::COOKIE.as_str(),
            format!(
                "{}={token}; {ROX_REGISTRATION_SESSION_COOKIE}=in-progress",
                access_token_cookie_name()
            ),
        )
    }

    #[tokio::test]
    async fn a_refused_session_cookie_does_not_block_a_passkey_step() {
        for stale in ["old-signing-key", "expired"] {
            assert_eq!(
                passkey_caller("/", &[session_cookie(stale)]).await,
                (StatusCode::OK, "nobody".to_owned()),
                "cookie {stale}"
            );
        }
    }

    #[tokio::test]
    async fn a_current_session_cookie_still_names_the_caller() {
        assert_eq!(
            passkey_caller("/", &[session_cookie("current")]).await,
            (StatusCode::OK, "person@example.com".to_owned())
        );
        assert_eq!(
            passkey_caller("/", &[]).await,
            (StatusCode::OK, "nobody".to_owned())
        );
    }

    #[tokio::test]
    async fn refused_explicit_credentials_still_block_a_passkey_step() {
        let bearer = |token: &str| (header::AUTHORIZATION.as_str(), format!("Bearer {token}"));
        let cases = [
            ("/", vec![bearer("old-signing-key")]),
            (
                "/",
                vec![bearer("old-signing-key"), session_cookie("current")],
            ),
            ("/", vec![bearer("expired"), session_cookie("expired")]),
            ("/", vec![(USER_API_KEY_HEADER, "unknown".to_owned())]),
            (
                "/",
                vec![
                    (USER_API_KEY_HEADER, "unknown".to_owned()),
                    session_cookie("expired"),
                ],
            ),
            ("/?macro-api-token=old-signing-key", vec![]),
            ("/", vec![session_cookie("%FF")]),
            (
                "/",
                vec![(header::AUTHORIZATION.as_str(), "Basic eA==".to_owned())],
            ),
        ];
        for (uri, headers) in cases {
            assert_eq!(
                passkey_caller(uri, &headers).await.0,
                StatusCode::UNAUTHORIZED,
                "{uri} {headers:?}"
            );
        }
    }

    #[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
    async fn owner_directory_direct_passkey_registration_requires_verified_email_and_passkey(
        db: sqlx::PgPool,
    ) {
        direct_registration_without_handle(&db, "direct@example.org").await;
    }

    #[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
    async fn direct_passkey_registration_does_not_issue_a_protected_username(db: sqlx::PgPool) {
        direct_registration_without_handle(&db, "stats").await;
    }

    async fn direct_registration_without_handle(db: &sqlx::PgPool, username: &str) {
        let mut tx = db.begin().await.unwrap();
        let account = Uuid::now_v7();
        let subject = Uuid::now_v7();
        let email = "direct@example.org";
        let profile = format!("macro|{email}");
        sqlx::query!(
            "INSERT INTO owner_invitations(invitation_id,command_id,created_by,email,display_name,
                    plan_tier,ends_at,delivery_id,delivery_state,sent_at)
             VALUES ($1,$2,$3,$4,'Direct','premium',now()+interval '1 month',$2,'sent',now())",
            Uuid::now_v7(),
            Uuid::now_v7(),
            Uuid::now_v7(),
            email,
        )
        .execute(&mut *tx)
        .await
        .unwrap();
        sqlx::query!(
            "INSERT INTO accounts(id,status) VALUES ($1,'pending')",
            account
        )
        .execute(&mut *tx)
        .await
        .unwrap();
        sqlx::query!(
            "INSERT INTO rox_user(id,username,email,stripe_customer_id,signup_confirmed)
             VALUES ($1,$2,$3,'cus_direct',false)",
            subject,
            username,
            email,
        )
        .execute(&mut *tx)
        .await
        .unwrap();
        sqlx::query!(
            r#"INSERT INTO "User"(id,email,rox_user_id) VALUES ($1,$2,$3)"#,
            profile,
            email,
            subject,
        )
        .execute(&mut *tx)
        .await
        .unwrap();
        sqlx::query!(
            "INSERT INTO account_user_links(account_id,user_profile_id,rox_user_id,is_primary)
             VALUES ($1,$2,$3,true)",
            account,
            profile,
            subject,
        )
        .execute(&mut *tx)
        .await
        .unwrap();

        let session = PasskeyRegistrationAuth::RegistrationSession {
            attempt_id: Uuid::now_v7(),
        };
        assert!(
            activate_pending_registration(&mut tx, account, email, &session)
                .await
                .is_err()
        );
        sqlx::query!(
            "INSERT INTO webauthn_credentials(id,account_id,credential_id,public_key_cose,sign_count)
             VALUES ($1,$2,$3,$3,0)", Uuid::now_v7(), account, account.as_bytes().as_slice(),
        ).execute(&mut *tx).await.unwrap();
        let extra = PasskeyRegistrationAuth::AuthenticatedHumanSession { attempt_id: None };
        assert!(
            activate_pending_registration(&mut tx, account, email, &extra)
                .await
                .is_err()
        );
        assert_eq!(
            sqlx::query_scalar!("SELECT status FROM accounts WHERE id=$1", account)
                .fetch_one(&mut *tx)
                .await
                .unwrap(),
            "pending"
        );
        activate_pending_registration(&mut tx, account, email, &session)
            .await
            .unwrap();
        let row = sqlx::query!(
            r#"SELECT a.status, e.plan_tier AS "tier!", i.state
               FROM accounts a JOIN owner_invitations i ON i.account_id=a.id
               JOIN LATERAL owner_effective_entitlement(a.id, now()) e ON true
               WHERE a.id=$1"#,
            account
        )
        .fetch_one(&mut *tx)
        .await
        .unwrap();
        assert_eq!(row.status, "active");
        assert_eq!(row.state, "accepted");
        assert_eq!(row.tier, "premium");
        assert!(
            sqlx::query_scalar!(
                r#"SELECT NOT EXISTS(SELECT FROM handles WHERE account_id=$1)
                   AND EXISTS(SELECT FROM rox_user WHERE id=$2 AND mailbox_handle_claimed_at IS NULL)
                   AS "unclaimed!""#,
                account,
                subject,
            )
            .fetch_one(&mut *tx)
            .await
            .unwrap()
        );
    }

    #[test]
    fn assert_passkey_request_requires_authenticator_data_and_signature() {
        let missing_crypto = serde_json::json!({
            "email": "alice@example.com",
            "credential_id": "cred-1",
            "client_data_json": "e30"
        });
        assert!(serde_json::from_value::<AssertPasskeyRequest>(missing_crypto).is_err());

        let complete = serde_json::json!({
            "email": "alice@example.com",
            "credential_id": "cred-1",
            "client_data_json": "e30",
            "authenticator_data": "AAAA",
            "signature": "BBBB"
        });
        let parsed = serde_json::from_value::<AssertPasskeyRequest>(complete)
            .expect("complete assertion request must deserialize");
        assert_eq!(parsed.authenticator_data, "AAAA");
        assert_eq!(parsed.signature, "BBBB");
    }

    #[test]
    fn webauthn_error_maps_signature_and_replay_to_400() {
        assert_eq!(
            map_webauthn_error(WebAuthnError::InvalidSignature).status(),
            StatusCode::BAD_REQUEST
        );
        assert_eq!(
            map_webauthn_error(WebAuthnError::SignCountRegression {
                stored: 5,
                received: 5
            })
            .status(),
            StatusCode::BAD_REQUEST
        );
        assert_eq!(
            map_webauthn_error(WebAuthnError::ChallengeNotFoundOrExpired).status(),
            StatusCode::BAD_REQUEST
        );
        assert_eq!(
            map_webauthn_error(WebAuthnError::CannotRevokeLastCredential).status(),
            StatusCode::CONFLICT
        );
    }

    fn make_user_auth(
        email: &str,
        origin: rox_authorization_core::models::CredentialOrigin,
        agent_id: Option<bot_id::BotId>,
    ) -> RoxUserAuthentication {
        let user_id = format!("macro|{email}");
        RoxUserAuthentication {
            origin,
            agent_id,
            agent_via: None,
            routine_id: None,
            artifact_id: None,
            rox_user_id: rox_user_id::user_id::RoxUserIdStr::try_from(user_id.clone())
                .expect("valid user id"),
            user_context: shared_types::user::UserContext {
                user_id,
                fusion_user_id: format!("fa-{email}"),
                permissions: None,
                organization_id: None,
            },
        }
    }

    #[test]
    fn t03_unauthenticated_passkey_register_without_reg_session_is_rejected_401() {
        let store = RegistrationSessionStore::new();
        let forged_attempt = Uuid::now_v7();

        // 1. Neither `__Host-rox-reg-session` nor authenticated human session -> 401
        //    even when the client supplies an arbitrary `attempt_id`.
        let err = authorize_passkey_registration(
            &store,
            None,
            None,
            "victim@example.com",
            Some(forged_attempt),
        )
        .expect_err("unauthenticated passkey registration must be rejected");
        assert_eq!(err.status(), StatusCode::UNAUTHORIZED);

        // 2. Authenticated human session for a DIFFERENT email -> 401.
        let other_human = make_user_auth(
            "attacker@example.com",
            rox_authorization_core::models::CredentialOrigin::Session,
            None,
        );
        let err_wrong_owner = authorize_passkey_registration(
            &store,
            None,
            Some(&other_human),
            "victim@example.com",
            Some(forged_attempt),
        )
        .expect_err("foreign human session must be rejected");
        assert_eq!(err_wrong_owner.status(), StatusCode::UNAUTHORIZED);

        // 3. Non-human credential (API key or agent-attributed JWT) for the SAME email -> 401.
        let api_key_user = make_user_auth(
            "victim@example.com",
            rox_authorization_core::models::CredentialOrigin::UserApiKey,
            None,
        );
        let err_api_key = authorize_passkey_registration(
            &store,
            None,
            Some(&api_key_user),
            "victim@example.com",
            None,
        )
        .expect_err("API key must not register passkeys");
        assert_eq!(err_api_key.status(), StatusCode::UNAUTHORIZED);

        let agent_user = make_user_auth(
            "victim@example.com",
            rox_authorization_core::models::CredentialOrigin::Session,
            Some(bot_id::BotId::new_from_uuid(Uuid::now_v7())),
        );
        let err_agent = authorize_passkey_registration(
            &store,
            None,
            Some(&agent_user),
            "victim@example.com",
            None,
        )
        .expect_err("agent session must not register passkeys");
        assert_eq!(err_agent.status(), StatusCode::UNAUTHORIZED);

        // 4. Valid `__Host-rox-reg-session` cookie bound to same email & Register ceremony -> Ok.
        let (reg_token, attempt_id) = store.issue(
            Some(Uuid::now_v7()),
            "victim@example.com",
            ChallengeCeremony::Register,
            "held-access".to_owned(),
            "held-refresh".to_owned(),
        );
        let reg_ok = authorize_passkey_registration(
            &store,
            Some(&reg_token),
            None,
            "victim@example.com",
            Some(attempt_id),
        )
        .expect("valid registration session must be authorized");
        assert_eq!(
            reg_ok,
            PasskeyRegistrationAuth::RegistrationSession { attempt_id }
        );

        // Mismatched `attempt_id` with valid cookie -> 400.
        let err_mismatch = authorize_passkey_registration(
            &store,
            Some(&reg_token),
            None,
            "victim@example.com",
            Some(Uuid::now_v7()),
        )
        .expect_err("mismatched attempt_id must be rejected");
        assert_eq!(err_mismatch.status(), StatusCode::BAD_REQUEST);

        // 5. Authenticated human session for the SAME email (enrolling 2nd+ passkey) -> Ok.
        let owner_human = make_user_auth(
            "victim@example.com",
            rox_authorization_core::models::CredentialOrigin::Session,
            None,
        );
        let human_ok = authorize_passkey_registration(
            &store,
            None,
            Some(&owner_human),
            "victim@example.com",
            None,
        )
        .expect("authenticated owner human session must be allowed to add a 2nd+ passkey");
        assert_eq!(
            human_ok,
            PasskeyRegistrationAuth::AuthenticatedHumanSession { attempt_id: None }
        );

        // 6. Suspended/Closed accounts remain blocked, while Pending/Active/unlinked accounts are allowed.
        assert_eq!(
            ensure_account_status_allows_direct_passkey_register(Some(AccountStatus::Suspended))
                .expect_err("suspended account must be rejected")
                .status(),
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            ensure_account_status_allows_direct_passkey_register(Some(AccountStatus::Closed))
                .expect_err("closed account must be rejected")
                .status(),
            StatusCode::FORBIDDEN
        );
        assert!(
            ensure_account_status_allows_direct_passkey_register(Some(AccountStatus::Pending))
                .is_ok()
        );
        assert!(
            ensure_account_status_allows_direct_passkey_register(Some(AccountStatus::Active))
                .is_ok()
        );
        assert!(ensure_account_status_allows_direct_passkey_register(None).is_ok());
    }
}
