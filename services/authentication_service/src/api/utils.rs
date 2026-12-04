use crate::api::context::ApiContext;
use crate::config::{FrontendOrigin, self_host_frontend_origin};
use cookie::{Cookie, SameSite};
use email::domain::ports::{FirstInboxProvisionOutcome, FirstInboxProvisioner};
use rand::{Rng, seq::SliceRandom};
use rox_auth::constant::{
    access_token_cookie_names, refresh_token_cookie_names, session_cookie_domain,
};
use rox_env::Environment;
use rox_env_var::maybe_env_vars;
use url::Url;

maybe_env_vars! {
    struct FrontendPort;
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

/// Returns the app URL for a sign-in without a return destination.
pub fn default_redirect_url() -> Url {
    if let Some(origin) = self_host_frontend_origin().expect("frontend origin validated at startup")
    {
        let mut url = origin.clone();
        url.set_path("/app");
        return url;
    }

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
        Environment::Production => "https://rox.one/app".parse().unwrap(),
    }
}

fn same_site() -> SameSite {
    match Environment::new_or_prod() {
        Environment::Production => SameSite::Strict,
        // `app.rox.one` and `my.rox.one` are one site, so Lax still carries the
        // session between them; it costs nothing there and keeps the cookie
        // off third-party requests.
        Environment::Local => SameSite::Lax,
        Environment::Develop => SameSite::None,
    }
}

/// Builds a session cookie with the attributes every session cookie shares:
/// secure, http-only, the environment's `SameSite`/domain, site-wide path and a
/// one-year expiry.
fn session_cookie(name: &'static str, token: &str) -> Cookie<'static> {
    let mut cookie = Cookie::new(name, token.to_owned());
    cookie.set_secure(true);
    cookie.set_http_only(true);
    cookie.set_same_site(same_site());
    if let Some(domain) = session_cookie_domain() {
        cookie.set_domain(domain);
    }
    cookie.set_path("/");
    cookie.set_expires(Some(
        time::OffsetDateTime::now_utc() + time::Duration::days(365),
    ));
    cookie
}

pub fn create_access_token_cookie(token: &str) -> Cookie<'static> {
    session_cookie(access_token_cookie_names().current(), token)
}

pub fn create_refresh_token_cookie(token: &str) -> Cookie<'static> {
    session_cookie(refresh_token_cookie_names().current(), token)
}

/// Expires the pre-rename cookies on rotation or logout only where they are
/// still accepted. Host-only sessions never touch shared-domain cookies.
pub fn expired_legacy_session_cookies() -> Vec<Cookie<'static>> {
    let names = [
        access_token_cookie_names().legacy(),
        refresh_token_cookie_names().legacy(),
    ];
    let expires = Some(time::OffsetDateTime::now_utc());
    names
        .into_iter()
        .flatten()
        .map(|name| {
            let mut cookie = session_cookie(name, "");
            cookie.set_expires(expires);
            cookie
        })
        .collect()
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
    fn session_cookies_have_their_scope_and_browser_security_attributes() {
        let host_only =
            rox_env_var::maybe_read_env("ROX_SESSION_COOKIE_SCOPE").as_deref() == Some("host-only");
        let environment = Environment::new_or_prod();
        let names = if host_only {
            ["__Host-rox-access-token", "__Host-rox-refresh-token"]
        } else {
            match environment {
                Environment::Production => ["rox-access-token", "rox-refresh-token"],
                Environment::Develop => ["dev-rox-access-token", "dev-rox-refresh-token"],
                Environment::Local => ["local-rox-access-token", "local-rox-refresh-token"],
            }
        };
        let same_site = match environment {
            Environment::Production => SameSite::Strict,
            Environment::Develop => SameSite::None,
            Environment::Local => SameSite::Lax,
        };
        let cookies = [
            create_access_token_cookie("access"),
            create_refresh_token_cookie("refresh"),
        ];
        for (cookie, name) in cookies.into_iter().zip(names) {
            assert_eq!(cookie.name(), name);
            assert_eq!(cookie.domain().is_none(), host_only);
            assert_eq!(cookie.path(), Some("/"));
            assert_eq!(cookie.secure(), Some(true));
            assert_eq!(cookie.http_only(), Some(true));
            assert_eq!(cookie.same_site(), Some(same_site));
        }
        assert_eq!(expired_legacy_session_cookies().is_empty(), host_only);
    }
}
