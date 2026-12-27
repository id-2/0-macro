#[cfg(test)]
mod test;

use analytics_client::MetaActionSource;
use std::{collections::HashSet, future::Future, time::Duration};

use crate::service::default_bot::give_default_bot;
use crate::service::signup_policy::SignupPolicy;
use anyhow::Context;
use axum::{
    extract::{self, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use rand::RngExt;
use {
    rox_authorization_inbound::InternalOnly, rox_authorization_inbound::RoxAuthorizationExtractor,
};

use crate::outbound::signup_recovery::{AgentInviteLookup, SignupRecoveryAdapter};
use crate::service::user::agent_signup::AGENT_SIGNUP_DATA_KEY;
use crate::service::user::create_user::create_user;
use crate::service::user::email_code_signup::created_by_email_code;
use crate::service::user::signup_meta::{
    SignupClickIds, registration_user_data, sends_complete_registration, signup_event_id,
};
use crate::service::user::signup_recovery::{
    ExistingAccountResolution, IncomingSignup, SignupRecoveryError, resolve_existing_signup_account,
};
use crate::service::user::support_channel_welcome::{
    AuthorizedSupportChannelMessages, post_support_channel_welcome,
};
use crate::{
    api::{
        context::{ApiContext, AuthorizationService},
        signup_policy::signup_forbidden_response,
    },
    rate_limit_config::RATE_LIMIT_CONFIG,
};
use channels_core::{
    models::{CreateChannelRequest, CreateChannelType},
    ports::ChannelService,
};
use entity_kind::EntityType;
use favorites_core::ports::FavoritesService;
use fusionauth::error::FusionAuthClientError;
use rox_user_id::{
    email::{Email, ReadEmailParts},
    user_id::RoxUserIdStr,
};
use shared_types::authentication::webhooks::{
    FusionAuthUserWebhook, User as FusionAuthWebhookUser,
};
use teams_core::team_repo::TeamService;
use tracing::Instrument;
use upstream_error::UpstreamError;

/// Rox team members added to every new user's support channel.
/// Includes an agent teammate (`agents.macro.invalid`) so it can follow
/// those threads; existing channels are unchanged.
pub(crate) const ROX_SUPPORT_EMAILS: [&str; 16] = [
    "jacob@rox.one",
    "julia@rox.one",
    "teo@rox.one",
    "valentina@rox.one",
    "chaitanya@rox.one",
    "austin@rox.one",
    "eric.hayes@rox.one",
    "gab@rox.one",
    "hutch@rox.one",
    "jackson@rox.one",
    "peter@rox.one",
    "rahul@rox.one",
    "sean@rox.one",
    "timmy-90eedb@agents.macro.invalid",
    "wolf@rox.one",
    "zhamilya@rox.one",
];

pub(crate) fn support_channel_name<T: AsRef<str>>(email: &Email<T>) -> String {
    format!("Rox Support x {}", email.local_part())
}

/// Name the identity provider gave us, as (first, last).
///
/// Google SSO fills firstName/lastName via the IdP reconcile lambda; fall back to
/// splitting fullName at the first space for providers that only send a display
/// name. Passwordless signups have none of these and yield (None, None).
fn identity_provider_name(user: &FusionAuthWebhookUser) -> (Option<String>, Option<String>) {
    fn trimmed(value: &Option<String>) -> Option<String> {
        value
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string)
    }

    let first_name = trimmed(&user.first_name);
    let last_name = trimmed(&user.last_name);
    if first_name.is_some() || last_name.is_some() {
        return (first_name, last_name);
    }

    match trimmed(&user.full_name) {
        Some(full_name) => match full_name.split_once(' ') {
            Some((first, last)) => (
                Some(first.to_string()),
                Some(last.trim().to_string()).filter(|last| !last.is_empty()),
            ),
            None => (Some(full_name), None),
        },
        None => (None, None),
    }
}

/// Whether the signup request asked for an agent. Only `/login/passwordless`
/// writes this metadata.
fn signup_requested_agent(user: &FusionAuthWebhookUser) -> bool {
    user.data
        .as_ref()
        .and_then(|data| data.get(AGENT_SIGNUP_DATA_KEY))
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false)
}

