use axum::{
    Json,
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use chrono::Duration;
use rox_auth::constant::{ROX_REGISTRATION_SESSION_COOKIE, SessionCookieScope};
use rox_db_client::user::handles::HandleError;
use rox_user_id::handle::MailboxHandle;
use tower_cookies::Cookies;
use uuid::Uuid;

use crate::{
    api::{
        context::ApiContext,
        registration::handles::{HandleErrorResponse, handle_error_response},
        utils::{
            clear_legacy_domain_session_cookies, clear_registration_session_cookie,
            create_access_token_cookie, create_refresh_token_cookie,
        },
    },
    service::{
        activation::{ActivationError, CompleteRegistrationInput, complete_registration_in_tx},
        owner_directory::accept_invitation,
        webauthn::{
            self, AssertionInput, ChallengeCeremony, RegistrationInput, RegistrationSessionStore,
            WebAuthnConfig, WebAuthnError,
        },
    },
};

/// Default route returned once registration completes and session cookies are issued.
pub const REGISTRATION_COMPLETE_NEXT_ROUTE: &str = "/app";

/// Request payload for `POST /auth/registration/complete`.
///
/// Rejects unknown fields so clients can never inject `roles`, `plan_tier`, or
/// arbitrary `owner_id`: identity and plan tier are resolved exclusively from the
/// server-side `__Host-rox-reg-session` and database.
#[derive(Debug, serde::Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CompleteRegistrationRequest {
    /// Registration attempt UUID bound to `__Host-rox-reg-session` and the WebAuthn challenge.
    pub attempt_id: Uuid,
    /// Desired canonical Rox handle to claim atomically upon activation.
    pub handle: String,
    /// Optional reservation identifier returned by `POST /auth/registration/handles`.
    #[serde(default)]
    pub reservation_id: Option<Uuid>,
    /// Base64url-encoded WebAuthn credential identifier.
    pub credential_id: String,
    /// Base64url-encoded WebAuthn `clientDataJSON`.
    pub client_data_json: String,
    /// Base64url-encoded WebAuthn `attestationObject` (required for `register` ceremony).
    #[serde(default)]
    pub attestation_object: Option<String>,
    /// Base64url-encoded WebAuthn `authenticatorData` (required for `assert`/`recovery` ceremony).
    #[serde(default)]
    pub authenticator_data: Option<String>,
    /// Base64url-encoded WebAuthn assertion signature (required for `assert`/`recovery` ceremony).
    #[serde(default)]
    pub signature: Option<String>,
    /// Optional WebAuthn authenticator transports recorded on registration.
    #[serde(default)]
    pub transports: Option<Vec<String>>,
    /// Optional passkey label recorded on registration.
    #[serde(default)]
    pub label: Option<String>,
}

/// Successful response for `POST /auth/registration/complete`.
#[derive(Debug, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct CompleteRegistrationResponse {
    /// Immutable Rox account UUID.
    pub account_id: Uuid,
    /// Canonical lowercase handle claimed by the account.
    pub handle: String,
    /// First-party mailbox address (`<handle>@rox.one`).
    pub address: String,
    /// Target client route (`"/app"`).
    pub next_route: String,
}

fn registration_session_token(cookies: &Cookies) -> Option<String> {
    cookies
        .get(ROX_REGISTRATION_SESSION_COOKIE)
        .map(|c| c.value().to_owned())
        .filter(|v| !v.trim().is_empty())
}

