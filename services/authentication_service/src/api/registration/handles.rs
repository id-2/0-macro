use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use chrono::{DateTime, Utc};
use macro_auth::constant::ROX_REGISTRATION_SESSION_COOKIE;
use macro_db_client::user::handles::{HandleError, default_reservation_ttl, reserve_handle};
use macro_user_id::handle::MailboxHandle;
use rate_limit::domain::{
    models::{RateLimitConfig, RateLimitKey},
    ports::RateLimitService,
};
use tower_cookies::Cookies;
use uuid::Uuid;

use crate::{
    api::{context::ApiContext, middleware::rate_limit::RATE_LIMIT_ENABLED},
    service::webauthn::RegistrationSessionStore,
};

/// Maximum handle reservation attempts per key per minute.
const HANDLE_RESERVATIONS_PER_MINUTE: u64 = 20;

/// Fallback rate-limit subject used when neither proxy IP headers nor a valid
/// server-issued `__Host-rox-reg-session` cookie is present.
const ANONYMOUS_RATE_LIMIT_SUBJECT: &str = "anonymous";

/// Request payload for `POST /auth/registration/handles`.
#[derive(Debug, serde::Deserialize, utoipa::ToSchema)]
pub struct ReserveHandleRequest {
    /// Desired handle; trimmed and normalized to ASCII lowercase before validation.
    pub handle: String,
    /// Optional registration attempt identifier. Reusing the same `attempt_id`
    /// refreshes that attempt's hold without self-conflicting.
    #[serde(default)]
    pub attempt_id: Option<Uuid>,
}

/// Successful reservation response for `POST /auth/registration/handles`.
#[derive(Debug, serde::Serialize, utoipa::ToSchema)]
pub struct ReserveHandleResponse {
    /// Canonical lowercase handle.
    pub handle: String,
    /// First-party mailbox address (`<handle>@rox.one`).
    pub address: String,
    /// Public profile URL (`https://rox.one/<handle>`).
    pub profile_url: String,
    /// Reservation id tied to the registration attempt.
    pub reservation_id: Uuid,
    /// Timestamp when the 15-minute reservation expires.
    pub expires_at: DateTime<Utc>,
}

/// Machine-readable error response for handle reservation and claim endpoints.
///
/// Never exposes owner identities or external email addresses.
#[derive(Debug, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct HandleErrorResponse {
    /// Stable machine code (`handle_taken`, `handle_invalid_or_reserved`, etc.).
    pub code: String,
    /// Safe human-readable error message.
    pub message: String,
}

pub(in crate::api) fn handle_error_response(
    status: StatusCode,
    code: &'static str,
    message: impl Into<String>,
) -> Response {
    (
        status,
        Json(HandleErrorResponse {
            code: code.to_owned(),
            message: message.into(),
        }),
    )
        .into_response()
}

fn verified_reg_session_attempt_id(
    store: &RegistrationSessionStore,
    cookies: &Cookies,
) -> Option<Uuid> {
    let token = cookies
        .get(ROX_REGISTRATION_SESSION_COOKIE)
        .map(|c| c.value().to_owned())
        .filter(|v| !v.trim().is_empty())?;
    store.peek(&token).map(|session| session.attempt_id)
}

/// Derives a tamper-resistant rate-limit subject for handle reservations.
///
/// Uses the rightmost (ALB/proxy-appended) IP from `X-Forwarded-For` rather than the
/// client-spoofable leftmost entry, falling back to `X-Real-IP`, then a verified
/// server-side `__Host-rox-reg-session` attempt ID, and finally a stable constant
/// bucket (never a client-supplied or freshly generated `attempt_id`).
fn rate_limit_subject(headers: &HeaderMap, verified_reg_attempt_id: Option<Uuid>) -> String {
    if let Some(forwarded) = headers
        .get_all("x-forwarded-for")
        .iter()
        .rev()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.rsplit(','))
        .map(str::trim)
        .find(|value| !value.is_empty())
    {
        return forwarded.to_owned();
    }

    if let Some(real_ip) = headers
        .get("x-real-ip")
        .and_then(|value| value.to_str().ok())
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        return real_ip.to_owned();
    }

    if let Some(attempt_id) = verified_reg_attempt_id {
        return format!("reg-session:{attempt_id}");
    }

    ANONYMOUS_RATE_LIMIT_SUBJECT.to_owned()
}

async fn throttle_reservation(
    ctx: &ApiContext,
    headers: &HeaderMap,
    cookies: &Cookies,
) -> Result<(), Response> {
    if !RATE_LIMIT_ENABLED {
        return Ok(());
    }

    let verified_attempt_id =
        verified_reg_session_attempt_id(RegistrationSessionStore::global(), cookies);
    let subject = rate_limit_subject(headers, verified_attempt_id);
    let key = RateLimitKey::builder(&"registration-handle-reserve")
        .append(&subject)
        .finish();
    let config = RateLimitConfig::new(
        HANDLE_RESERVATIONS_PER_MINUTE,
        std::time::Duration::from_secs(60),
    );

    let result = ctx
        .rate_limit_service
        .check_rate_limit(key, config)
        .await
        .map_err(|error| {
            tracing::error!(?error, "unable to check handle reservation rate limit");
            handle_error_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                "handle_error",
                "unable to reserve handle",
            )
        })?;

    if result.is_err() {
        return Err(handle_error_response(
            StatusCode::TOO_MANY_REQUESTS,
            "handle_rate_limited",
            "too many handle reservation attempts; try again later",
        ));
    }

    Ok(())
}

