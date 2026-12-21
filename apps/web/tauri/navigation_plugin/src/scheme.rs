use std::ops::Deref;

use serde::{Deserialize, Serialize};
use thiserror::Error;
use url::Url;

/// Canonical OS deep-link URI scheme registered by the native app.
pub const PRIMARY_APP_SCHEME: &str = "rox";

/// Legacy custom URI scheme accepted for backwards compatibility.
pub const LEGACY_APP_SCHEME: &str = "macro";

/// Whether `scheme` is a supported native deep-link URI scheme (`rox` or `macro`).
pub fn is_supported_app_scheme(scheme: &str) -> bool {
    matches!(scheme, PRIMARY_APP_SCHEME | LEGACY_APP_SCHEME)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(transparent)]
#[non_exhaustive]
pub struct RoxScheme(pub Url);

impl RoxScheme {
    /// Normalize a `rox://` or legacy `macro://` deep-link URL into an in-app route URL.
    pub fn new(url: Url) -> Result<Self, SchemeError> {
        if !is_supported_app_scheme(url.scheme()) {
            return Err(SchemeError::InvalidScheme {
                expected: format!("{PRIMARY_APP_SCHEME} or {LEGACY_APP_SCHEME}"),
                found: url.scheme().to_string(),
            });
        }

        let combined = match url.host_str().filter(|host| !host.is_empty()) {
            Some(host) => {
                let tail = url.path().trim_start_matches('/');
                if tail.is_empty() {
                    host.to_string()
                } else {
                    format!("{host}/{tail}")
                }
            }
            None => url.path().trim_start_matches('/').to_string(),
        };

        Self::build_canonical(&combined, url.query(), url.fragment())
    }

    /// Turn an `http(s)` universal link or `tauri://` webview URL into a canonical `RoxScheme`.
    #[tracing::instrument(skip(url), err)]
    pub fn from_url(url: &Url) -> Result<Self, SchemeError> {
        let ("http" | "https" | "tauri") = url.scheme() else {
            return Err(SchemeError::InvalidScheme {
                expected: "http(s) or tauri".to_string(),
                found: url.scheme().to_string(),
            });
        };

        // A webview URL carries its route in the fragment (`tauri://localhost/#/mail`).
        // Any other fragment belongs to the route, like a booking receipt's token.
        let (route, inline_query, fragment) = match url.fragment() {
            Some(route) if route.starts_with('/') => {
                let (route_and_query, nested_fragment) = route
                    .split_once('#')
                    .map_or((route, None), |(head, frag)| (head, Some(frag)));
                let (path_only, frag_query) = route_and_query
                    .split_once('?')
                    .map_or((route_and_query, None), |(p, q)| (p, Some(q)));
                (path_only, frag_query, nested_fragment)
            }
            fragment => (url.path(), None, fragment),
        };

        let query = inline_query.or_else(|| url.query());
        Self::build_canonical(route.trim_start_matches('/'), query, fragment)
    }

    fn build_canonical(
        raw_route: &str,
        query: Option<&str>,
        fragment: Option<&str>,
    ) -> Result<Self, SchemeError> {
        let rest = if let Some(stripped) = raw_route.strip_prefix("app/") {
            stripped
        } else if raw_route == "app" {
            ""
        } else {
            raw_route
        };

        if let Some(kb_tail) = rest.strip_prefix("kb/") {
            if kb_tail.is_empty() {
                return Self::finish_url("kb", query, fragment);
            }
            if kb_tail.contains('/') {
                return Err(SchemeError::InvalidKbRecordId(kb_tail.to_string()));
            }
            let decoded_id = percent_decode_str(kb_tail);
            if decoded_id.trim().is_empty() {
                return Err(SchemeError::InvalidKbRecordId(kb_tail.to_string()));
            }
            let mut inner = format!("{PRIMARY_APP_SCHEME}:///kb").parse::<Url>()?;
            {
                let mut pairs = inner.query_pairs_mut();
                pairs.append_pair("record", decoded_id.trim());
                if let Some(existing_query) = query {
                    for (key, value) in url::form_urlencoded::parse(existing_query.as_bytes()) {
                        if key != "record" {
                            pairs.append_pair(&key, &value);
                        }
                    }
                }
            }
            inner.set_fragment(fragment);
            return Ok(Self(inner));
        }

        Self::finish_url(rest, query, fragment)
    }

    fn finish_url(
        rest: &str,
        query: Option<&str>,
        fragment: Option<&str>,
    ) -> Result<Self, SchemeError> {
        let mut inner = match query.filter(|q| !q.is_empty()) {
            Some(q) => format!("{PRIMARY_APP_SCHEME}:///{rest}?{q}"),
            None => format!("{PRIMARY_APP_SCHEME}:///{rest}"),
        }
        .parse::<Url>()?;
        inner.set_fragment(fragment);
        Ok(Self(inner))
    }
}

fn percent_decode_str(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut idx = 0;
    while idx < bytes.len() {
        if bytes[idx] == b'%'
            && idx + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (hex_val(bytes[idx + 1]), hex_val(bytes[idx + 2]))
        {
            out.push((hi << 4) | lo);
            idx += 3;
            continue;
        }
        out.push(bytes[idx]);
        idx += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| input.to_string())
}

const fn hex_val(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

impl AsRef<str> for RoxScheme {
    fn as_ref(&self) -> &str {
        self.0.as_str()
    }
}

impl Deref for RoxScheme {
    type Target = Url;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

#[derive(Debug, Error)]
pub enum SchemeError {
    #[error("The input url did not have a fragment")]
    MissingPathOrFragment,
    #[error("{0}")]
    Parse(#[from] url::ParseError),
    #[error("Invalid scheme received. Expected {expected}, found {found}")]
    InvalidScheme { expected: String, found: String },
    #[error("Invalid knowledge base item identifier: {0}")]
    InvalidKbRecordId(String),
}