/// Whether post-signup business effects (domain team auto-join, starter documents,
/// support channel, Loops marketing sequence, experiments, and referral rewards)
/// may run inside the FusionAuth `user.create` webhook.
///
/// Unactivated (`pending`) accounts must wait for transactional activation
/// (`account.activated.v1`) so abandoning registration never triggers external
/// side effects; agent accounts and unverified email-code signups are also excluded.
pub(crate) fn should_run_post_signup_effects(
    account_is_active: bool,
    is_agent: bool,
    email_code_signup: bool,
) -> bool {
    account_is_active && !is_agent && !email_code_signup
}

/// Checks whether the profile is linked to an `accounts` row with `status = 'active'`.
///
/// Returns `false` (fail-closed) for `pending`, `suspended`, `closed`, or unlinked rows.
pub(crate) async fn is_account_active_for_profile(
    db: &sqlx::Pool<sqlx::Postgres>,
    user_profile_id: &str,
) -> anyhow::Result<bool> {
    let active = sqlx::query_scalar::<_, bool>(
        r#"
        SELECT EXISTS (
            SELECT 1
            FROM account_user_links l
            INNER JOIN accounts a ON a.id = l.account_id
            WHERE LOWER(l.user_profile_id) = LOWER($1)
              AND a.status = 'active'
        )
        "#,
    )
    .bind(user_profile_id)
    .fetch_one(db)
    .await?;

    Ok(active)
}

/// FusionAuth create user webhook
#[tracing::instrument(
    skip(ctx, req, _internal_authorization),
    fields(
        event_id = %req.event.id,
        event_type = %req.event.event_type,
        fusionauth_user_id = %req.event.user.id,
        has_username = req.event.user.username.is_some(),
        verified = req.event.user.verified,
        ip_address = %req.event.info.ip_address,
    )
)]
pub async fn handler(
    State(ctx): State<ApiContext>,
    _internal_authorization: RoxAuthorizationExtractor<AuthorizationService, InternalOnly>,
    extract::Json(req): extract::Json<FusionAuthUserWebhook>,
) -> Result<Response, Response> {
    tracing::info!("received FusionAuth user webhook");
    let start_time = std::time::Instant::now();

    match req.event.event_type.as_str() {
        "user.create.complete" => {
            create_user_webhook_complete(&ctx, req).await.map_err(|e| {
                tracing::error!(error=?e, "unable to handle user.create.complete");
                (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response()
            })?;
        }
        "user.create" => {
            dispatch_user_create_webhook(&ctx.signup_policy, req, |req| {
                create_user_webhook(&ctx, req)
            })
            .await
            .map_err(user_create_webhook_error_response)?;
        }
        "user.email.verified" => {
            verify_user_email_webhook(&ctx, req).await.map_err(|e| {
                tracing::error!(error=?e, "unable to handle user.email.verified");
                (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response()
            })?;
        }
        _ => {
            tracing::error!("unexpected FusionAuth event type; webhook is not implemented for it");
            return Ok(StatusCode::NOT_IMPLEMENTED.into_response());
        }
    }

    tracing::info!(
        elapsed_ms = start_time.elapsed().as_millis() as u64,
        "handled FusionAuth user webhook"
    );

    Ok(StatusCode::OK.into_response())
}

#[derive(Debug, thiserror::Error)]
enum UserCreateWebhookError {
    #[error("signup denied by policy")]
    Forbidden,
    #[error(transparent)]
    Upstream(UpstreamError),
    #[error(transparent)]
    Onboarding(#[from] anyhow::Error),
}

impl From<SignupRecoveryError> for UserCreateWebhookError {
    fn from(error: SignupRecoveryError) -> Self {
        match error {
            SignupRecoveryError::FusionAuthUnavailable(upstream) => Self::Upstream(upstream),
            other => Self::Onboarding(other.into()),
        }
    }
}

fn user_create_webhook_error_response(error: UserCreateWebhookError) -> Response {
    match error {
        // Already logged where the policy was evaluated.
        UserCreateWebhookError::Forbidden => signup_forbidden_response(),
        UserCreateWebhookError::Upstream(upstream) => {
            tracing::error!(
                error = %upstream,
                "upstream failure during user.create; FusionAuth user creation will be aborted"
            );
            upstream.into_response()
        }
        UserCreateWebhookError::Onboarding(e) => {
            tracing::error!(error=?e, "unable to handle user.create; FusionAuth user creation will be aborted");
            (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response()
        }
    }
}

async fn dispatch_user_create_webhook<F, Fut>(
    signup_policy: &SignupPolicy,
    req: FusionAuthUserWebhook,
    onboard_user: F,
) -> Result<(), UserCreateWebhookError>
where
    F: FnOnce(FusionAuthUserWebhook) -> Fut,
    Fut: Future<Output = Result<(), UserCreateWebhookError>>,
{
    signup_policy
        .authorize_public_email(&req.event.user.email)
        .map_err(|denial| {
            // The denial variant is redacted and never names configured addresses.
            tracing::warn!(denial=?denial, "rejected user.create: signup policy denied public email");
            UserCreateWebhookError::Forbidden
        })?;

    onboard_user(req).await
}

#[tracing::instrument(
    skip(ctx, req),
    fields(fusionauth_user_id = %req.event.user.id),
    err
)]
async fn verify_user_email_webhook(
    ctx: &ApiContext,
    req: FusionAuthUserWebhook,
) -> anyhow::Result<()> {
    let fusionauth_user_id = req.event.user.id;
    let email = req.event.user.email.to_lowercase();

    rox_db_client::rox_user_email_verification::upsert_rox_user_email_verification(
        &ctx.db,
        &fusionauth_user_id,
        &email,
        true,
    )
    .await?;

    tracing::info!("marked user email as verified");

    Ok(())
}

#[tracing::instrument(
    skip(ctx, req),
    fields(fusionauth_user_id = %req.event.user.id),
    err
)]
async fn create_user_webhook_complete(
    ctx: &ApiContext,
    req: FusionAuthUserWebhook,
) -> anyhow::Result<()> {
    let fusionauth_user_id = req.event.user.id;

    // `user.create.complete` fires only after FusionAuth committed the user.
    // Record confirmation before registering so a transient registration error
    // still marks the account real; a DB error here falls back to `populate_jwt`.
    let _ = rox_db_client::rox_user::confirm_rox_user_signup(&ctx.db, &fusionauth_user_id)
        .await
        .inspect_err(|e| {
            tracing::error!(error = ?e, "unable to confirm macro user signup; JWT populate will retry");
        });

    match ctx.auth_client.register_user(&fusionauth_user_id).await {
        Ok(_) => {
            tracing::info!("registered user with the FusionAuth application");
            Ok(())
        }
        Err(e) => match e {
            FusionAuthClientError::UserAlreadyRegistered => {
                tracing::info!("user is already registered with the FusionAuth application");
                Ok(())
            }
            _ => {
                tracing::error!(error=?e, "unable to register user with the FusionAuth application");
                Err(e.into())
            }
        },
    }
}

