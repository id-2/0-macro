use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Redirect, Response},
};
use cookie::Cookie;
use fusionauth::error::FusionAuthClientError;
use macro_auth::constant::SessionCookieScope;
use macro_db_client::user::account::AccountStatus;
use macro_env::Environment;
use model::response::{ErrorResponse, UserTokensResponse};
use std::collections::HashMap;
use tower_cookies::Cookies;
use uuid::Uuid;

use crate::{
    api::{
        context::ApiContext,
        utils::{
            append_signed_up_param_if_new_user, clear_legacy_domain_session_cookies_for,
            create_access_token_cookie, create_refresh_token_cookie,
            create_registration_session_cookie_for,
        },
    },
    outbound::email_code_signup::EmailCodeSignupEffects,
    service::{
        user::email_code_signup::{
            EmailCodeLogin, created_by_email_code, finish_email_code_signup,
        },
        webauthn::{self, AccountPasskeyState, ChallengeCeremony, RegistrationSessionStore},
    },
};

#[derive(serde::Deserialize)]
pub struct Params {
    pub code: String,
}

/// JSON payload returned when OTP verification succeeded, but passkey enrollment
/// or assertion is still required before issuing working access/refresh tokens.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PendingPasskeyResponse {
    pub pending_passkey: bool,
    pub passkey_mode: String,
    pub registration_session: bool,
    pub attempt_id: Uuid,
}

/// Decision made immediately after email OTP verification.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PostOtpSessionAction {
    /// Account is suspended or closed; reject login with `403 Forbidden`.
    RejectAccountInactive,
    /// Hold working tokens server-side and issue only `__Host-rox-reg-session`.
    PendingPasskey { ceremony: ChallengeCeremony },
    /// Account has no pending passkey gate; issue working session cookies/tokens.
    IssueWorkingSession,
}

/// Reads `ROX_REQUIRE_PASSKEY` to optionally enforce passkey enrollment for
/// legacy active accounts that do not yet have a passkey.
fn passkey_required_by_env() -> bool {
    std::env::var("ROX_REQUIRE_PASSKEY")
        .ok()
        .is_some_and(|v| v.trim().eq_ignore_ascii_case("true") || v.trim() == "1")
}

/// Pure policy decision for whether OTP completion must reject an inactive account,
/// stop at a short-lived registration session, or issue working credentials.
pub fn determine_post_otp_action(
    state: &AccountPasskeyState,
    is_email_code_signup: bool,
    require_passkey_flag: bool,
) -> PostOtpSessionAction {
    if matches!(
        state.status,
        Some(AccountStatus::Suspended | AccountStatus::Closed)
    ) {
        return PostOtpSessionAction::RejectAccountInactive;
    }

    if state.active_passkey_count > 0 {
        return PostOtpSessionAction::PendingPasskey {
            ceremony: ChallengeCeremony::Assert,
        };
    }

    if matches!(state.status, Some(AccountStatus::Pending))
        || is_email_code_signup
        || require_passkey_flag
    {
        return PostOtpSessionAction::PendingPasskey {
            ceremony: ChallengeCeremony::Register,
        };
    }

    PostOtpSessionAction::IssueWorkingSession
}

/// Whether post-OTP signup side effects (`finish_email_code_signup`: domain team
/// auto-join and referral rewards) may run immediately.
///
/// Only runs when issuing a working session — never when holding a registration
/// session before passkey completion or rejecting an inactive account.
pub fn should_finish_email_code_signup(action: PostOtpSessionAction) -> bool {
    matches!(action, PostOtpSessionAction::IssueWorkingSession)
}

/// Issues a 15-minute registration session in `store`, holding working tokens strictly
/// server-side and returning only the `__Host-rox-reg-session` cookie (plus legacy
/// domain cookie clearers when `scope == HostOnly`) and a token-free JSON response.
pub fn build_pending_passkey_stage(
    store: &RegistrationSessionStore,
    account_id: Option<Uuid>,
    email: &str,
    ceremony: ChallengeCeremony,
    access_token: String,
    refresh_token: String,
    env: Environment,
    scope: SessionCookieScope,
) -> (Vec<Cookie<'static>>, PendingPasskeyResponse) {
    let (reg_token, attempt_id) =
        store.issue(account_id, email, ceremony, access_token, refresh_token);

    build_pending_passkey_stage_parts(&reg_token, attempt_id, ceremony, env, scope)
}

