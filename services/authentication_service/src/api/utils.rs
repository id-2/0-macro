use crate::api::context::ApiContext;
use cookie::{Cookie, SameSite};
use rand::{RngExt, seq::SliceRandom};
use rox_auth::constant::{
    ROX_ACCESS_TOKEN_COOKIE, ROX_REFRESH_TOKEN_COOKIE, ROX_REGISTRATION_SESSION_COOKIE,
    SessionCookieScope, access_token_cookie_name_for, refresh_token_cookie_name_for,
};
use rox_env::Environment;
use rox_env_var::maybe_env_vars;
use url::Url;
use {email_core::ports::FirstInboxProvisionOutcome, email_core::ports::FirstInboxProvisioner};

/// Short lifetime for the pre-passkey registration session cookie (`__Host-rox-reg-session`).
pub const REGISTRATION_SESSION_COOKIE_TTL_MINUTES: i64 = 15;

maybe_env_vars! {
    struct FrontendPort;
    struct FrontendOrigin;
}

/// Generates a random 25 character session code
pub fn generate_session_code() -> String {
    const CHARSET_LOWER: &[u8] = b"abcdefghijklmnopqrstuvwxyz";
    const CHARSET_UPPER: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ";
    const CHARSET_NUMBERS: &[u8] = b"0123456789";

    let mut rng = rand::rng();
    let mut code = String::with_capacity(25);

    // Ensure at least one character from each set
    code.push(CHARSET_LOWER[rng.random_range(0..CHARSET_LOWER.len())] as char);
    code.push(CHARSET_UPPER[rng.random_range(0..CHARSET_UPPER.len())] as char);
    code.push(CHARSET_NUMBERS[rng.random_range(0..CHARSET_NUMBERS.len())] as char);

    // Combine all charsets for remaining characters
    let combined_charset: Vec<u8> = CHARSET_LOWER
        .iter()
        .chain(CHARSET_UPPER)
        .chain(CHARSET_NUMBERS)
        .copied()
        .collect();

    // Fill the remaining 22 characters
    for _ in 0..22 {
        let idx = rng.random_range(0..combined_charset.len());
        code.push(combined_charset[idx] as char);
    }

    // Shuffle the entire code to avoid predictable character positions
    let mut code_chars: Vec<char> = code.chars().collect();
    code_chars.shuffle(&mut rng);

    code_chars.into_iter().collect()
}

/// Returns the default redirect url based on the environment
pub fn default_redirect_url() -> Url {
    match Environment::new_or_prod() {
        Environment::Local => {
            if let Some(origin) = FrontendOrigin::new() {
                return origin.parse().unwrap_or_else(|_| {
                    panic!("FRONTEND_ORIGIN must be a URL, got {}", origin.as_ref())
                });
            }
            let port = FrontendPort::new()
                .map(|port| port.to_string())
                .unwrap_or_else(|| "3000".to_string());
            format!("http://localhost:{port}").parse().unwrap()
        }
        Environment::Develop => "https://dev.rox.one/app".parse().unwrap(),
        Environment::Production => "https://app.rox.one/app".parse().unwrap(),
    }
}

fn domain_for(env: Environment, scope: SessionCookieScope) -> Option<&'static str> {
    match scope {
        // RFC 6265bis: `__Host-` cookies MUST NOT carry a `Domain` attribute.
        SessionCookieScope::HostOnly => None,
        SessionCookieScope::Domain => match env {
            Environment::Local => None,
            Environment::Production | Environment::Develop => Some("rox.one"),
        },
    }
}

fn same_site_for(env: Environment, scope: SessionCookieScope) -> SameSite {
    match scope {
        SessionCookieScope::HostOnly => match env {
            Environment::Production => SameSite::Strict,
            Environment::Local | Environment::Develop => SameSite::Lax,
        },
        SessionCookieScope::Domain => match env {
            Environment::Production => SameSite::Strict,
            Environment::Local | Environment::Develop => SameSite::None,
        },
    }
}

pub fn create_access_token_cookie(token: &str) -> Cookie<'static> {
    create_access_token_cookie_for(
        token,
        Environment::new_or_prod(),
        SessionCookieScope::from_env(),
    )
}