/// Onboards a new FusionAuth user.
///
/// `user_id` and `organization_id` are recorded on the span once the profile
/// exists so that every later log line, including those from the spawned
/// follow-up tasks, carries them.
#[tracing::instrument(
    skip(ctx, req),
    fields(
        fusionauth_user_id = %req.event.user.id,
        ip_address = %req.event.info.ip_address,
        organization_id = tracing::field::Empty,
        is_agent = tracing::field::Empty,
        email_code_signup = created_by_email_code(req.event.user.data.as_ref()),
        recovery = tracing::field::Empty,
    ),
    err
)]
async fn create_user_webhook(
    ctx: &ApiContext,
    req: FusionAuthUserWebhook,
) -> Result<(), UserCreateWebhookError> {
    let ip_address = req.event.info.ip_address;
    let email = req.event.user.email.to_lowercase();
    let requested_agent = signup_requested_agent(&req.event.user);
    // An email-code request creates the account before anyone has shown they
    // receive mail at the address, though FusionAuth calls it verified. Its
    // proof, domain team and referral wait for the first code used
    // (`service::user::email_code_signup`).
    let email_code_signup = created_by_email_code(req.event.user.data.as_ref());
    let is_verified = req.event.user.verified && !email_code_signup;
    let (first_name, last_name) = identity_provider_name(&req.event.user);
    let username = req.event.user.username.unwrap_or(email.clone());
    let fusionauth_user_id = req.event.user.id;
    let fusionauth_user_uuid = rox_uuid::string_to_uuid(&fusionauth_user_id)?;

    // FusionAuth's own email validation is more permissive than ours (e.g. it allows
    // single quotes). The user.create event is transactional (AbsoluteMajority), so
    // returning an error here aborts the FusionAuth user creation entirely.
    if let Err(e) = Email::parse_from_str(&email) {
        return Err(anyhow::anyhow!("email is not a valid macro email: {e}").into());
    }

    // rate limit check for user creation
    let rate_limit = ctx
        .rox_cache_client
        .get_create_user_hourly_rate_limit(&ip_address)
        .await?;

    if let Some(count) = rate_limit
        && count >= RATE_LIMIT_CONFIG.create_user_hourly.0
    {
        tracing::warn!(
            count,
            limit = RATE_LIMIT_CONFIG.create_user_hourly.0,
            "create user hourly rate limit exceeded for ip address"
        );
        return Err(anyhow::anyhow!("rate limit exceeded").into());
    }

    let recovery_adapter = SignupRecoveryAdapter::new(
        &ctx.db,
        &ctx.auth_client,
        ctx.teams_service.as_ref(),
        ctx.user_deletion.as_ref(),
        Some(&ctx.sqs_client),
    );
    let incoming = IncomingSignup {
        fusionauth_user_id: &fusionauth_user_uuid,
        email: &email,
        username: &username,
        is_verified,
        requested_agent,
    };

    let span = tracing::Span::current();
    match resolve_existing_signup_account(&recovery_adapter, &incoming).await? {
        ExistingAccountResolution::AlreadyOnboarded {
            user_id: _,
            organization_id,
        } => {
            if let Some(organization_id) = organization_id {
                span.record("organization_id", organization_id);
            }
            span.record("recovery", "already_onboarded");
            return Ok(());
        }
        ExistingAccountResolution::AdoptedAbortedSignup(adopted) => {
            if let Some(organization_id) = adopted.organization_id {
                span.record("organization_id", organization_id);
            }
            span.record("is_agent", adopted.is_agent);
            span.record("recovery", "adopted_aborted_signup");

            await_post_signup_cache_updates(ctx, &email, &ip_address).await;

            if first_name.is_some() || last_name.is_some() {
                spawn_update_idp_name(&ctx.db, &fusionauth_user_id, first_name, last_name);
            }
            if adopted.became_verified {
                spawn_domain_team_join(ctx, &adopted.user_id);
            }
            if adopted.became_human {
                spawn_human_signup_content(ctx, &adopted.user_id, &email);
            }

            return Ok(());
        }
        ExistingAccountResolution::ProceedToCreate { cleaned_up_orphan } => {
            if cleaned_up_orphan {
                span.record("recovery", "cleaned_up_orphaned_account");
            }
        }
    }

    let is_agent = requested_agent || ctx.teams_service.has_pending_agent_invite(&email).await?;
    span.record("is_agent", is_agent);

    tracing::info!(
        has_first_name = first_name.is_some(),
        has_last_name = last_name.is_some(),
        "creating user"
    );
    let start_time = std::time::Instant::now();
    let (user_id, organization_id) = create_user(
        &fusionauth_user_id,
        &username,
        &email,
        is_verified,
        &ctx.db,
        &ctx.stripe_client,
        is_agent,
    )
    .await?;

    if let Some(organization_id) = organization_id {
        span.record("organization_id", organization_id);
    }
    tracing::info!(
        elapsed_ms = start_time.elapsed().as_millis() as u64,
        "created user; dispatching signup follow-ups"
    );

    // Best-effort post-commit cache writes run concurrently under a short
    // timeout before returning so healthy Redis stays ordered ahead of the
    // OAuth callback and next rate-limit check, while a Redis stall cannot
    // trigger a FusionAuth read timeout.
    await_post_signup_cache_updates(ctx, &email, &ip_address).await;

    // Seed the profile with the name the identity provider gave us (Google
    // SSO). Keyed on the FusionAuth id, which is rox_user.id — `user_id`
    // here is the "macro|{email}" User profile id.
    if first_name.is_some() || last_name.is_some() {
        spawn_update_idp_name(&ctx.db, &fusionauth_user_id, first_name, last_name);
    }

    // Gate all post-signup business effects (conversion analytics, experiments,
    // domain team auto-join, starter documents, support channel, Loops marketing,
    // and referral rewards) until the account has completed transactional
    // activation (`account.activated.v1`).
    let account_is_active = is_account_active_for_profile(&ctx.db, &user_id)
        .await
        .unwrap_or_else(|e| {
            tracing::warn!(
                error = ?e,
                user_id = %user_id,
                "unable to check account activation status; deferring post-signup effects"
            );
            false
        });

    if should_run_post_signup_effects(account_is_active, is_agent, email_code_signup) {
        // Authoritative signup analytics: fired only for active non-agent accounts
        // so abandoned `pending` registrations never trigger external conversions.
        // Meta's CompleteRegistration fires here too (Conversions API) for a real
        // account, and nowhere else — a mobile "email me a link" submit is a Lead,
        // not a registration. When the browser loads, it fires the same event with
        // `signup:{profile id}` (`macro|{email}`) so Meta dedupes the pair.
        let environment = ctx.environment;
        let event_user_agent = req.event.info.user_agent.clone();
        let stored_user_data = req.event.user.data.clone();
        tokio::spawn({
            let analytics_client = ctx.analytics_client.clone();
            let rox_cache_client = ctx.rox_cache_client.clone();
            let user_id = user_id.clone();
            let email = email.clone();
            let ip_address = ip_address.clone();
            let verified = req.event.user.verified;
            let has_organization = organization_id.is_some();
            async move {
                let _ = analytics_client
                    .track_posthog(
                        &user_id,
                        "sign_up",
                        serde_json::json!({
                            "verified": verified,
                            "hasOrganization": has_organization,
                            "isAgent": is_agent,
                        }),
                    )
                    .await
                    .inspect(|_| tracing::info!("tracked PostHog sign_up event"))
                    .inspect_err(
                        |e| tracing::warn!(error=?e, "failed to track PostHog sign_up event"),
                    );

                // Ad platforms optimize toward people who create an account.
                // Develop, staging, and local must not send the production pixel.
                if !sends_complete_registration(environment, is_agent) {
                    return;
                }

                let stored_clicks = SignupClickIds::from_user_data(stored_user_data.as_ref());
                let stashed = if stored_clicks.has_click_id() {
                    None
                } else if let Some(user_agent) =
                    SignupClickIds::normalized_user_agent(event_user_agent.as_deref())
                {
                    match rox_cache_client
                        .take_signup_meta(&ip_address, &user_agent)
                        .await
                    {
                        Ok(json) => json.as_deref().and_then(SignupClickIds::from_json),
                        Err(error) => {
                            tracing::warn!(error = ?error, "failed to read signup meta attribution");
                            None
                        }
                    }
                } else {
                    None
                };
                let user_data = registration_user_data(
                    &email,
                    &ip_address,
                    event_user_agent.as_deref(),
                    stored_user_data.as_ref(),
                    stashed,
                );
                let _ = analytics_client
                    .track_meta(
                        "CompleteRegistration",
                        &user_data,
                        MetaActionSource::Website,
                        Some(&signup_event_id(&user_id)),
                        serde_json::json!({
                            // Must mirror the browser payload in the web app's
                            // signupCompletion.ts: Meta keeps whichever of the
                            // deduped pair lands first, so diverging payloads
                            // would report a value that depends on race timing.
                            // Accounts are always free at creation (value =
                            // SIGNUP_LEAD_VALUE_DEFAULT in leadValues.ts); paid
                            // value is tracked separately via the Stripe events.
                            "content_name": "account_created",
                            "content_category": "free",
                            "value": 20,
                            "currency": "USD",
                        }),
                    )
                    .await
                    .inspect(|_| tracing::info!("tracked Meta CompleteRegistration event"))
                    .inspect_err(|e| {
                        tracing::warn!(error=?e, "failed to track Meta CompleteRegistration");
                    });
            }
            .in_current_span()
        });

        // add user to all active experiments
        tokio::spawn({
            let db = ctx.db.clone();
            let user_id = user_id.clone();
            async move {
                match initialize_user_experiments(&db, &user_id).await {
                    Ok(experiment_count) => {
                        tracing::info!(experiment_count, "initialized user experiments");
                    }
                    Err(e) => {
                        tracing::error!(error=?e, "failed to initialize user experiments");
                    }
                }
            }
            .in_current_span()
        });

        // Automatically add the new user to a team whose auto-join domain
        // matches their email domain. Fire-and-forget: a failed auto-join must
        // never block user creation. An email-code signup joins once its first
        // code proves the address.
        spawn_domain_team_join(ctx, &user_id);

        // Agents get an SDK token instead: no marketing sequence, sample content,
        // or support channel.
        spawn_human_signup_content(ctx, &user_id, &email);
    } else {
        tracing::info!(
            account_is_active,
            is_agent,
            email_code_signup,
            "skipping webhook post-signup business effects and conversion analytics until account activation"
        );
    }

    Ok(())
}

