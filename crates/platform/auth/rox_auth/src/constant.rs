use rox_env::Environment;

/// The name of the legacy domain-scoped cookie that contains the JWT access token.
pub static ROX_ACCESS_TOKEN_COOKIE: &str = "macro-access-token";
/// The name of the legacy domain-scoped cookie that contains the refresh token.
pub static ROX_REFRESH_TOKEN_COOKIE: &str = "macro-refresh-token";
pub static ROX_REFRESH_TOKEN_HEADER: &str = "x-macro-refresh-token";

/// Header carrying the shared key for internal service authorization.
pub const INTERNAL_API_KEY_HEADER: &str = "x-internal-auth-key";
/// Header carrying the acting Macro user ID for internal service authorization.
pub const INTERNAL_MACRO_USER_ID_HEADER: &str = "x-internal-macro-user-id";

/// Host-only (`__Host-`) cookie name for the JWT access token (RFC 6265bis: Secure, Path=/, no Domain).
pub static ROX_HOST_ACCESS_TOKEN_COOKIE: &str = "__Host-rox-access-token";
/// Host-only (`__Host-`) cookie name for the refresh token (RFC 6265bis: Secure, Path=/, no Domain).
pub static ROX_HOST_REFRESH_TOKEN_COOKIE: &str = "__Host-rox-refresh-token";
/// Short-lived host-only (`__Host-`) cookie name for the pre-passkey registration session.
pub static ROX_REGISTRATION_SESSION_COOKIE: &str = "__Host-rox-reg-session";
/// Environment variable controlling whether session cookies are host-only (`host-only`) or legacy domain-scoped.
pub static ROX_SESSION_COOKIE_SCOPE_ENV: &str = "ROX_SESSION_COOKIE_SCOPE";

/// Controls how browser session cookies are named, issued, and trusted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionCookieScope {
    /// Strict host-only cookies (`__Host-rox-access-token` / `__Host-rox-refresh-token`)
    /// without a `Domain` attribute. Legacy domain-scoped cookies are never trusted.
    HostOnly,
    /// Legacy domain-scoped cookies (`macro-access-token` / `macro-refresh-token`).
    /// Host-only `__Host-rox-*` cookies are still accepted with priority over legacy cookies.
    Domain,
}

impl SessionCookieScope {
    /// Parses `ROX_SESSION_COOKIE_SCOPE`. Defaults to [`Self::Domain`] when unset.
    pub fn parse(raw: Option<&str>) -> Self {
        match raw.map(str::trim) {
            Some(value)
                if value.eq_ignore_ascii_case("host-only")
                    || value.eq_ignore_ascii_case("host_only")
                    || value.eq_ignore_ascii_case("host") =>
            {
                Self::HostOnly
            }
            _ => Self::Domain,
        }
    }

    /// Reads the active cookie scope from `ROX_SESSION_COOKIE_SCOPE`.
    pub fn from_env() -> Self {
        Self::parse(std::env::var(ROX_SESSION_COOKIE_SCOPE_ENV).ok().as_deref())
    }

    /// Returns `true` when operating in strict host-only cookie mode.
    pub fn is_host_only(self) -> bool {
        matches!(self, Self::HostOnly)
    }
}

/// Legacy domain-scoped access token cookie name for `env`.
pub fn legacy_access_token_cookie_name(env: Environment) -> &'static str {
    match env {
        Environment::Production => ROX_ACCESS_TOKEN_COOKIE,
        Environment::Develop => "dev-macro-access-token",
        Environment::Local => "local-macro-access-token",
    }
}

/// Legacy domain-scoped refresh token cookie name for `env`.
pub fn legacy_refresh_token_cookie_name(env: Environment) -> &'static str {
    match env {
        Environment::Production => ROX_REFRESH_TOKEN_COOKIE,
        Environment::Develop => "dev-macro-refresh-token",
        Environment::Local => "local-macro-refresh-token",
    }
}

/// Access token cookie name for `env` under `scope`.
pub fn access_token_cookie_name_for(env: Environment, scope: SessionCookieScope) -> &'static str {
    match scope {
        SessionCookieScope::HostOnly => ROX_HOST_ACCESS_TOKEN_COOKIE,
        SessionCookieScope::Domain => legacy_access_token_cookie_name(env),
    }
}

/// Refresh token cookie name for `env` under `scope`.
pub fn refresh_token_cookie_name_for(env: Environment, scope: SessionCookieScope) -> &'static str {
    match scope {
        SessionCookieScope::HostOnly => ROX_HOST_REFRESH_TOKEN_COOKIE,
        SessionCookieScope::Domain => legacy_refresh_token_cookie_name(env),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_cookie_scope_parses_host_only_and_defaults_to_domain() {
        assert_eq!(
            SessionCookieScope::parse(Some("host-only")),
            SessionCookieScope::HostOnly
        );
        assert_eq!(
            SessionCookieScope::parse(Some(" HOST-ONLY ")),
            SessionCookieScope::HostOnly
        );
        assert_eq!(
            SessionCookieScope::parse(Some("host_only")),
            SessionCookieScope::HostOnly
        );
        assert_eq!(
            SessionCookieScope::parse(Some("domain")),
            SessionCookieScope::Domain
        );
        assert_eq!(SessionCookieScope::parse(None), SessionCookieScope::Domain);
    }

    #[test]
    fn cookie_names_match_scope_and_environment() {
        assert_eq!(
            access_token_cookie_name_for(Environment::Production, SessionCookieScope::HostOnly),
            "__Host-rox-access-token"
        );
        assert_eq!(
            refresh_token_cookie_name_for(Environment::Production, SessionCookieScope::HostOnly),
            "__Host-rox-refresh-token"
        );
        assert_eq!(
            access_token_cookie_name_for(Environment::Develop, SessionCookieScope::HostOnly),
            "__Host-rox-access-token"
        );
        assert_eq!(
            access_token_cookie_name_for(Environment::Production, SessionCookieScope::Domain),
            "macro-access-token"
        );
        assert_eq!(
            refresh_token_cookie_name_for(Environment::Develop, SessionCookieScope::Domain),
            "dev-macro-refresh-token"
        );
        assert_eq!(ROX_REGISTRATION_SESSION_COOKIE, "__Host-rox-reg-session");
    }
}
