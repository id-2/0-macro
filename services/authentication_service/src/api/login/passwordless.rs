use axum::{
    Json,
    extract::{self, State},
    http::{HeaderMap, StatusCode, header::USER_AGENT},
    response::{IntoResponse, Response},
};
use rox_middleware::tracking::ClientIp;
use maud::html;

use std::borrow::Cow;

use crate::{
    api::{
        context::ApiContext, signup_policy::signup_forbidden_response,
        webhooks::user::create_user_webhook::revert_unconfirmed_agent,
    },
    generate_password::generate_random_password,
    service::user::email_code_signup::email_code_signup_data,
    service::user::signup_meta::SignupClickIds,
};
use fusionauth::error::FusionAuthClientError;
use shared_types::authentication::login::{
    request::PasswordlessRequest,
    response::{PasswordlessStartedResponse, SsoRequiredResponse},
};

/// Initiates a passwordless login
#[utoipa::path(
        post,
        operation_id = "passwordless_login",
        path = "/login/passwordless",
        responses(
            (status = 200, body = PasswordlessStartedResponse),
            (status = 202, body = SsoRequiredResponse),
            (status = 400, body=String),
            (status = 403, body=String),
            (status = 500, body=String),
        )
    )]
#[tracing::instrument(skip(ctx, req, headers, ip_context), fields(email=%req.email, client_ip=%ip_context), err(Debug))]
pub async fn handler(
    State(ctx): State<ApiContext>,
    headers: HeaderMap,
    ip_context: ClientIp,
    extract::Json(req): extract::Json<PasswordlessRequest>,
) -> Result<Response, Response> {
    tracing::info!("passwordless_login_request");

    if !email_validator::is_valid_email(&req.email) {
        tracing::error!(email=%req.email, "invalid email");
        return Err((StatusCode::BAD_REQUEST, "invalid email").into_response());
    }

    let lowercase_email = req.email.to_lowercase();

    match ctx
        .auth_client
        .lookup_identity_provider(&lowercase_email)
        .await
    {
        Ok(None) => (), // There is no identity provider for the email, proceed with passwordless login
        Ok(Some(idp_id)) => {
            return Ok((StatusCode::ACCEPTED, Json(SsoRequiredResponse { idp_id })).into_response());
        }
        Err(e) => {
            tracing::error!(error=?e, "unable to lookup identity providers");
            return Err((
                StatusCode::INTERNAL_SERVER_ERROR,
                "unable to lookup identity providers",
            )
                .into_response());
        }
    };

    let blocked_email_without_alias = email_validator::remove_email_alias(&lowercase_email)
        .unwrap_or(Cow::Borrowed(lowercase_email.as_str()))
        .to_string();

    let blocked_email = rox_db_client::blocked_email::get_blocked_emails(
        &ctx.db,
        &[&lowercase_email, &blocked_email_without_alias],
    )
    .await
    .map_err(|e| {
        tracing::error!(error=?e, email=%lowercase_email, "unable to get blocked email");
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            "unable to get blocked email",
        )
            .into_response()
    })?;

    if !blocked_email.is_empty() {
        tracing::warn!(email=%lowercase_email, "email is blocked");
        return Err((StatusCode::FORBIDDEN, "unable to login").into_response());
    }

    // Check if a user with this email exists through FusionAuth.
    // We may have a user that has linked an email but they don't have a FusionAuth user to handle
    // sending the passwordless login.
    match ctx.auth_client.get_user_id_by_email(&lowercase_email).await {
        Ok(_) => {
            if !req.is_agent {
                revert_unconfirmed_agent(
                    &ctx,
                    &format!("macro|{lowercase_email}"),
                    &lowercase_email,
                )
                .await;
            }
        }
        Err(e) => match e {
            FusionAuthClientError::UserDoesNotExist => {
                tracing::trace!(email=%lowercase_email, "user does not exist, we need to create user");
                ctx.signup_policy
                        .authorize_public_email(&lowercase_email)
                        .map_err(|denial| {
                            tracing::warn!(error=?denial, "signup policy denied passwordless user creation");
                            signup_forbidden_response()
                        })?;

                let handle = req.handle.as_deref().ok_or_else(|| {
                    (StatusCode::BAD_REQUEST, "handle is required for signup").into_response()
                })?;
                let handle = rox_user_id::handle::MailboxHandle::parse(handle).map_err(|_| {
                    (StatusCode::BAD_REQUEST, "invalid or reserved handle").into_response()
                })?;
                if rox_db_client::rox_user::check_username_exists(&ctx.db, handle.as_str())
                    .await
                    .map_err(|error| {
                        tracing::error!(?error, "unable to check mailbox handle availability");
                        (
                            StatusCode::INTERNAL_SERVER_ERROR,
                            "unable to check handle availability",
                        )
                            .into_response()
                    })?
                {
                    return Err((StatusCode::CONFLICT, "handle is already taken").into_response());
                }

                let mut signup_data = email_code_signup_data(req.is_agent);
                SignupClickIds::from_parts(
                    header_text(&headers, "x-macro-fbp").as_deref(),
                    header_text(&headers, "x-macro-fbc").as_deref(),
                    header_text(&headers, USER_AGENT.as_str()).as_deref(),
                )
                .merge_into(&mut signup_data);

                let fusionauth_user_id = ctx
                    .auth_client
                    .create_user(
                        fusionauth::user::create::User {
                            email: (&lowercase_email).into(),
                            password: generate_random_password().into(),
                            username: Some(handle.into_string().into()),
                            data: Some(signup_data),
                        },
                        true,
                        ip_context.origin_ip(),
                    )
                    .await
                    .map_err(|e| {
                        tracing::error!(error=?e, email=%lowercase_email, "unable to create user");
                        (StatusCode::INTERNAL_SERVER_ERROR, "unable to create user").into_response()
                    })?;

                tracing::trace!(fusionauth_user_id, "created new fusionauth user");
            }
            _ => {
                tracing::error!(error=?e, email=%lowercase_email, "unable to get user id");
                return Err((StatusCode::INTERNAL_SERVER_ERROR).into_response());
            }
        },
    }

    // Generate code. The referral code rides in the code's state: an account
    // this request created is referred only once the code proves the address
    // (`GET /oauth/passwordless/{code}`).
    let code = ctx
        .auth_client
        .start_passwordless_login(
            &lowercase_email,
            &req.redirect_uri,
            req.referral_code.as_deref(),
        )
        .await
        .map_err(|e| {
            tracing::error!(error=?e, "unable to start passwordless login");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                "unable to perform passwordless login",
            )
                .into_response()
        })?;

    // Save the passwordless login code to the users email to tie the code to an account
    ctx.rox_cache_client
        .set_passwordless_login_code(&lowercase_email, &code)
        .await.map_err(|e| {
            tracing::error!(error=?e, email=%lowercase_email, "unable to set passwordless login code");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                "unable to set passwordless login code",
            )
                .into_response()
        })?;

    // Send the login code through the configured email transport (SES in
    // dev/prod, SMTP when configured) instead of FusionAuth's mailer.
    let subject = format!("Your Rox sign-in code: {}", code.as_str());
    let html = html! {
        (maud::DOCTYPE)
        html lang="en" {
            body style="margin:0;padding:32px 16px;background:#e8eef6;font-family:-apple-system,BlinkMacSystemFont,'Inter','Segoe UI',sans-serif;color:#232b35;" {
                div style="max-width:440px;margin:0 auto;background:#ffffff;border-radius:20px;padding:32px;border:1px solid #d5dde7;" {
                    p style="margin:0 0 8px;font-size:13px;color:#5a6573;" { "Rox" }
                    h1 style="margin:0 0 16px;font-size:22px;font-weight:500;color:#232b35;" { "Your sign-in code" }
                    p style="margin:0 0 20px;font-size:14px;line-height:1.5;color:#4b5563;" {
                        "Enter this code in Rox to continue signing in:"
                    }
                    div style="margin:0 0 20px;padding:18px 20px;border-radius:14px;background:#f4f7fb;border:1px solid #d5dde7;text-align:center;font-family:ui-monospace,SFMono-Regular,Menlo,monospace;font-size:28px;font-weight:600;letter-spacing:0.28em;color:#232b35;" {
                        (code.as_str())
                    }
                    p style="margin:0;font-size:12px;line-height:1.5;color:#6c7784;" {
                        "This code expires shortly. If you didn't request it, you can safely ignore this email."
                    }
                }
            }
        }
    }
    .into_string();

    ctx.ses_client
        .send_email(
            "Rox <no-reply@rox.one>",
            &lowercase_email,
            &subject,
            &html,
        )
        .await
        .map_err(|e| {
            tracing::error!(error=?e, email=%lowercase_email, "unable to send passwordless login");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                "unable to perform passwordless login",
            )
                .into_response()
        })?;

    // Hand the code back only when explicitly compiled for local/dev tooling
    // that needs to complete passwordless login without reading the email.
    let body = PasswordlessStartedResponse {
        code: cfg!(feature = "return_passwordless_code").then_some(code),
    };

    Ok((StatusCode::OK, Json(body)).into_response())
}

fn header_text(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get(name)
        .and_then(|value| value.to_str().ok())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}
