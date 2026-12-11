//! Server-form validation and host allowlist rules for `rox.connections.manager`.
//!
//! Adapted from DeepSeek Harness `@deepseek-ai/dsh-client-ui-connectors`
//! (`packages/experimental/client-ui-connectors/src/server-form.ts`, rev
//! `da0d9842537f4ce472691d53ad9467eaa5a0b0a8`, MIT, Copyright (c) 2026 DeepSeek).
//! See `extensions/rox.connections.manager/NOTICE`.

use std::collections::BTreeSet;
use std::net::IpAddr;

use serde::{Deserialize, Serialize};

/// Reserved key that the upstream DSH loader evaluated as JS; rejected here too.
pub const EXPRESSION_KEY: &str = "__jsExpr";

/// Authentication mode supported by Rox remote MCP connections.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AuthKind {
    #[default]
    None,
    Oauth,
    Token,
}

/// Transport kind; `stdio` is accepted in the input enum only so we return a
/// clear `StdioUnsupported` validation problem instead of a generic decode error.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TransportKind {
    #[default]
    StreamableHttp,
    Stdio,
}

/// One custom header row in a server draft.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftHeader {
    pub key: String,
    pub value: String,
    #[serde(default)]
    pub secret: bool,
    #[serde(default)]
    pub secret_ref: Option<String>,
}

/// Editable server draft before saving into the core `mcp_servers` store.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerDraft {
    pub name: String,
    #[serde(default)]
    pub transport: TransportKind,
    pub url: String,
    #[serde(default)]
    pub headers: Vec<DraftHeader>,
    #[serde(default)]
    pub auth: AuthKind,
    #[serde(default)]
    pub token: String,
    #[serde(default)]
    pub token_ref: Option<String>,
    #[serde(default)]
    pub client_id: String,
    #[serde(default)]
    pub scope: String,
}

/// Reason a server draft cannot be saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DraftProblem {
    NameInvalid,
    NameTaken,
    NameOauth,
    StdioUnsupported,
    UrlInvalid,
    HostNotAllowed,
    RowKeyMissing,
    RowKeyReserved,
    RowKeyDuplicate,
    RowSecretMissing,
    TokenMissing,
    AuthorizationHeader,
}

/// Network address policy enforced before any save or outbound probe.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddressPolicy {
    /// Production Rox address guard: rejects HTTP (non-HTTPS), IP literals,
    /// loopback, link-local, and RFC1918 private hosts.
    Production,
    /// Local contract-test policy: permits `http://127.0.0.1:<port>/...` ONLY
    /// when `127.0.0.1` is explicitly listed in `allowed_hosts`.
    LocalTest,
}

/// Normalize server/field names to a collision-detecting reference key
/// (ported from DSH `credentialRef`).
pub fn credential_ref(server: &str, field: &str) -> String {
    let raw = format!("MCP_{server}_{field}");
    raw.chars()
        .map(|c| {
            let up = c.to_ascii_uppercase();
            if up.is_ascii_alphanumeric() || up == '_' {
                up
            } else {
                '_'
            }
        })
        .collect()
}

/// Check `^[A-Za-z0-9_-]{1,32}$` (ported from DSH `SERVER_NAME`).
pub fn is_valid_server_name(name: &str) -> bool {
    let len = name.len();
    (1..=32).contains(&len)
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// Check `^[a-z][a-z0-9-]*$` (ported from DSH `OAUTH_NAME`).
pub fn is_valid_oauth_name(name: &str) -> bool {
    let mut bytes = name.bytes();
    let Some(first) = bytes.next() else {
        return false;
    };
    first.is_ascii_lowercase()
        && bytes.all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// Extract `(scheme, host)` from an HTTP(S) URL without allowing userinfo or spaces.
pub fn parse_http_url(raw: &str) -> Option<(&str, String)> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_whitespace) {
        return None;
    }
    let (scheme, rest) = if let Some(r) = trimmed.strip_prefix("https://") {
        ("https", r)
    } else {
        let r = trimmed.strip_prefix("http://")?;
        ("http", r)
    };
    let authority = rest.split(['/', '?', '#']).next()?;
    if authority.is_empty() || authority.contains('@') {
        return None;
    }
    let host_part = if let Some(bracketed) = authority.strip_prefix('[') {
        let end = bracketed.find(']')?;
        let ip = &bracketed[..end];
        let after = &bracketed[end + 1..];
        if !after.is_empty() {
            let port_str = after.strip_prefix(':')?;
            let port: u16 = port_str.parse().ok()?;
            if port == 0 {
                return None;
            }
        }
        ip.to_ascii_lowercase()
    } else {
        let (host, port_opt) = match authority.rsplit_once(':') {
            Some((h, p)) => (h, Some(p)),
            None => (authority, None),
        };
        if let Some(p) = port_opt {
            let port: u16 = p.parse().ok()?;
            if port == 0 {
                return None;
            }
        }
        host.to_ascii_lowercase()
    };
    if host_part.is_empty() || host_part.starts_with('.') || host_part.ends_with('.') {
        return None;
    }
    Some((scheme, host_part))
}