/// Upper bound on best-effort post-commit Redis writes (`mark_user_just_signed_up`
/// and hourly rate-limit increment) so normal Redis (~2–5 ms) completes before
/// the webhook returns while a Redis stall cannot trip FusionAuth's read timeout.
const POST_SIGNUP_CACHE_TIMEOUT: Duration = Duration::from_millis(250);

/// Best-effort post-commit cache writes: mark the account as freshly created
/// for browser signup attribution and increment the per-IP creation counter,
/// awaited concurrently under [`POST_SIGNUP_CACHE_TIMEOUT`].
async fn await_post_signup_cache_updates(ctx: &ApiContext, email: &str, ip_address: &str) {
    let mark_signup = async {
        let _ = ctx
            .rox_cache_client
            .mark_user_just_signed_up(email)
            .await
            .inspect_err(|e| tracing::error!(error=?e, "unable to mark user as just signed up"));
    };
    let increment_rate_limit = async {
        let _ = ctx
            .rox_cache_client
            .increment_create_user_hourly_rate_limit(ip_address)
            .await
            .inspect_err(
                |e| tracing::error!(error=?e, "unable to increment create user rate limit"),
            );
    };

    if tokio::time::timeout(POST_SIGNUP_CACHE_TIMEOUT, async {
        tokio::join!(mark_signup, increment_rate_limit)
    })
    .await
    .is_err()
    {
        tracing::warn!(
            timeout_ms = POST_SIGNUP_CACHE_TIMEOUT.as_millis() as u64,
            "timed out waiting for post-signup cache updates; continuing webhook response"
        );
    }
}

