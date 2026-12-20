use axum::{
    Json,
    extract::{self, State},
    http::{HeaderMap, StatusCode, header::USER_AGENT},
    response::{IntoResponse, Response},
};
use maud::html;
use rox_middleware::tracking::ClientIp;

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

const OTP_EMAIL_FROM: &str = "Rox <welcome@rox.one>";

fn passwordless_return_url(email: &str) -> String {
    let mut url =
        url::Url::parse("https://app.rox.one/app/welcome").expect("static welcome URL is valid");
    url.query_pairs_mut()
        .append_pair("email", email)
        .append_pair("step", "verify");
    url.to_string()
}

fn render_passwordless_email_html(email: &str, code: &str) -> String {
    let return_url = passwordless_return_url(email);
    html! {
        (maud::DOCTYPE)
        html lang="ru" {
            head {
                meta charset="utf-8";
                meta name="viewport" content="width=device-width,initial-scale=1.0";
                title { "Ваш код для входа в Rox" }
            }
            body style="margin:0;padding:32px 16px;background-color:#e8eef6;font-family:-apple-system,BlinkMacSystemFont,'Inter','Segoe UI',Roboto,sans-serif;color:#232b35;-webkit-font-smoothing:antialiased;" {
                div style="display:none;max-height:0;overflow:hidden;opacity:0;mso-hide:all;" {
                    "Ваш одноразовый код для входа в Rox — действует 10 минут."
                }
                table role="presentation" cellpadding="0" cellspacing="0" border="0" width="100%" style="max-width:520px;margin:0 auto;" {
                    tr {
                        td style="background-color:#ffffff;border-radius:24px;padding:32px;border:1px solid #d5dde7;box-shadow:0 12px 32px -18px rgba(35,43,53,0.18);" {
                            table role="presentation" cellpadding="0" cellspacing="0" border="0" width="100%" style="margin:0 0 24px;" {
                                tr {
                                    td width="52" style="vertical-align:middle;" {
                                        img src="https://app.rox.one/rox-mark.png" width="52" height="52" alt="Rox" style="display:block;width:52px;height:52px;border-radius:14px;object-fit:cover;border:1px solid #e2e8f0;";
                                    }
                                    td style="padding-left:14px;vertical-align:middle;" {
                                        p style="margin:0;font-size:18px;font-weight:600;line-height:1.2;letter-spacing:-0.02em;color:#232b35;" { "Rox" }
                                        p style="margin:3px 0 0;font-size:12px;font-weight:400;line-height:1.3;color:#6c7784;" { "Единое пространство · AI-native" }
                                    }
                                }
                            }
                            h1 style="margin:0 0 12px;font-size:24px;font-weight:600;line-height:1.25;letter-spacing:-0.02em;color:#232b35;" {
                                "Добро пожаловать в Rox"
                            }
                            p style="margin:0 0 24px;font-size:15px;line-height:1.6;color:#4b5563;" {
                                "Привет! Рады видеть вас в Rox — едином рабочем пространстве для вас, агентов и команды. Введите этот 6-значный код на экране входа, чтобы продолжить:"
                            }
                            div style="margin:0 0 24px;padding:22px 24px;border-radius:16px;background-color:#f4f7fb;border:1px solid #d5dde7;text-align:center;" {
                                p style="margin:0 0 12px;font-size:11px;font-weight:600;letter-spacing:0.12em;text-transform:uppercase;color:#6c7784;user-select:none;-webkit-user-select:none;" {
                                    "Одноразовый код входа"
                                }
                                span style="display:inline-block;padding:12px 24px;border-radius:12px;background-color:#ffffff;border:1px solid #cbd5e1;font-family:ui-monospace,SFMono-Regular,Menlo,Monaco,Consolas,monospace;font-size:34px;font-weight:700;line-height:1.1;letter-spacing:0.26em;color:#232b35;user-select:all;-webkit-user-select:all;-moz-user-select:all;cursor:pointer;" { (code) }
                                p style="margin:14px 0 0;font-size:12px;line-height:1.4;color:#5a6573;user-select:none;-webkit-user-select:none;" {
                                    "Нажмите на код, чтобы быстро выделить и скопировать (⌘C / Ctrl+C)"
                                }
                            }
                            div style="margin:0 0 24px;text-align:center;" {
                                a href=(return_url) style="display:inline-block;padding:12px 24px;border-radius:9999px;background-color:#232b35;color:#ffffff;text-decoration:none;font-size:14px;font-weight:500;line-height:1.2;" {
                                    "Ввести код в Rox →"
                                }
                            }
                            p style="margin:0 0 20px;font-size:13px;line-height:1.55;color:#6c7784;" {
                                "Код действует 10 минут. Если вы не запрашивали вход в Rox, просто проигнорируйте это письмо — доступ к вашему аккаунту в безопасности."
                            }
                            div style="border-top:1px solid #e2e8f0;padding-top:16px;" {
                                p style="margin:0;font-size:12px;line-height:1.5;color:#6c7784;" {
                                    "Команда Rox · app.rox.one · welcome@rox.one"
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    .into_string()
}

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
    let subject = format!("Ваш код для входа в Rox: {}", code.as_str());
    let html = render_passwordless_email_html(&lowercase_email, code.as_str());

    ctx.ses_client
        .send_email(OTP_EMAIL_FROM, &lowercase_email, &subject, &html)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passwordless_email_uses_welcome_sender_and_russian_branded_template() {
        assert_eq!(OTP_EMAIL_FROM, "Rox <welcome@rox.one>");

        let html = render_passwordless_email_html("user@example.com", "919513");
        assert!(html.contains(r#"lang="ru""#));
        assert!(html.contains("Добро пожаловать в Rox"));
        assert!(html.contains("https://app.rox.one/rox-mark.png"));
        assert!(
            html.contains(
                "https://app.rox.one/app/welcome?email=user%40example.com&amp;step=verify"
            )
        );
        assert!(html.contains("Ввести код в Rox →"));
        assert!(html.contains("user-select:all"));
        assert!(html.contains(">919513<"));
        assert!(!html.contains("?code=919513"));
        assert!(!html.contains("/919513"));
    }
}