async fn build_pending_passkey_stage_async(
    store: &RegistrationSessionStore,
    account_id: Option<Uuid>,
    email: &str,
    ceremony: ChallengeCeremony,
    access_token: String,
    refresh_token: String,
    env: Environment,
    scope: SessionCookieScope,
) -> Result<(Vec<Cookie<'static>>, PendingPasskeyResponse), Response> {
    let (reg_token, attempt_id) = store
        .issue_async(account_id, email, ceremony, access_token, refresh_token)
        .await
        .map_err(|e| {
            tracing::error!(error = ?e, "unable to persist registration session");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                "unable to create registration session",
            )
                .into_response()
        })?;

    Ok(build_pending_passkey_stage_parts(
        &reg_token, attempt_id, ceremony, env, scope,
    ))
}

fn build_pending_passkey_stage_parts(
    reg_token: &str,
    attempt_id: Uuid,
    ceremony: ChallengeCeremony,
    env: Environment,
    scope: SessionCookieScope,
) -> (Vec<Cookie<'static>>, PendingPasskeyResponse) {
    let mut cookies_to_set = Vec::new();
    cookies_to_set.push(create_registration_session_cookie_for(reg_token, env));
    if scope.is_host_only() {
        cookies_to_set.extend(clear_legacy_domain_session_cookies_for(env));
    }

    let passkey_mode = match ceremony {
        ChallengeCeremony::Assert => "assert",
        ChallengeCeremony::Register | ChallengeCeremony::Recovery => "enroll",
    };

    let body = PendingPasskeyResponse {
        pending_passkey: true,
        passkey_mode: passkey_mode.to_owned(),
        registration_session: true,
        attempt_id,
    };

    (cookies_to_set, body)
}

/// Handles oauth redirect
#[utoipa::path(
        get,
        path = "/oauth/passwordless/{code}",
        operation_id = "passwordless_callback",
        params(
            ("code" = String, Path, description = "Code"),
            ("email" = String, Query, description = "Email"),
        ),
        responses(
            (status = 200, body = UserTokensResponse),
            (status = 400, body=String),
            (status = 401, body=String),
            (status = 403, body=String),
            (status = 500, body=String),
        )
    )]