/// Seeds the user's name from identity-provider claims in the background.
fn spawn_update_idp_name(
    db: &sqlx::PgPool,
    fusionauth_user_id: &str,
    first_name: Option<String>,
    last_name: Option<String>,
) {
    tokio::spawn({
        let db = db.clone();
        let fusionauth_user_id = fusionauth_user_id.to_owned();
        async move {
            let _ = rox_db_client::user::update_user_name::update_user_name(
                &db,
                &fusionauth_user_id,
                first_name,
                last_name,
            )
            .await
            .inspect(|_| tracing::info!("set user name from identity provider"))
            .inspect_err(
                |e| tracing::error!(error=?e, "unable to set user name from identity provider"),
            );
        }
        .in_current_span()
    });
}

/// Joins the new user to the team whose auto-join domain is their email
/// domain, in the background.
pub(crate) fn spawn_domain_team_join(ctx: &ApiContext, user_id: &str) {
    tokio::spawn({
        let teams_service = ctx.teams_service.clone();
        let user_id = user_id.to_owned();
        async move {
            let user_id = match RoxUserIdStr::parse_from_str(&user_id) {
                Ok(user_id) => user_id,
                Err(e) => {
                    tracing::error!(error=?e, "unable to parse user id for team auto-join");
                    return;
                }
            };
            match teams_service.try_join_team_by_domain(&user_id).await {
                Ok(Some(member)) => {
                    tracing::info!(team_id=%member.team_id, "auto-joined user to team by email domain");
                }
                Ok(None) => {
                    tracing::info!("no team auto-join domain matched the user's email domain");
                }
                Err(e) => {
                    tracing::error!(error=?e, "failed to auto-join user to team by email domain");
                }
            }
        }
        .in_current_span()
    });
}

