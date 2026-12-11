use axum::{RequestPartsExt, extract::FromRequestParts, http::StatusCode};
use axum_extra::{
    TypedHeader,
    either::Either,
    extract::CookieJar,
    headers::{Authorization, authorization::Bearer},
};
use cookie::Cookie;
use macro_env::Environment;

use crate::constant::{
    MACRO_REFRESH_TOKEN_HEADER, ROX_HOST_ACCESS_TOKEN_COOKIE, ROX_HOST_REFRESH_TOKEN_COOKIE,
    ROX_REGISTRATION_SESSION_COOKIE, SessionCookieScope, legacy_access_token_cookie_name,
    legacy_refresh_token_cookie_name,
};

/// Picks the active access token cookie from `jar` according to `scope`.
///
/// `__Host-rox-access-token` always takes priority over the legacy domain-scoped
/// cookie. In [`SessionCookieScope::HostOnly`], legacy domain cookies are ignored.
pub fn extract_access_token_cookie(
    jar: &CookieJar,
    env: Environment,
    scope: SessionCookieScope,
) -> Option<Cookie<'static>> {
    if let Some(cookie) = jar.get(ROX_HOST_ACCESS_TOKEN_COOKIE) {
        return Some(cookie.clone());
    }
    if scope == SessionCookieScope::Domain {
        return jar.get(legacy_access_token_cookie_name(env)).cloned();
    }
    None
}

/// Picks the active refresh token cookie from `jar` according to `scope`.
///
/// `__Host-rox-refresh-token` always takes priority over the legacy domain-scoped
/// cookie. In [`SessionCookieScope::HostOnly`], legacy domain cookies are ignored.
pub fn extract_refresh_token_cookie(
    jar: &CookieJar,
    env: Environment,
    scope: SessionCookieScope,
) -> Option<Cookie<'static>> {
    if let Some(cookie) = jar.get(ROX_HOST_REFRESH_TOKEN_COOKIE) {
        return Some(cookie.clone());
    }
    if scope == SessionCookieScope::Domain {
        return jar.get(legacy_refresh_token_cookie_name(env)).cloned();
    }
    None
}

/// Extracts the short-lived pre-passkey registration session cookie (`__Host-rox-reg-session`).
pub fn extract_registration_session_cookie(jar: &CookieJar) -> Option<Cookie<'static>> {
    jar.get(ROX_REGISTRATION_SESSION_COOKIE).cloned()
}