// The path holds the one-time login code and the query the email address;
// keep both out of the span.
#[tracing::instrument(skip_all)]
pub async fn handler(
    State(ctx): State<ApiContext>,
    cookies: Cookies,
    Path(Params { code }): Path<Params>,
    Query(params): Query<HashMap<String, String>>,
) -> Result<Response, Response> {
    let disable_redirect = if let Some(disable_redirect) = params.get("disable_redirect") {
        disable_redirect == "true"
    } else {
        false
    };

    // validate email matches code
    let raw_email = params
        .get("email")
        .ok_or((StatusCode::BAD_REQUEST, "email required").into_response())?;

    let email = urlencoding::decode(raw_email).map_err(|e| {
        tracing::error!(error=?e, "unable to decode email");
        (StatusCode::BAD_REQUEST, "unable to decode email").into_response()
    })?;

    let passwordless_code = ctx
        .macro_cache_client
        .get_passwordless_login_code(&email)
        .await
        .map_err(|e| {
            tracing::error!(error=?e, email=%email, "unable to get passwordless login code");
            (StatusCode::UNAUTHORIZED, "no passwordless login found").into_response()
        })?;

    if passwordless_code != code {
        return Err((StatusCode::UNAUTHORIZED, "invalid code").into_response());
    }

    let passwordless_response = ctx
        .auth_client
        .complete_passwordless_login(&code)
        .await
        .map_err(|e| {
            tracing::error!(error=?e, "complete_passwordless_login: unable to complete passwordless login");
            match e {
                FusionAuthClientError::IncorrectCode => (
                    StatusCode::UNAUTHORIZED,
                    Json(ErrorResponse {
                        message: "invalid code".into(),
                    }),
                )
                    .into_response(),
                _ => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
            }
        })?;

    let normalized_email = passwordless_response.user.email.to_lowercase();

    // Ensure that the user email matches what email we associated with the code
    // Only perform this check if the email param was not provided
    if !params.contains_key("email") {
        tracing::trace!("no email param provided, performing additional verification");
        let passwordless_code = ctx
            .macro_cache_client
            .get_passwordless_login_code(&normalized_email)
            .await
            .map_err(|e| {
                tracing::error!(error=?e, email=%passwordless_response.user.email, "unable to get passwordless login code");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "unable to get passwordless login code",
                )
                    .into_response()
            })?;

        if code != passwordless_code {
            tracing::error!("passwordless code does not match");
            return Err((StatusCode::UNAUTHORIZED, "invalid code").into_response());
        }
    }

    // Fail closed if passkey/account state cannot be queried.
    let passkey_state = webauthn::get_account_passkey_state_for_email(&ctx.db, &normalized_email)
        .await
        .map_err(|e| {
            tracing::error!(error=?e, "unable to read account passkey state");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                "unable to verify passkey state",
            )
                .into_response()
        })?;

    let is_email_signup = created_by_email_code(passwordless_response.user.data.as_ref());
    let action =
        determine_post_otp_action(&passkey_state, is_email_signup, passkey_required_by_env());
    let scope = SessionCookieScope::from_env();

    match action {
        PostOtpSessionAction::RejectAccountInactive => {
            return Err((
                StatusCode::FORBIDDEN,
                Json(ErrorResponse {
                    message: "account is inactive".into(),
                }),
            )
                .into_response());
        }
        PostOtpSessionAction::PendingPasskey { ceremony } => {
            // Remove passwordless rate limits once OTP succeeded, without running
            // post-signup business effects (`finish_email_code_signup`) before passkey
            // completion / transactional activation.
            tokio::spawn({
                let macro_cache_client = ctx.macro_cache_client.clone();
                let email = passwordless_response.user.email.clone();
                async move {
                    let _ = macro_cache_client
                        .delete_passwordless_rate_limit(&email)
                        .await
                        .inspect_err(|e| {
                            tracing::error!(error=?e, "unable to delete passwordless rate limit");
                        });

                    let _ = macro_cache_client
                        .delete_passwordless_daily_rate_limit(&email)
                        .await
                        .inspect_err(|e| {
                            tracing::error!(error=?e, "unable to delete passwordless daily rate limit");
                        });

                    let _ = macro_cache_client
                        .delete_code_rate_limit(&email)
                        .await
                        .inspect_err(|e| {
                            tracing::error!(error=?e, "unable to delete login code rate limit");
                        });

                    let _ = macro_cache_client
                        .delete_daily_code_rate_limit(&email)
                        .await
                        .inspect_err(|e| {
                            tracing::error!(error=?e, "unable to delete login code daily rate limit");
                        });
                }
            });

            let (stage_cookies, body) = build_pending_passkey_stage_async(
                RegistrationSessionStore::global(),
                passkey_state.account_id,
                &normalized_email,
                ceremony,
                passwordless_response.token,
                passwordless_response.refresh_token,
                ctx.environment,
                scope,
            )
            .await?;
            for cookie in stage_cookies {
                cookies.add(cookie);
            }

            if disable_redirect {
                return Ok((StatusCode::OK, Json(body)).into_response());
            }

            let mut redirect_uri = passwordless_response.state.redirect_uri.clone();
            if let Ok(mut url) = url::Url::parse(&redirect_uri) {
                url.query_pairs_mut()
                    .append_pair("pending_passkey", "true")
                    .append_pair("passkey_mode", &body.passkey_mode);
                redirect_uri = url.to_string();
            }
            return Ok(Redirect::to(&redirect_uri).into_response());
        }
        PostOtpSessionAction::IssueWorkingSession => {
            // Only issue post-OTP signup business effects (domain team auto-join,
            // referrals) when we are actually issuing a working session.
            if should_finish_email_code_signup(action) {
                finish_email_code_signup(
                    &EmailCodeSignupEffects {
                        pool: &ctx.db,
                        teams: &*ctx.teams_service,
                        referrals: &*ctx.referral_service,
                    },
                    EmailCodeLogin {
                        fusionauth_user_id: &passwordless_response.user.id,
                        email: &normalized_email,
                        user_data: passwordless_response.user.data.as_ref(),
                        referral_code: passwordless_response.state.referral_code.as_deref(),
                    },
                )
                .await;
            }

            // remove the users passwordless login rate limits
            tokio::spawn({
                let macro_cache_client = ctx.macro_cache_client.clone();
                let email = passwordless_response.user.email.clone();
                async move {
                    let _ = macro_cache_client
                        .delete_passwordless_rate_limit(&email)
                        .await
                        .inspect_err(|e| {
                            tracing::error!(error=?e, "unable to delete passwordless rate limit");
                        });

                    let _ = macro_cache_client
                        .delete_passwordless_daily_rate_limit(&email)
                        .await
                        .inspect_err(|e| {
                            tracing::error!(error=?e, "unable to delete passwordless daily rate limit");
                        });

                    let _ = macro_cache_client
                        .delete_code_rate_limit(&email)
                        .await
                        .inspect_err(|e| {
                            tracing::error!(error=?e, "unable to delete login code rate limit");
                        });

                    let _ = macro_cache_client
                        .delete_daily_code_rate_limit(&email)
                        .await
                        .inspect_err(|e| {
                            tracing::error!(error=?e, "unable to delete login code daily rate limit");
                        });
                }
            });
        }
    }

    cookies.add(create_access_token_cookie(&passwordless_response.token));
    cookies.add(create_refresh_token_cookie(
        &passwordless_response.refresh_token,
    ));
    if scope.is_host_only() {
        for cleared in clear_legacy_domain_session_cookies_for(ctx.environment) {
            cookies.add(cleared);
        }
    }

    if disable_redirect {
        return Ok((
            StatusCode::OK,
            Json(UserTokensResponse {
                access_token: passwordless_response.token,
                refresh_token: passwordless_response.refresh_token,
            }),
        )
            .into_response());
    }

    let mut redirect_uri = passwordless_response.state.redirect_uri.clone();
    match url::Url::parse(&redirect_uri) {
        Ok(mut url) => {
            append_signed_up_param_if_new_user(
                &ctx.macro_cache_client,
                &normalized_email,
                &mut url,
            )
            .await;
            redirect_uri = url.to_string();
        }
        Err(e) => {
            tracing::error!(error=?e, "unable to parse redirect uri for signup attribution");
        }
    }

    Ok(Redirect::to(&redirect_uri).into_response())
}