/// Marketing and sample content for a person's new account. Fire-and-forget:
/// none of it may block signing in.
fn spawn_human_signup_content(ctx: &ApiContext, user_id: &str, email: &str) {
    let support_channel_name = match Email::parse_from_str(email) {
        Ok(email) => support_channel_name(&email),
        Err(e) => {
            tracing::error!(error=?e, "unable to parse email for support channel");
            return;
        }
    };
    let user_id = user_id.to_string();

    // The bot this person starts with. Opening their chats finishes it if this
    // does not, so a failure never reaches the signup.
    tokio::spawn({
        let default_bots = ctx.default_bots.clone();
        let user_id = user_id.clone();
        async move { give_default_bot(default_bots.as_ref(), user_id).await }.in_current_span()
    });

    // Tell Loops the account now exists. This upserts the contact into our
    // marketing audience, triggers the welcome sequence, and is the exit
    // condition for the mobile-lead nurture sequence — so a lead who converts
    // stops being asked to sign up. Fire-and-forget: a Loops failure must never
    // block user creation.
    tokio::spawn({
        let loops_client = ctx.loops_client.clone();
        let email = loops_client::normalize_email(email);
        let user_id = user_id.clone();
        async move {
            let _ = loops_client
                .send_event(
                    &email,
                    "user_registered",
                    &serde_json::json!({
                        "signupStage": "registered",
                        "hasAccount": true,
                        "source": "macro-signup",
                    }),
                    Some(&format!("user-registered-{user_id}")),
                )
                .await
                .inspect(|_| tracing::info!("sent Loops user_registered event"))
                .inspect_err(
                    |e| tracing::error!(error=?e, "failed to send Loops user_registered event"),
                );
        }
        .in_current_span()
    });

    // Seed the starter documents (the "Rox how to guide" and the starter
    // tasks it links to, with the guide pinned to the new user's sidebar
    // favorites), then create a private support channel connecting the new
    // user with the Rox support team and post the welcome script — which
    // mentions the guide, so seeding runs first. Fire-and-forget: neither a
    // failed seeding (retried, then skipped) nor a failed channel creation
    // may block user creation.
    tokio::spawn({
        let db = ctx.db.clone();
        let document_storage_rpc_client = ctx.document_storage_rpc_client.clone();
        let channel_service = ctx.channel_service.clone();
        let channel_messages = ctx.channel_messages.clone();
        let entity_access_service = ctx.entity_access_service.clone();
        let favorites_service = ctx.favorites_service.clone();
        let user_id = user_id.clone();
        let support_channel_name = support_channel_name.clone();
        async move {
            let owner_id = match RoxUserIdStr::try_from(user_id) {
                Ok(owner_id) => owner_id,
                Err(e) => {
                    tracing::error!(error=?e, "unable to parse user id for starter docs and support channel");
                    return;
                }
            };

            initialize_starter_docs_with_retries(&db, &document_storage_rpc_client, &owner_id).await;

            let participants = match ROX_SUPPORT_EMAILS
                .into_iter()
                .map(RoxUserIdStr::try_from_email)
                .collect::<Result<HashSet<_>, _>>()
            {
                Ok(participants) => participants,
                Err(e) => {
                    tracing::error!(error=?e, "unable to parse support user ids for support channel");
                    return;
                }
            };

            let participants_count = participants.len();
            let channel = match channel_service
                .create_system_channel(
                    owner_id.clone(),
                    CreateChannelRequest {
                        name: Some(support_channel_name),
                        channel_type: CreateChannelType::Private,
                        team_id: None,
                        auto_join_team: false,
                        participants,
                    },
                )
                .await
            {
                Ok(channel) => channel,
                Err(e) => {
                    tracing::error!(error=?e, "failed to create Rox support channel");
                    return;
                }
            };
            tracing::info!(channel_id=%channel.id, participant_count=participants_count, "created Rox support channel");

            let channel_entity = EntityType::Channel.with_entity_str(&channel.id);
            if let Err(e) = favorites_service
                .add_favorite_with_established_access(&owner_id, &channel_entity)
                .await
            {
                tracing::error!(error=?e, channel_id=%channel.id, "failed to favorite Rox support channel");
            }

            let welcome_gateway =
                AuthorizedSupportChannelMessages::new(channel_messages, entity_access_service);
            let _ = post_support_channel_welcome(&welcome_gateway, &channel.id, owner_id)
                .await
                .inspect(|_| {
                    tracing::info!(channel_id=%channel.id, "posted Rox support welcome message");
                })
                .inspect_err(|e| {
                    tracing::error!(error=?e, channel_id=%channel.id, "failed to post Rox support welcome message");
                });
        }
        .in_current_span()
    });
}

