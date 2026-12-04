use std::{borrow::Cow, sync::LazyLock};

use rox_env::Environment;

/// The name of the cookie that contains the JWT access token
pub static ROX_ACCESS_TOKEN_COOKIE: &str = "rox-access-token";
pub static ROX_REFRESH_TOKEN_COOKIE: &str = "rox-refresh-token";
pub static ROX_REFRESH_TOKEN_HEADER: &str = "x-rox-refresh-token";

/// The pre-rename names accepted during the transition on shared-domain
/// deployments. New sessions never write tokens under these names.
pub static LEGACY_ACCESS_TOKEN_COOKIE: &str = "macro-access-token";
pub static LEGACY_REFRESH_TOKEN_COOKIE: &str = "macro-refresh-token";

/// Cookie names for one token, in read priority order. The legacy name exists
/// only when sessions are shared across `rox.one`.
#[derive(Debug)]
pub struct SessionCookieNames {
    current: Cow<'static, str>,
    legacy: Option<Cow<'static, str>>,
}

impl SessionCookieNames {
    fn host_only(name: &'static str) -> Self {
        Self {
            current: Cow::Borrowed(name),
            legacy: None,
        }
    }

    fn shared(environment: Environment, current: &'static str, legacy: &'static str) -> Self {
        let scoped = |name: &'static str| match environment {
            Environment::Production => Cow::Borrowed(name),
            Environment::Develop => Cow::Owned(format!("dev-{name}")),
            Environment::Local => Cow::Owned(format!("local-{name}")),
        };
        Self {
            current: scoped(current),
            legacy: Some(scoped(legacy)),
        }
    }

    /// The only name to issue for new sessions.
    pub fn current(&self) -> &str {
        &self.current
    }

    /// The pre-rename name to accept and expire on shared-domain deployments.
    pub fn legacy(&self) -> Option<&str> {
        self.legacy.as_deref()
    }

    /// The names to accept on incoming requests, most current first.
    pub fn iter(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.current()).chain(self.legacy())
    }
}

struct SessionCookies {
    access: SessionCookieNames,
    refresh: SessionCookieNames,
    domain: Option<&'static str>,
}

impl SessionCookies {
    fn new(environment: Environment, scope: Option<&str>) -> Self {
        if scope == Some("host-only") {
            return Self {
                access: SessionCookieNames::host_only("__Host-rox-access-token"),
                refresh: SessionCookieNames::host_only("__Host-rox-refresh-token"),
                domain: None,
            };
        }

        Self {
            access: SessionCookieNames::shared(
                environment,
                ROX_ACCESS_TOKEN_COOKIE,
                LEGACY_ACCESS_TOKEN_COOKIE,
            ),
            refresh: SessionCookieNames::shared(
                environment,
                ROX_REFRESH_TOKEN_COOKIE,
                LEGACY_REFRESH_TOKEN_COOKIE,
            ),
            domain: Some(match environment {
                Environment::Local => ".rox.one",
                Environment::Production | Environment::Develop => "rox.one",
            }),
        }
    }
}

static SESSION_COOKIES: LazyLock<SessionCookies> = LazyLock::new(|| {
    let scope = rox_env_var::maybe_read_env("ROX_SESSION_COOKIE_SCOPE");
    SessionCookies::new(Environment::new_or_prod(), scope.as_deref())
});

/// Cookie names for the access token.
pub fn access_token_cookie_names() -> &'static SessionCookieNames {
    &SESSION_COOKIES.access
}

/// Cookie names for the refresh token.
pub fn refresh_token_cookie_names() -> &'static SessionCookieNames {
    &SESSION_COOKIES.refresh
}

/// The domain shared by session cookies, or `None` for host-only cookies.
pub fn session_cookie_domain() -> Option<&'static str> {
    SESSION_COOKIES.domain
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn shared_cookie_names_keep_current_then_legacy_order() {
        for (env, prefix, domain) in [
            (Environment::Production, "", "rox.one"),
            (Environment::Develop, "dev-", "rox.one"),
            (Environment::Local, "local-", ".rox.one"),
        ] {
            let cookies = SessionCookies::new(env, None);
            assert_eq!(cookies.domain, Some(domain));
            assert!(cookies.access.iter().eq([
                format!("{prefix}rox-access-token").as_str(),
                format!("{prefix}macro-access-token").as_str(),
            ]));
            assert!(cookies.refresh.iter().eq([
                format!("{prefix}rox-refresh-token").as_str(),
                format!("{prefix}macro-refresh-token").as_str(),
            ]));
        }
    }

    #[test]
    fn host_only_cookies_exclude_all_shared_names_and_domain() {
        for env in [
            Environment::Production,
            Environment::Develop,
            Environment::Local,
        ] {
            let cookies = SessionCookies::new(env, Some("host-only"));
            assert_eq!(cookies.domain, None);
            assert!(cookies.access.iter().eq(["__Host-rox-access-token"]));
            assert!(cookies.refresh.iter().eq(["__Host-rox-refresh-token"]));
        }
    }
}