/// Reserves a canonical lowercase Rox handle for 15 minutes during registration.
///
/// Conflicts return `409 Conflict` with `{ code: "handle_taken", message }`
/// without disclosing external emails or invalidating the caller's attempt.
#[utoipa::path(
    post,
    path = "/registration/handles",
    operation_id = "reserve_registration_handle",
    request_body = ReserveHandleRequest,
    responses(
        (status = 200, body = ReserveHandleResponse),
        (status = 400, body = HandleErrorResponse),
        (status = 409, body = HandleErrorResponse),
        (status = 429, body = HandleErrorResponse),
        (status = 500, body = HandleErrorResponse),
    )
)]
#[tracing::instrument(skip(ctx, headers, cookies, request))]
pub async fn handler(
    State(ctx): State<ApiContext>,
    headers: HeaderMap,
    cookies: Cookies,
    Json(request): Json<ReserveHandleRequest>,
) -> Result<Response, Response> {
    let reservation_id = request.attempt_id.unwrap_or_else(Uuid::now_v7);

    throttle_reservation(&ctx, &headers, &cookies).await?;

    let handle = MailboxHandle::parse_normalized(&request.handle).map_err(|_| {
        handle_error_response(
            StatusCode::BAD_REQUEST,
            "handle_invalid_or_reserved",
            "invalid or reserved handle",
        )
    })?;

    let reservation = reserve_handle(
        &ctx.db,
        handle.as_str(),
        reservation_id,
        default_reservation_ttl(),
    )
    .await
    .map_err(|error| match error {
        HandleError::InvalidOrReserved => handle_error_response(
            StatusCode::BAD_REQUEST,
            error.code(),
            "invalid or reserved handle",
        ),
        HandleError::AlreadyTaken => handle_error_response(
            StatusCode::CONFLICT,
            error.code(),
            "handle is already taken",
        ),
        HandleError::ReservationExpired => handle_error_response(
            StatusCode::CONFLICT,
            error.code(),
            "handle reservation has expired",
        ),
        HandleError::AlreadyHasActiveHandle => handle_error_response(
            StatusCode::CONFLICT,
            error.code(),
            "account already claimed a different handle",
        ),
        HandleError::HandleChangeDisabled => handle_error_response(
            StatusCode::CONFLICT,
            error.code(),
            "changing an active handle is disabled",
        ),
        HandleError::RateLimited => handle_error_response(
            StatusCode::TOO_MANY_REQUESTS,
            error.code(),
            "too many handle reservation attempts; try again later",
        ),
        HandleError::Database(db_error) => {
            tracing::error!(?db_error, "unable to reserve registration handle");
            handle_error_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                "handle_error",
                "unable to reserve handle",
            )
        }
    })?;

    Ok(Json(ReserveHandleResponse {
        address: handle.email_address(),
        profile_url: handle.profile_url(),
        handle: reservation.handle,
        reservation_id: reservation.reservation_id,
        expires_at: reservation.expires_at,
    })
    .into_response())
}

#[cfg(test)]
mod tests {
    use axum::http::HeaderValue;

    use super::*;

    #[test]
    fn rate_limit_subject_uses_rightmost_trusted_forwarded_ip() {
        let mut spoofed_1 = HeaderMap::new();
        spoofed_1.insert(
            "x-forwarded-for",
            HeaderValue::from_static("10.0.0.1, 172.16.0.5, 198.51.100.77"),
        );

        let mut spoofed_2 = HeaderMap::new();
        spoofed_2.insert(
            "x-forwarded-for",
            HeaderValue::from_static("203.0.113.9, 198.51.100.77"),
        );

        assert_eq!(rate_limit_subject(&spoofed_1, None), "198.51.100.77");
        assert_eq!(rate_limit_subject(&spoofed_2, None), "198.51.100.77");
    }

    #[test]
    fn rate_limit_subject_without_ip_headers_uses_verified_reg_session_or_stable_bucket() {
        let empty = HeaderMap::new();

        // Without a verified `__Host-rox-reg-session`, always falls back to a stable constant key.
        assert_eq!(
            rate_limit_subject(&empty, None),
            ANONYMOUS_RATE_LIMIT_SUBJECT
        );

        // With a verified `__Host-rox-reg-session`, binds to that server-issued attempt_id.
        let session_attempt = Uuid::now_v7();
        assert_eq!(
            rate_limit_subject(&empty, Some(session_attempt)),
            format!("reg-session:{session_attempt}")
        );
    }
}