/// Someone asked to sign in to this address as a person: undo an agent flag
/// nobody has proven, and give them the content a person's signup skips. A
/// failure here must not block signing in.
pub(in crate::api) async fn revert_unconfirmed_agent(ctx: &ApiContext, user_id: &str, email: &str) {
    match rox_db_client::user::revert_unconfirmed_agent::revert_unconfirmed_agent(&ctx.db, email)
        .await
    {
        Ok(true) => {
            tracing::warn!("reverted unconfirmed agent account to a person");
            if is_account_active_for_profile(&ctx.db, user_id)
                .await
                .unwrap_or(false)
            {
                spawn_human_signup_content(ctx, user_id, email);
            }
        }
        Ok(false) => {}
        Err(e) => tracing::error!(error=?e, "unable to revert unconfirmed agent account"),
    }
}

/// A new account signed up with an identity provider from the agent signup
/// page. FusionAuth creates the account before the sign-in returns, and its
/// webhook cannot see the sign-in's state, so the flag is set here. A failure
/// here must not block signing in.
pub(in crate::api) async fn mark_sso_signup_as_agent(ctx: &ApiContext, email: &str) {
    match rox_db_client::user::mark_agent::mark_agent(&ctx.db, email).await {
        Ok(()) => tracing::info!("marked new SSO account as an agent"),
        Err(e) => tracing::error!(error=?e, "unable to mark new SSO account as an agent"),
    }
}