/// Extracts the access token from a cookie. Returns `UNAUTHORIZED` if the cookie is missing.
pub struct AccessTokenCookieExtractor(pub Cookie<'static>);

impl<S> FromRequestParts<S> for AccessTokenCookieExtractor
where
    S: Send + Sync,
{
    type Rejection = StatusCode;

    async fn from_request_parts(
        parts: &mut axum::http::request::Parts,
        _state: &S,
    ) -> Result<Self, Self::Rejection> {
        let jar: CookieJar = parts.extract().await.expect("This extractor is infallible");
        match extract_access_token_cookie(
            &jar,
            Environment::new_or_prod(),
            SessionCookieScope::from_env(),
        ) {
            Some(c) => Ok(Self(c)),
            None => Err(StatusCode::UNAUTHORIZED),
        }
    }
}
/// Extracts the refresh token from a cookie. Returns `UNAUTHORIZED` if the cookie is missing.
pub struct RefreshTokenCookieExtractor(pub Cookie<'static>);

impl<S> FromRequestParts<S> for RefreshTokenCookieExtractor
where
    S: Send + Sync,
{
    type Rejection = StatusCode;

    async fn from_request_parts(
        parts: &mut axum::http::request::Parts,
        _state: &S,
    ) -> Result<Self, Self::Rejection> {
        let jar: CookieJar = parts.extract().await.expect("This extractor is infallible");
        match extract_refresh_token_cookie(
            &jar,
            Environment::new_or_prod(),
            SessionCookieScope::from_env(),
        ) {
            Some(c) => Ok(Self(c)),
            None => Err(StatusCode::UNAUTHORIZED),
        }
    }
}

/// The request's bearer, else its access-token cookie (the last one, as
/// cookie jars keep it), read from the shared parse
/// ([`crate::credential::access_token_sources`]) so every reader decodes them
/// alike. Like it always has, it reads neither the query nor any other
/// credential header: the agent scope check reads every token the request
/// carries, so reading one here gives nothing away. Returns `UNAUTHORIZED`
/// if neither is present.
pub enum AccessTokenExtractor {
    Header(TypedHeader<Authorization<Bearer>>),
    Cookie(AccessTokenCookieExtractor),
}

impl AsRef<str> for AccessTokenExtractor {
    fn as_ref(&self) -> &str {
        match self {
            AccessTokenExtractor::Header(typed_header) => typed_header.token(),
            AccessTokenExtractor::Cookie(access_token_cookie_extractor) => {
                access_token_cookie_extractor.0.value_trimmed()
            }
        }
    }
}

impl<S> FromRequestParts<S> for AccessTokenExtractor
where
    S: Send + Sync,
{
    type Rejection = StatusCode;

    async fn from_request_parts(
        parts: &mut axum::http::request::Parts,
        _state: &S,
    ) -> Result<Self, Self::Rejection> {
        let sources = crate::credential::access_token_sources(parts);
        if let Some(token) = sources.bearer {
            return Ok(Self::Header(TypedHeader(
                Authorization::bearer(&token).map_err(|_| StatusCode::UNAUTHORIZED)?,
            )));
        }
        let token = sources.cookie.ok_or(StatusCode::UNAUTHORIZED)?;
        Ok(Self::Cookie(AccessTokenCookieExtractor(Cookie::new(
            crate::credential::access_token_cookie_name(),
            token,
        ))))
    }
}

/// Extracts the refresh token from a custom header. Returns `BAD_REQUEST` if the header is missing.
pub struct RefreshTokenHeaderExtractor(pub String);

impl<S> FromRequestParts<S> for RefreshTokenHeaderExtractor
where
    S: Send + Sync,
{
    type Rejection = StatusCode;

    async fn from_request_parts(
        parts: &mut axum::http::request::Parts,
        _state: &S,
    ) -> Result<Self, Self::Rejection> {
        let Some(header) = parts
            .headers
            .get(MACRO_REFRESH_TOKEN_HEADER)
            .and_then(|h| h.to_str().ok())
        else {
            return Err(StatusCode::BAD_REQUEST);
        };
        Ok(Self(header.to_string()))
    }
}

/// Extracts the refresh token from either a custom header or a cookie.
/// Returns `UNAUTHORIZED` if neither source provides a token.
pub enum RefreshTokenExtractor {
    Header(RefreshTokenHeaderExtractor),
    Cookie(RefreshTokenCookieExtractor),
}

impl AsRef<str> for RefreshTokenExtractor {
    fn as_ref(&self) -> &str {
        match self {
            RefreshTokenExtractor::Header(refresh_token_header_extractor) => {
                &refresh_token_header_extractor.0
            }
            RefreshTokenExtractor::Cookie(refresh_token_cookie_extractor) => {
                refresh_token_cookie_extractor.0.value_trimmed()
            }
        }
    }
}

impl<S> FromRequestParts<S> for RefreshTokenExtractor
where
    S: Send + Sync,
{
    type Rejection = StatusCode;

    async fn from_request_parts(
        parts: &mut axum::http::request::Parts,
        _state: &S,
    ) -> Result<Self, Self::Rejection> {
        let either: Either<RefreshTokenHeaderExtractor, RefreshTokenCookieExtractor> =
            parts.extract().await?;
        Ok(match either {
            Either::E1(l) => Self::Header(l),
            Either::E2(r) => Self::Cookie(r),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::{HeaderMap, header};

    fn jar_from_cookie_header(value: &str) -> CookieJar {
        let mut headers = HeaderMap::new();
        headers.insert(header::COOKIE, value.parse().unwrap());
        CookieJar::from_headers(&headers)
    }

    #[test]
    fn host_only_extractors_ignore_legacy_domain_cookies() {
        let jar = jar_from_cookie_header("macro-access-token=old-a; macro-refresh-token=old-r");
        assert!(
            extract_access_token_cookie(
                &jar,
                Environment::Production,
                SessionCookieScope::HostOnly
            )
            .is_none()
        );
        assert!(
            extract_refresh_token_cookie(
                &jar,
                Environment::Production,
                SessionCookieScope::HostOnly
            )
            .is_none()
        );

        let jar_both = jar_from_cookie_header(
            "macro-access-token=old-a; __Host-rox-access-token=new-a; macro-refresh-token=old-r; __Host-rox-refresh-token=new-r",
        );
        assert_eq!(
            extract_access_token_cookie(
                &jar_both,
                Environment::Production,
                SessionCookieScope::HostOnly,
            )
            .map(|c| c.value().to_owned()),
            Some("new-a".to_owned())
        );
        assert_eq!(
            extract_refresh_token_cookie(
                &jar_both,
                Environment::Production,
                SessionCookieScope::HostOnly,
            )
            .map(|c| c.value().to_owned()),
            Some("new-r".to_owned())
        );
    }

    #[test]
    fn domain_extractors_prefer_host_cookies_over_legacy() {
        let jar = jar_from_cookie_header(
            "__Host-rox-access-token=new-a; macro-access-token=old-a; __Host-rox-refresh-token=new-r; macro-refresh-token=old-r",
        );
        assert_eq!(
            extract_access_token_cookie(&jar, Environment::Production, SessionCookieScope::Domain)
                .map(|c| c.value().to_owned()),
            Some("new-a".to_owned())
        );
        assert_eq!(
            extract_refresh_token_cookie(&jar, Environment::Production, SessionCookieScope::Domain)
                .map(|c| c.value().to_owned()),
            Some("new-r".to_owned())
        );
    }
}