#[cfg(test)]
mod tests {
    use super::*;
    use macro_auth::constant::{
        MACRO_ACCESS_TOKEN_COOKIE, MACRO_REFRESH_TOKEN_COOKIE, ROX_HOST_ACCESS_TOKEN_COOKIE,
        ROX_HOST_REFRESH_TOKEN_COOKIE, ROX_REGISTRATION_SESSION_COOKIE,
    };

    #[test]
    fn t03_otp_for_pending_account_never_issues_working_cookies_or_tokens() {
        let account_id = Uuid::now_v7();
        let pending_state = AccountPasskeyState {
            account_id: Some(account_id),
            status: Some(AccountStatus::Pending),
            active_passkey_count: 0,
        };

        assert_eq!(
            determine_post_otp_action(&pending_state, true, false),
            PostOtpSessionAction::PendingPasskey {
                ceremony: ChallengeCeremony::Register,
            }
        );

        let store = RegistrationSessionStore::new();
        let (cookies, body) = build_pending_passkey_stage(
            &store,
            Some(account_id),
            "newuser@example.com",
            ChallengeCeremony::Register,
            "secret-access-jwt".to_string(),
            "secret-refresh-jwt".to_string(),
            Environment::Production,
            SessionCookieScope::HostOnly,
        );

        // Must emit `__Host-rox-reg-session` (15m, Secure, HttpOnly, Path=/, no Domain)
        // and MUST NOT emit any working access or refresh token cookie.
        let reg_cookie = cookies
            .iter()
            .find(|c| c.name() == ROX_REGISTRATION_SESSION_COOKIE)
            .expect("registration session cookie must be set");
        assert_eq!(reg_cookie.domain(), None);
        assert_eq!(reg_cookie.secure(), Some(true));
        assert_eq!(reg_cookie.http_only(), Some(true));
        assert_eq!(reg_cookie.path(), Some("/"));
        assert_eq!(reg_cookie.max_age(), Some(time::Duration::minutes(15)));

        assert!(
            cookies
                .iter()
                .all(|c| c.name() != ROX_HOST_ACCESS_TOKEN_COOKIE
                    && c.name() != ROX_HOST_REFRESH_TOKEN_COOKIE),
            "working host-only access/refresh cookies must NOT be issued before passkey"
        );
        // Any legacy domain cookie entries are strictly Max-Age=0 clearing cookies with empty value.
        for c in cookies.iter().filter(|c| {
            c.name() == MACRO_ACCESS_TOKEN_COOKIE || c.name() == MACRO_REFRESH_TOKEN_COOKIE
        }) {
            assert_eq!(c.value(), "");
            assert_eq!(c.max_age(), Some(time::Duration::ZERO));
        }

        // Response body must advertise pending_passkey and MUST NOT contain access/refresh tokens.
        assert!(body.pending_passkey);
        assert!(body.registration_session);
        assert_eq!(body.passkey_mode, "enroll");
        let serialized = serde_json::to_value(&body).expect("serialize response");
        assert!(serialized.get("access_token").is_none());
        assert!(serialized.get("refresh_token").is_none());

        // Held tokens stay safely in server custody until passkey registration completes.
        let held = store
            .consume(
                reg_cookie.value(),
                "newuser@example.com",
                Some(body.attempt_id),
                ChallengeCeremony::Register,
            )
            .expect("held session must be redeemable after passkey");
        assert_eq!(held.access_token, "secret-access-jwt");
        assert_eq!(held.refresh_token, "secret-refresh-jwt");
    }