pub fn create_access_token_cookie_for(
    token: &str,
    env: Environment,
    scope: SessionCookieScope,
) -> Cookie<'static> {
    let same_site = same_site_for(env, scope);
    let domain = domain_for(env, scope);
    let access_token_cookie_name = access_token_cookie_name_for(env, scope);

    let mut cookie = Cookie::new(access_token_cookie_name, token.to_owned());
    cookie.set_secure(true);
    cookie.set_http_only(true);
    cookie.set_same_site(same_site);
    if let Some(domain) = domain {
        cookie.set_domain(domain);
    }
    cookie.set_path("/");
    cookie.set_expires(Some(
        time::OffsetDateTime::now_utc() + time::Duration::days(365),
    ));
    cookie
}

pub fn create_refresh_token_cookie(token: &str) -> Cookie<'static> {
    create_refresh_token_cookie_for(
        token,
        Environment::new_or_prod(),
        SessionCookieScope::from_env(),
    )
}

pub fn create_refresh_token_cookie_for(
    token: &str,
    env: Environment,
    scope: SessionCookieScope,
) -> Cookie<'static> {
    let same_site = same_site_for(env, scope);
    let domain = domain_for(env, scope);
    let refresh_token_cookie_name = refresh_token_cookie_name_for(env, scope);

    let mut cookie = Cookie::new(refresh_token_cookie_name, token.to_owned());
    cookie.set_secure(true);
    cookie.set_http_only(true);
    cookie.set_same_site(same_site);
    if let Some(domain) = domain {
        cookie.set_domain(domain);
    }
    cookie.set_path("/");
    cookie.set_expires(Some(
        time::OffsetDateTime::now_utc() + time::Duration::days(365),
    ));
    cookie
}

/// Returns expired `Set-Cookie` entries that clear legacy domain-wide session cookies
/// (`macro-access-token` / `macro-refresh-token` with `Domain=rox.one` and `Max-Age=0`).
pub fn clear_legacy_domain_session_cookies() -> Vec<Cookie<'static>> {
    clear_legacy_domain_session_cookies_for(Environment::new_or_prod())
}

pub fn clear_legacy_domain_session_cookies_for(env: Environment) -> Vec<Cookie<'static>> {
    let mut names: Vec<&'static str> = vec![ROX_ACCESS_TOKEN_COOKIE, ROX_REFRESH_TOKEN_COOKIE];
    if matches!(env, Environment::Develop) {
        names.push("dev-macro-access-token");
        names.push("dev-macro-refresh-token");
    }

    names
        .into_iter()
        .map(|name| {
            let mut cookie = Cookie::new(name, "");
            cookie.set_domain("rox.one");
            cookie.set_path("/");
            cookie.set_secure(true);
            cookie.set_http_only(true);
            cookie.set_same_site(SameSite::Lax);
            cookie.set_max_age(time::Duration::ZERO);
            cookie.set_expires(Some(time::OffsetDateTime::UNIX_EPOCH));
            cookie
        })
        .collect()
}

/// Creates the short-lived host-only registration session cookie (`__Host-rox-reg-session`,
/// TTL 15 minutes, `Secure`, `HttpOnly`, `Path=/`, no `Domain`) held until passkey completion.
pub fn create_registration_session_cookie(token: &str) -> Cookie<'static> {
    create_registration_session_cookie_for(token, Environment::new_or_prod())
}

pub fn create_registration_session_cookie_for(token: &str, env: Environment) -> Cookie<'static> {
    let mut cookie = Cookie::new(ROX_REGISTRATION_SESSION_COOKIE, token.to_owned());
    cookie.set_secure(true);
    cookie.set_http_only(true);
    cookie.set_path("/");
    cookie.set_same_site(same_site_for(env, SessionCookieScope::HostOnly));
    let ttl = time::Duration::minutes(REGISTRATION_SESSION_COOKIE_TTL_MINUTES);
    cookie.set_max_age(ttl);
    cookie.set_expires(Some(time::OffsetDateTime::now_utc() + ttl));
    cookie
}

/// Clears the short-lived host-only registration session cookie (`__Host-rox-reg-session`).
pub fn clear_registration_session_cookie() -> Cookie<'static> {
    clear_registration_session_cookie_for(Environment::new_or_prod())
}

pub fn clear_registration_session_cookie_for(env: Environment) -> Cookie<'static> {
    let mut cookie = Cookie::new(ROX_REGISTRATION_SESSION_COOKIE, "");
    cookie.set_secure(true);
    cookie.set_http_only(true);
    cookie.set_path("/");
    cookie.set_same_site(same_site_for(env, SessionCookieScope::HostOnly));
    cookie.set_max_age(time::Duration::ZERO);
    cookie.set_expires(Some(time::OffsetDateTime::UNIX_EPOCH));
    cookie
}