/// What the starter documents' ids derive from. The provisioning worker makes
/// the same documents under its operation's id, so an account that has that
/// operation shares its seed and gets them once. `None` for an account whose
/// activation hasn't queued the operation yet: the worker makes them, and a
/// second set under another seed would be duplicates. A profile without an
/// account gets a random seed.
async fn starter_docs_seed(
    db: &sqlx::Pool<sqlx::Postgres>,
    user_id: &RoxUserIdStr<'_>,
) -> Result<Option<uuid::Uuid>, sqlx::Error> {
    let operation = sqlx::query_scalar::<_, Option<uuid::Uuid>>(
        r#"
        SELECT p.operation_id
        FROM account_user_links l
        LEFT JOIN provisioning_operations p
          ON p.owner_id = l.account_id
         AND p.owner_kind = 'account'
         AND p.resource_kind = 'starter_content'
         AND p.slot = 'default'
        WHERE LOWER(l.user_profile_id) = LOWER($1)
        LIMIT 1
        "#,
    )
    .bind(user_id.as_ref())
    .fetch_optional(db)
    .await?;
    // A secret, not an id: version 4 is all random, where version 7 would
    // carry the signup time.
    Ok(operation.unwrap_or_else(|| Some(uuid::Uuid::new_v4())))
}

/// Seed the starter documents with retries.
///
/// Their ids derive from one seed every attempt shares ([`starter_docs_seed`]):
/// a retry finds what an earlier attempt made, and nobody can work an id out
/// from the user.
async fn initialize_starter_docs_with_retries(
    db: &sqlx::Pool<sqlx::Postgres>,
    client: &document_storage_rpc::client::DocumentStorageRpcClient,
    user_id: &RoxUserIdStr<'_>,
) {
    use document_storage_rpc::Cleanup as _;
    const MAX_ATTEMPTS: u32 = 3;
    const RETRY_DELAY_SECS: u64 = 2;
    let id_seed = match starter_docs_seed(db, user_id).await {
        Ok(Some(id_seed)) => id_seed,
        Ok(None) => {
            tracing::info!("starter docs left to the provisioning worker");
            return;
        }
        Err(e) => {
            tracing::error!(error=?e, "unable to read the starter docs seed");
            return;
        }
    };
    for attempt in 1..=MAX_ATTEMPTS {
        match client.initialize_starter_docs(user_id, id_seed).await {
            Ok(_) => {
                tracing::info!(attempt, "initialized starter docs");
                return;
            }
            Err(e) if attempt < MAX_ATTEMPTS => {
                tracing::warn!(error=?e, attempt, "failed to initialize starter docs, retrying");
                tokio::time::sleep(std::time::Duration::from_secs(RETRY_DELAY_SECS)).await;
            }
            Err(e) => {
                tracing::error!(error=?e, attempt, "failed to initialize starter docs after {MAX_ATTEMPTS} attempts");
            }
        }
    }
}

/// Initializes the experiments for a provided user.
///
/// Returns the number of active experiments the user was enrolled in.
pub(crate) async fn initialize_user_experiments(
    db: &sqlx::Pool<sqlx::Postgres>,
    user_id: &str,
) -> anyhow::Result<usize> {
    let active_experiments = rox_db_client::experiment::get_active_experiments(db)
        .await
        .context("failed to get active experiments")?;

    let active_experiments = active_experiments
        .into_iter()
        .map(|e| {
            let mut rng = rand::rng();
            let random_bool = rng.random_bool(0.5);
            if random_bool {
                (e.id, "A".to_string())
            } else {
                (e.id, "B".to_string())
            }
        })
        .collect::<Vec<(String, String)>>();

    rox_db_client::experiment_log::bulk_create_experiment_logs(db, user_id, &active_experiments)
        .await
        .context("failed to bulk create experiment logs")?;

    Ok(active_experiments.len())
}