/// True when `host` matches one allowlist pattern (`exact.host` or `*.example.com`).
pub fn host_matches_pattern(host: &str, pattern: &str) -> bool {
    let host = host.trim().to_ascii_lowercase();
    let pat = pattern.trim().to_ascii_lowercase();
    if pat.is_empty() {
        return false;
    }
    if let Some(suffix) = pat.strip_prefix("*.") {
        // One level of subdomain only, matching `HostPattern` in extension_manifest.
        if let Some(prefix) = host.strip_suffix(&format!(".{suffix}")) {
            !prefix.is_empty() && !prefix.contains('.')
        } else {
            false
        }
    } else {
        host == pat
    }
}

/// Check whether a URL passes Rox address protection and the organization's `allowedHosts`.
pub fn check_url_allowed(
    raw_url: &str,
    allowed_hosts: &[String],
    policy: AddressPolicy,
) -> Result<String, DraftProblem> {
    let Some((scheme, host)) = parse_http_url(raw_url) else {
        return Err(DraftProblem::UrlInvalid);
    };

    let is_ip_literal = host.parse::<IpAddr>().is_ok();
    match policy {
        AddressPolicy::Production => {
            if scheme != "https" {
                return Err(DraftProblem::HostNotAllowed);
            }
            if is_ip_literal
                || host == "localhost"
                || host.ends_with(".localhost")
                || host.ends_with(".local")
                || host.ends_with(".internal")
            {
                return Err(DraftProblem::HostNotAllowed);
            }
            if !allowed_hosts.is_empty()
                && !allowed_hosts.iter().any(|p| host_matches_pattern(&host, p))
            {
                return Err(DraftProblem::HostNotAllowed);
            }
        }
        AddressPolicy::LocalTest => {
            if scheme == "http" && host != "127.0.0.1" {
                return Err(DraftProblem::HostNotAllowed);
            }
            if is_ip_literal && host != "127.0.0.1" {
                return Err(DraftProblem::HostNotAllowed);
            }
            if !allowed_hosts.is_empty()
                && !allowed_hosts.iter().any(|p| host_matches_pattern(&host, p))
            {
                return Err(DraftProblem::HostNotAllowed);
            }
        }
    }

    Ok(host)
}

/// Validate a draft before saving. Returns every problem found (empty = valid).
pub fn validate_draft(
    draft: &ServerDraft,
    taken_names: &[String],
    allowed_hosts: &[String],
    policy: AddressPolicy,
) -> Vec<DraftProblem> {
    let mut problems = Vec::new();

    if !is_valid_server_name(&draft.name) {
        problems.push(DraftProblem::NameInvalid);
    } else if taken_names
        .iter()
        .any(|other| credential_ref(other, "") == credential_ref(&draft.name, ""))
    {
        problems.push(DraftProblem::NameTaken);
    }

    if draft.transport == TransportKind::Stdio {
        problems.push(DraftProblem::StdioUnsupported);
        return problems;
    }

    if draft.headers.iter().any(|row| row.key.trim().is_empty()) {
        problems.push(DraftProblem::RowKeyMissing);
    }
    if draft
        .headers
        .iter()
        .any(|row| row.key.trim() == EXPRESSION_KEY)
    {
        problems.push(DraftProblem::RowKeyReserved);
    }

    let mut seen_keys = BTreeSet::new();
    let mut seen_refs = BTreeSet::new();
    let mut dup = false;
    for row in &draft.headers {
        let norm_key = credential_ref("", row.key.trim());
        if !seen_keys.insert(norm_key) {
            dup = true;
        }
        if row.secret {
            let r = row.secret_ref.clone().unwrap_or_else(|| {
                credential_ref(&draft.name, &format!("HEADER_{}", row.key.trim()))
            });
            if !seen_refs.insert(r) {
                dup = true;
            }
        }
    }
    if draft.auth == AuthKind::Token {
        let r = draft
            .token_ref
            .clone()
            .unwrap_or_else(|| credential_ref(&draft.name, "TOKEN"));
        if !seen_refs.insert(r) {
            dup = true;
        }
    }
    if dup {
        problems.push(DraftProblem::RowKeyDuplicate);
    }

    if draft
        .headers
        .iter()
        .any(|row| row.secret && row.value.is_empty() && row.secret_ref.is_none())
    {
        problems.push(DraftProblem::RowSecretMissing);
    }

    if let Err(err) = check_url_allowed(&draft.url, allowed_hosts, policy) {
        problems.push(err);
    }

    if draft.auth == AuthKind::Token && draft.token.is_empty() && draft.token_ref.is_none() {
        problems.push(DraftProblem::TokenMissing);
    }

    if draft.auth == AuthKind::Oauth
        && is_valid_server_name(&draft.name)
        && !is_valid_oauth_name(&draft.name)
    {
        problems.push(DraftProblem::NameOauth);
    }

    if draft.auth != AuthKind::None
        && draft
            .headers
            .iter()
            .any(|row| row.key.trim().eq_ignore_ascii_case("authorization"))
    {
        problems.push(DraftProblem::AuthorizationHeader);
    }

    problems
}