fn map_webauthn_error(err: WebAuthnError) -> Response {
    match err {
        WebAuthnError::Database(_) => {
            tracing::error!(error = ?err, "registration complete webauthn storage error");
            handle_error_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                "webauthn_storage_error",
                "unable to verify passkey",
            )
        }
        WebAuthnError::RegistrationSessionNotFoundOrExpired => handle_error_response(
            StatusCode::UNAUTHORIZED,
            "registration_session_expired",
            "registration session expired",
        ),
        WebAuthnError::RegistrationSessionMismatch => handle_error_response(
            StatusCode::BAD_REQUEST,
            "registration_session_mismatch",
            "registration session does not match this request",
        ),
        WebAuthnError::CredentialNotFound => handle_error_response(
            StatusCode::NOT_FOUND,
            "credential_not_found",
            "no matching passkey found",
        ),
        WebAuthnError::AccountNotFound => handle_error_response(
            StatusCode::NOT_FOUND,
            "account_not_found",
            "account not found",
        ),
        WebAuthnError::DuplicateCredential => handle_error_response(
            StatusCode::CONFLICT,
            "credential_duplicate",
            "credential is already registered",
        ),
        WebAuthnError::CannotRevokeLastCredential => handle_error_response(
            StatusCode::CONFLICT,
            "cannot_revoke_last_credential",
            "cannot revoke last passkey",
        ),
        WebAuthnError::ChallengeNotFoundOrExpired => handle_error_response(
            StatusCode::BAD_REQUEST,
            "challenge_expired",
            "passkey challenge not found or expired",
        ),
        WebAuthnError::ChallengeMismatch
        | WebAuthnError::OriginMismatch { .. }
        | WebAuthnError::CrossOriginNotAllowed
        | WebAuthnError::RpIdHashMismatch
        | WebAuthnError::UserPresenceRequired
        | WebAuthnError::UserVerificationRequired
        | WebAuthnError::InvalidSignature
        | WebAuthnError::SignCountRegression { .. }
        | WebAuthnError::CredentialIdMismatch
        | WebAuthnError::UnsupportedAlgorithm
        | WebAuthnError::MalformedBase64
        | WebAuthnError::MalformedClientDataJson
        | WebAuthnError::MalformedCbor(_)
        | WebAuthnError::MalformedAttestationObject(_)
        | WebAuthnError::MalformedAuthenticatorData(_)
        | WebAuthnError::InvalidAuthenticatorFlags
        | WebAuthnError::MissingAttestedCredentialData
        | WebAuthnError::InvalidPublicKey(_)
        | WebAuthnError::UnexpectedClientDataType { .. } => handle_error_response(
            StatusCode::BAD_REQUEST,
            "invalid_webauthn_payload",
            "passkey verification failed",
        ),
    }
}

fn map_activation_error(err: ActivationError) -> Response {
    match err {
        ActivationError::AccountNotFound => {
            handle_error_response(StatusCode::NOT_FOUND, err.code(), "account not found")
        }
        ActivationError::AccountSuspended => {
            handle_error_response(StatusCode::FORBIDDEN, err.code(), "account is suspended")
        }
        ActivationError::AccountClosed => {
            handle_error_response(StatusCode::FORBIDDEN, err.code(), "account is closed")
        }
        ActivationError::Handle(HandleError::InvalidOrReserved) => handle_error_response(
            StatusCode::BAD_REQUEST,
            HandleError::InvalidOrReserved.code(),
            "invalid or reserved handle",
        ),
        ActivationError::Handle(HandleError::AlreadyTaken) => handle_error_response(
            StatusCode::CONFLICT,
            HandleError::AlreadyTaken.code(),
            "handle is already taken",
        ),
        ActivationError::Handle(HandleError::ReservationExpired) => handle_error_response(
            StatusCode::CONFLICT,
            HandleError::ReservationExpired.code(),
            "handle reservation has expired",
        ),
        ActivationError::Handle(HandleError::AlreadyHasActiveHandle) => handle_error_response(
            StatusCode::CONFLICT,
            HandleError::AlreadyHasActiveHandle.code(),
            "account already claimed a different handle",
        ),
        ActivationError::Handle(HandleError::HandleChangeDisabled) => handle_error_response(
            StatusCode::CONFLICT,
            HandleError::HandleChangeDisabled.code(),
            "changing an active handle is disabled",
        ),
        ActivationError::Handle(HandleError::RateLimited) => handle_error_response(
            StatusCode::TOO_MANY_REQUESTS,
            HandleError::RateLimited.code(),
            "too many handle requests",
        ),
        ActivationError::Handle(HandleError::Database(db_err)) => {
            tracing::error!(error = ?db_err, "handle database error during registration completion");
            handle_error_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                "activation_failed",
                "unable to complete registration",
            )
        }
        ActivationError::Provisioning(prov_err) => {
            tracing::error!(error = ?prov_err, "provisioning enqueue error during registration completion");
            handle_error_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                "activation_failed",
                "unable to complete registration",
            )
        }
        ActivationError::AccountState(state_err) => {
            tracing::error!(error = ?state_err, "account-state transition error during registration completion");
            handle_error_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                "activation_failed",
                "unable to complete registration",
            )
        }
        ActivationError::Database(db_err) => {
            tracing::error!(error = ?db_err, "database error during registration completion");
            handle_error_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                "activation_failed",
                "unable to complete registration",
            )
        }
        ActivationError::Serialization(ser_err) => {
            tracing::error!(error = ?ser_err, "outbox serialization error during registration completion");
            handle_error_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                "activation_failed",
                "unable to complete registration",
            )
        }
    }
}