/// If this account was created during the auth flow that is completing (the
/// create-user webhook marks it in the cache), appends `signed_up=true` to the
/// redirect URL so the app can attribute the session as a signup for
/// analytics. Best-effort: never fails the login.
pub async fn append_signed_up_param_if_new_user(
    rox_cache_client: &rox_cache_client::RoxCache,
    email: &str,
    redirect_url: &mut Url,
) -> bool {
    match rox_cache_client.take_user_just_signed_up(email).await {
        Ok(true) => {
            redirect_url
                .query_pairs_mut()
                .append_pair("signed_up", "true");
            true
        }
        Ok(false) => false,
        Err(e) => {
            tracing::error!(error=?e, "unable to check just-signed-up marker");
            false
        }
    }
}

/// Provisions the user's primary inbox as a side effect of authentication,
/// the moment a fresh access token exists. Fire-and-forget so the login
/// response is never delayed. The email service arbitrates: a login without a
/// usable Gmail grant is an expected no-op, and init is idempotent and recurs
/// on every login, so a lost attempt only delays provisioning until the next one.
pub fn spawn_first_inbox_provision(ctx: &ApiContext, access_token: &str) {
    let email_service_client = ctx.email_service_client.clone();
    let access_token = access_token.to_string();

    tokio::spawn(async move {
        match email_service_client
            .provision_first_inbox(&access_token)
            .await
        {
            Ok(FirstInboxProvisionOutcome::Provisioned) => {
                tracing::info!("first-inbox provision: inbox initialized on login");
            }
            Ok(FirstInboxProvisionOutcome::Skipped) => {}
            Err(e) => {
                tracing::warn!(error=?e, "first-inbox provision: init failed");
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_only_session_cookies_follow_rfc6265bis_host_prefix_rules() {
        let access = create_access_token_cookie_for(
            "tok-a",
            Environment::Production,
            SessionCookieScope::HostOnly,
        );
        assert_eq!(access.name(), "__Host-rox-access-token");
        assert_eq!(access.value(), "tok-a");
        assert_eq!(access.secure(), Some(true));
        assert_eq!(access.http_only(), Some(true));
        assert_eq!(access.path(), Some("/"));
        assert_eq!(access.domain(), None);
        assert_eq!(access.same_site(), Some(SameSite::Strict));

        let refresh = create_refresh_token_cookie_for(
            "tok-r",
            Environment::Develop,
            SessionCookieScope::HostOnly,
        );
        assert_eq!(refresh.name(), "__Host-rox-refresh-token");
        assert_eq!(refresh.domain(), None);
        assert_eq!(refresh.secure(), Some(true));
        assert_eq!(refresh.http_only(), Some(true));
        assert_eq!(refresh.path(), Some("/"));
        assert_eq!(refresh.same_site(), Some(SameSite::Lax));
    }

    #[test]
    fn clear_legacy_domain_cookies_targets_rox_one_with_zero_max_age() {
        let cleared = clear_legacy_domain_session_cookies_for(Environment::Production);
        assert_eq!(cleared.len(), 2);
        for cookie in &cleared {
            assert_eq!(cookie.domain(), Some("rox.one"));
            assert_eq!(cookie.path(), Some("/"));
            assert_eq!(cookie.max_age(), Some(time::Duration::ZERO));
            assert_eq!(cookie.value(), "");
        }
        assert_eq!(cleared[0].name(), "macro-access-token");
        assert_eq!(cleared[1].name(), "macro-refresh-token");
    }

    #[test]
    fn registration_session_cookie_is_host_only_and_15_minutes() {
        let reg = create_registration_session_cookie_for("reg-123", Environment::Production);
        assert_eq!(reg.name(), "__Host-rox-reg-session");
        assert_eq!(reg.value(), "reg-123");
        assert_eq!(reg.domain(), None);
        assert_eq!(reg.secure(), Some(true));
        assert_eq!(reg.http_only(), Some(true));
        assert_eq!(reg.path(), Some("/"));
        assert_eq!(reg.max_age(), Some(time::Duration::minutes(15)));
        assert_eq!(reg.same_site(), Some(SameSite::Strict));
    }
}