    #[test]
    fn t03_account_with_passkey_requires_assertion_and_legacy_active_without_flag_proceeds() {
        let with_passkey = AccountPasskeyState {
            account_id: Some(Uuid::now_v7()),
            status: Some(AccountStatus::Active),
            active_passkey_count: 1,
        };
        assert_eq!(
            determine_post_otp_action(&with_passkey, false, false),
            PostOtpSessionAction::PendingPasskey {
                ceremony: ChallengeCeremony::Assert,
            }
        );

        let legacy_active_no_passkey = AccountPasskeyState {
            account_id: Some(Uuid::now_v7()),
            status: Some(AccountStatus::Active),
            active_passkey_count: 0,
        };
        assert_eq!(
            determine_post_otp_action(&legacy_active_no_passkey, false, false),
            PostOtpSessionAction::IssueWorkingSession
        );
        assert_eq!(
            determine_post_otp_action(&legacy_active_no_passkey, false, true),
            PostOtpSessionAction::PendingPasskey {
                ceremony: ChallengeCeremony::Register,
            }
        );
    }

    #[test]
    fn suspended_and_closed_accounts_reject_inactive_before_passkey_checks() {
        for status in [AccountStatus::Suspended, AccountStatus::Closed] {
            for active_passkey_count in [0, 1, 3] {
                for is_email_code_signup in [false, true] {
                    for require_passkey_flag in [false, true] {
                        let state = AccountPasskeyState {
                            account_id: Some(Uuid::now_v7()),
                            status: Some(status),
                            active_passkey_count,
                        };
                        let action = determine_post_otp_action(
                            &state,
                            is_email_code_signup,
                            require_passkey_flag,
                        );
                        assert_eq!(
                            action,
                            PostOtpSessionAction::RejectAccountInactive,
                            "status={status:?} passkeys={active_passkey_count} must reject inactive"
                        );
                        assert!(!should_finish_email_code_signup(action));
                    }
                }
            }
        }
    }

    #[test]
    fn finish_email_code_signup_is_skipped_when_holding_registration_session() {
        let pending_register = PostOtpSessionAction::PendingPasskey {
            ceremony: ChallengeCeremony::Register,
        };
        let pending_assert = PostOtpSessionAction::PendingPasskey {
            ceremony: ChallengeCeremony::Assert,
        };

        assert!(!should_finish_email_code_signup(pending_register));
        assert!(!should_finish_email_code_signup(pending_assert));
        assert!(!should_finish_email_code_signup(
            PostOtpSessionAction::RejectAccountInactive
        ));
        assert!(should_finish_email_code_signup(
            PostOtpSessionAction::IssueWorkingSession
        ));
    }
}