/// Atomically verifies WebAuthn, activates the account, claims the handle, initializes
/// private profile + 1 TB personal quota + PII-free `account.activated.v1` outbox event +
/// idempotent provisioning operations in ONE PostgreSQL transaction, and only after commit
/// releases the held session cookies.
#[utoipa::path(
    post,
    path = "/registration/complete",
    operation_id = "complete_registration",
    request_body = CompleteRegistrationRequest,
    responses(
        (status = 200, body = CompleteRegistrationResponse),
        (status = 400, body = HandleErrorResponse),
        (status = 401, body = HandleErrorResponse),
        (status = 403, body = HandleErrorResponse),
        (status = 404, body = HandleErrorResponse),
        (status = 409, body = HandleErrorResponse),
        (status = 500, body = HandleErrorResponse),
    )
)]
#[tracing::instrument(skip(ctx, cookies, req), err(Debug))]
pub async fn handler(
    State(ctx): State<ApiContext>,
    cookies: Cookies,
    Json(req): Json<CompleteRegistrationRequest>,
) -> Result<Response, Response> {
    let reg_token = registration_session_token(&cookies).ok_or_else(|| {
        handle_error_response(
            StatusCode::UNAUTHORIZED,
            "registration_session_required",
            "registration session cookie is required",
        )
    })?;

    // Peek only across PostgreSQL/replicas: held tokens are never released until PostgreSQL commits activation.
    let session = RegistrationSessionStore::global()
        .peek_async(&reg_token)
        .await
        .map_err(map_webauthn_error)?
        .ok_or_else(|| {
            handle_error_response(
                StatusCode::UNAUTHORIZED,
                "registration_session_expired",
                "registration session expired",
            )
        })?;

    if req.attempt_id != session.attempt_id {
        return Err(handle_error_response(
            StatusCode::BAD_REQUEST,
            "registration_session_mismatch",
            "registration attempt does not match session",
        ));
    }

    // An existing owner can replay a pre-rollout claim. Both activation paths
    // check ownership in claim_handle_for_account_in_tx before committing.
    let handle = MailboxHandle::parse_normalized(&req.handle).map_err(|_| {
        handle_error_response(
            StatusCode::BAD_REQUEST,
            HandleError::InvalidOrReserved.code(),
            "invalid or reserved handle",
        )
    })?;

    let account_id = webauthn::resolve_or_ensure_account_id_for_email(&ctx.db, &session.email)
        .await
        .map_err(map_webauthn_error)?
        .ok_or_else(|| {
            handle_error_response(
                StatusCode::NOT_FOUND,
                "account_not_found",
                "account not found",
            )
        })?;

    if let Some(session_account_id) = session.account_id
        && session_account_id != account_id
    {
        return Err(handle_error_response(
            StatusCode::FORBIDDEN,
            "registration_session_mismatch",
            "registration session subject does not match account",
        ));
    }

    let config = WebAuthnConfig::from_env();

    let completed = match session.required_ceremony {
        ChallengeCeremony::Register => {
            let attestation_object = req.attestation_object.as_deref().ok_or_else(|| {
                handle_error_response(
                    StatusCode::BAD_REQUEST,
                    "missing_attestation_object",
                    "attestation_object is required for passkey registration",
                )
            })?;

            let challenge = webauthn::consume_challenge(
                &ctx.db,
                Some(session.attempt_id),
                &session.email,
                ChallengeCeremony::Register,
            )
            .await
            .map_err(map_webauthn_error)?;

            let verified = webauthn::verify_registration(
                &config,
                &challenge.challenge_b64,
                &RegistrationInput {
                    credential_id: Some(&req.credential_id),
                    client_data_json: &req.client_data_json,
                    attestation_object,
                },
            )
            .map_err(map_webauthn_error)?;

            let transports = req.transports.unwrap_or_default();
            let mut tx = ctx.db.begin().await.map_err(|e| {
                tracing::error!(error = ?e, "unable to start registration completion transaction");
                handle_error_response(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "activation_failed",
                    "unable to complete registration",
                )
            })?;

            webauthn::store_verified_credential_in_tx(
                &mut tx,
                account_id,
                &verified,
                &transports,
                req.label.as_deref(),
            )
            .await
            .map_err(map_webauthn_error)?;

            let completed = complete_registration_in_tx(
                &mut tx,
                &CompleteRegistrationInput {
                    account_id,
                    handle: handle.into_string(),
                    reservation_id: req.reservation_id,
                    rox_user_id: None,
                },
            )
            .await
            .map_err(map_activation_error)?;

            accept_invitation(&mut tx, account_id, &session.email)
                .await
                .map_err(|err| map_activation_error(ActivationError::Database(err)))?;

            tx.commit().await.map_err(|e| {
                tracing::error!(error = ?e, "unable to commit registration completion transaction");
                handle_error_response(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "activation_failed",
                    "unable to complete registration",
                )
            })?;

            completed
        }
        ChallengeCeremony::Assert | ChallengeCeremony::Recovery => {
            let (Some(authenticator_data), Some(signature)) =
                (req.authenticator_data.as_deref(), req.signature.as_deref())
            else {
                return Err(handle_error_response(
                    StatusCode::BAD_REQUEST,
                    "missing_assertion_payload",
                    "authenticator_data and signature are required for passkey assertion",
                ));
            };

            let challenge = webauthn::consume_challenge(
                &ctx.db,
                Some(session.attempt_id),
                &session.email,
                session.required_ceremony,
            )
            .await
            .map_err(map_webauthn_error)?;

            let cred_id_bytes =
                webauthn::decode_b64_bytes(&req.credential_id).map_err(map_webauthn_error)?;
            let stored = webauthn::find_active_credential_for_email_and_id(
                &ctx.db,
                &session.email,
                &cred_id_bytes,
            )
            .await
            .map_err(map_webauthn_error)?
            .ok_or_else(|| {
                handle_error_response(
                    StatusCode::NOT_FOUND,
                    "credential_not_found",
                    "no matching passkey found",
                )
            })?;

            if stored.account_id != account_id {
                return Err(handle_error_response(
                    StatusCode::FORBIDDEN,
                    "registration_session_mismatch",
                    "credential does not belong to registration session account",
                ));
            }

            let verified = webauthn::verify_assertion(
                &config,
                &challenge.challenge_b64,
                &stored,
                &AssertionInput {
                    credential_id: &req.credential_id,
                    client_data_json: &req.client_data_json,
                    authenticator_data,
                    signature,
                },
            )
            .map_err(map_webauthn_error)?;

            let mut tx = ctx.db.begin().await.map_err(|e| {
                tracing::error!(error = ?e, "unable to start registration completion transaction");
                handle_error_response(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "activation_failed",
                    "unable to complete registration",
                )
            })?;

            webauthn::update_credential_after_assertion_in_tx(&mut tx, stored.id, &verified)
                .await
                .map_err(map_webauthn_error)?;

            let completed = complete_registration_in_tx(
                &mut tx,
                &CompleteRegistrationInput {
                    account_id,
                    handle: handle.into_string(),
                    reservation_id: req.reservation_id,
                    rox_user_id: None,
                },
            )
            .await
            .map_err(map_activation_error)?;

            accept_invitation(&mut tx, account_id, &session.email)
                .await
                .map_err(|err| map_activation_error(ActivationError::Database(err)))?;

            tx.commit().await.map_err(|e| {
                tracing::error!(error = ?e, "unable to commit registration completion transaction");
                handle_error_response(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "activation_failed",
                    "unable to complete registration",
                )
            })?;

            completed
        }
    };

    // Only after the PostgreSQL transaction commits do we consume held tokens across replicas,
    // record session-bound step-up freshness, set working `__Host-rox-*` session cookies, and clear
    // `__Host-rox-reg-session`.
    let held = RegistrationSessionStore::global()
        .consume_async(
            &reg_token,
            &session.email,
            Some(session.attempt_id),
            session.required_ceremony,
        )
        .await
        .map_err(map_webauthn_error)?;

    if !held.access_token.trim().is_empty() {
        let stepup_fp = webauthn::session_stepup_fingerprint_for_token(&held.access_token);
        webauthn::record_session_stepup(
            &ctx.db,
            &stepup_fp,
            completed.account_id,
            Duration::seconds(webauthn::SESSION_STEPUP_TTL_SECONDS),
        )
        .await
        .map_err(map_webauthn_error)?;
    }

    cookies.add(create_access_token_cookie(&held.access_token));
    cookies.add(create_refresh_token_cookie(&held.refresh_token));
    if SessionCookieScope::from_env().is_host_only() {
        for cleared in clear_legacy_domain_session_cookies() {
            cookies.add(cleared);
        }
    }
    cookies.add(clear_registration_session_cookie());

    let user_profile_id = format!("macro|{}", session.email.trim().to_ascii_lowercase());
    ctx.spawn_provisioning_tick_for_owner(completed.account_id);
    ctx.spawn_post_activation_human_effects(&user_profile_id, &session.email);

    Ok((
        StatusCode::OK,
        Json(CompleteRegistrationResponse {
            account_id: completed.account_id,
            handle: completed.handle,
            address: completed.address,
            next_route: REGISTRATION_COMPLETE_NEXT_ROUTE.to_owned(),
        }),
    )
        .into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn complete_registration_request_rejects_client_injected_roles_plan_tier_or_owner_id() {
        let base = serde_json::json!({
            "attempt_id": Uuid::now_v7(),
            "handle": "alice",
            "credential_id": "cred-1",
            "client_data_json": "e30",
            "attestation_object": "o2NmbXRkbm9uZQ"
        });
        assert!(serde_json::from_value::<CompleteRegistrationRequest>(base.clone()).is_ok());

        for forbidden_field in ["roles", "plan_tier", "owner_id", "account_id"] {
            let mut tampered = base.clone();
            tampered
                .as_object_mut()
                .unwrap()
                .insert(forbidden_field.to_owned(), serde_json::json!("injected"));
            assert!(
                serde_json::from_value::<CompleteRegistrationRequest>(tampered).is_err(),
                "client must not be allowed to pass {forbidden_field}"
            );
        }
    }

    #[test]
    fn activation_errors_map_to_expected_http_statuses() {
        assert_eq!(
            map_activation_error(ActivationError::AccountSuspended).status(),
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            map_activation_error(ActivationError::AccountClosed).status(),
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            map_activation_error(ActivationError::Handle(HandleError::AlreadyTaken)).status(),
            StatusCode::CONFLICT
        );
        assert_eq!(
            map_activation_error(ActivationError::Handle(HandleError::ReservationExpired)).status(),
            StatusCode::CONFLICT
        );
    }
}
