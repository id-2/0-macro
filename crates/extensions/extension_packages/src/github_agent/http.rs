//! Real GitHub REST API HTTP adapter (no `gh` CLI spawning).
//!
//! Enforces HTTPS-only URLs and SSRF host validation at the [`HttpTransport`]
//! boundary. Production builds never open raw plaintext `std::net::TcpStream`
//! sockets; [`UnavailableTlsTransport`] returns an explicit typed
//! `tls_transport_unavailable` error when no TLS transport is injected.

use super::PackageError;
use super::store::{CachedItem, ItemKind};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::net::{Ipv4Addr, Ipv6Addr};
use std::str::FromStr;

#[derive(Clone, Debug)]
pub struct HttpRequest {
    pub method: String,
    pub url: String,
    pub headers: BTreeMap<String, String>,
    pub body: Option<String>,
}

#[derive(Clone, Debug)]
pub struct HttpResponse {
    pub status: u16,
    pub headers: BTreeMap<String, String>,
    pub body: String,
}

pub trait HttpTransport {
    fn send(&self, req: HttpRequest) -> Result<HttpResponse, PackageError>;
}

/// Validates that `url` uses `https://`, contains no userinfo/control chars,
/// and does not target loopback, RFC1918 private, link-local, unspecified,
/// CGNAT, multicast, or cloud metadata hosts.
pub fn validate_https_url(url: &str) -> Result<String, PackageError> {
    if url.is_empty()
        || url
            .chars()
            .any(|c| c.is_ascii_control() || c.is_whitespace())
    {
        return Err(PackageError::new(
            "invalid_url",
            "URL must not be empty or contain whitespace or control characters",
        ));
    }

    let Some(scheme_sep) = url.find("://") else {
        return Err(PackageError::new(
            "https_required",
            "URL must use https://",
        ));
    };
    let scheme = &url[..scheme_sep];
    if !scheme.eq_ignore_ascii_case("https") {
        return Err(PackageError::new(
            "https_required",
            "only https:// URLs are permitted",
        ));
    }

    let rest = &url[scheme_sep + 3..];
    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..authority_end];
    if authority.is_empty() {
        return Err(PackageError::new("invalid_url", "missing host in URL"));
    }
    if authority.contains('@') {
        return Err(PackageError::new(
            "invalid_url",
            "URL must not contain embedded userinfo",
        ));
    }

    let raw_host = if let Some(after_open) = authority.strip_prefix('[') {
        let Some(close_idx) = after_open.find(']') else {
            return Err(PackageError::new(
                "invalid_url",
                "malformed IPv6 literal in URL",
            ));
        };
        let ipv6_str = &after_open[..close_idx];
        let trailing = &after_open[close_idx + 1..];
        if !trailing.is_empty() {
            let Some(port_str) = trailing.strip_prefix(':') else {
                return Err(PackageError::new(
                    "invalid_url",
                    "malformed port after IPv6 literal",
                ));
            };
            validate_port(port_str)?;
        }
        let ipv6 = Ipv6Addr::from_str(ipv6_str)
            .map_err(|_| PackageError::new("invalid_url", "invalid IPv6 literal"))?;
        if is_blocked_ipv6(ipv6) {
            return Err(PackageError::new(
                "ssrf_blocked",
                "IPv6 target is not permitted",
            ));
        }
        ipv6.to_string()
    } else {
        let (host_part, port_part) = match authority.split_once(':') {
            Some((h, p)) => {
                if p.contains(':') {
                    return Err(PackageError::new(
                        "invalid_url",
                        "malformed host or port in URL",
                    ));
                }
                (h, Some(p))
            }
            None => (authority, None),
        };
        if let Some(p) = port_part {
            validate_port(p)?;
        }
        let normalized = host_part.trim_end_matches('.').to_ascii_lowercase();
        if normalized.is_empty() {
            return Err(PackageError::new("invalid_url", "missing host in URL"));
        }
        if is_blocked_hostname(&normalized) {
            return Err(PackageError::new(
                "ssrf_blocked",
                format!("host {normalized} is not permitted"),
            ));
        }
        if let Ok(ipv4) = Ipv4Addr::from_str(&normalized) {
            if is_blocked_ipv4(ipv4) {
                return Err(PackageError::new(
                    "ssrf_blocked",
                    format!("IPv4 target {ipv4} is not permitted"),
                ));
            }
        } else if looks_like_obfuscated_ipv4(&normalized) {
            return Err(PackageError::new(
                "ssrf_blocked",
                "non-canonical numeric IPv4 host is not permitted",
            ));
        }
        normalized
    };

    Ok(raw_host)
}

fn validate_port(port: &str) -> Result<u16, PackageError> {
    if port.is_empty() || !port.bytes().all(|b| b.is_ascii_digit()) {
        return Err(PackageError::new("invalid_url", "invalid port in URL"));
    }
    let parsed = port
        .parse::<u16>()
        .map_err(|_| PackageError::new("invalid_url", "port out of range"))?;
    if parsed == 0 {
        return Err(PackageError::new("invalid_url", "port must be nonzero"));
    }
    Ok(parsed)
}

fn is_blocked_hostname(host: &str) -> bool {
    matches!(
        host,
        "localhost"
            | "metadata"
            | "metadata.google.internal"
            | "metadata.goog"
            | "metadata.azure.internal"
            | "instance-data"
    ) || host.ends_with(".localhost")
        || host.ends_with(".local")
}

fn is_blocked_ipv4(ip: Ipv4Addr) -> bool {
    let o = ip.octets();
    ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_broadcast()
        || ip.is_multicast()
        || o[0] == 0
        || (o[0] == 100 && (o[1] & 0xc0) == 64)
}

fn is_blocked_ipv6(ip: Ipv6Addr) -> bool {
    let s = ip.segments();
    if let Some(mapped) = ip.to_ipv4_mapped() {
        return is_blocked_ipv4(mapped);
    }
    ip.is_loopback()
        || ip.is_unspecified()
        || ip.is_multicast()
        || (s[0] & 0xffc0) == 0xfe80
        || (s[0] & 0xfe00) == 0xfc00
}

fn looks_like_obfuscated_ipv4(host: &str) -> bool {
    if host.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
        return true;
    }
    let mut parts = host.split('.');
    parts.any(|p| p.starts_with("0x")) && host.bytes().all(|b| b.is_ascii_hexdigit() || b == b'x' || b == b'.')
}

/// Validates HTTPS and SSRF rules before delegating to `transport`.
pub fn send_https<T: HttpTransport>(
    transport: &T,
    req: HttpRequest,
) -> Result<HttpResponse, PackageError> {
    validate_https_url(&req.url)?;
    transport.send(req)
}

/// Default production transport when no host TLS HTTP client is injected.
/// Validates HTTPS and SSRF constraints and always returns an explicit
/// `tls_transport_unavailable` error instead of using unencrypted sockets.
#[derive(Clone, Debug, Default)]
pub struct UnavailableTlsTransport;

impl HttpTransport for UnavailableTlsTransport {
    fn send(&self, req: HttpRequest) -> Result<HttpResponse, PackageError> {
        validate_https_url(&req.url)?;
        Err(PackageError::new(
            "tls_transport_unavailable",
            "no TLS HTTP transport is configured for outbound HTTPS requests",
        ))
    }
}

/// Wrapper enforcing [`validate_https_url`] around any [`HttpTransport`].
#[derive(Clone, Debug)]
pub struct HttpsOnlyTransport<T: HttpTransport>(pub T);

impl<T: HttpTransport> HttpTransport for HttpsOnlyTransport<T> {
    fn send(&self, req: HttpRequest) -> Result<HttpResponse, PackageError> {
        send_https(&self.0, req)
    }
}

#[cfg(test)]
pub mod loopback_test_http {
    use super::{HttpRequest, HttpResponse, HttpTransport, PackageError};
    use std::collections::BTreeMap;
    use std::io::{Read, Write};
    use std::net::TcpStream;
    use std::time::Duration;

    /// Plaintext HTTP/1.1 client gated strictly under `#[cfg(test)]` for loopback fixtures.
    #[derive(Clone, Debug, Default)]
    pub struct LoopbackTcpHttpTransport;

    pub fn format_http_request(req: &HttpRequest) -> Result<(String, String), PackageError> {
        let stripped = req
            .url
            .strip_prefix("http://")
            .or_else(|| req.url.strip_prefix("https://"))
            .ok_or_else(|| PackageError::new("invalid_url", "unsupported scheme"))?;
        let (host_port, path) = match stripped.find('/') {
            Some(idx) => (&stripped[..idx], &stripped[idx..]),
            None => (stripped, "/"),
        };
        let body_str = req.body.as_deref().unwrap_or("");
        let mut raw = format!(
            "{} {} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\n",
            req.method, path, host_port
        );
        for (k, v) in &req.headers {
            raw.push_str(&format!("{k}: {v}\r\n"));
        }
        if !body_str.is_empty() {
            raw.push_str(&format!("Content-Length: {}\r\n", body_str.len()));
        }
        raw.push_str("\r\n");
        raw.push_str(body_str);
        Ok((host_port.to_owned(), raw))
    }

    pub fn parse_http_response(raw: &str) -> Result<HttpResponse, PackageError> {
        let (head, body) = raw
            .split_once("\r\n\r\n")
            .ok_or_else(|| PackageError::new("upstream_unavailable", "malformed HTTP response"))?;
        let mut lines = head.lines();
        let status_line = lines
            .next()
            .ok_or_else(|| PackageError::new("upstream_unavailable", "missing status line"))?;
        let status = status_line
            .split_whitespace()
            .nth(1)
            .and_then(|s| s.parse::<u16>().ok())
            .ok_or_else(|| PackageError::new("upstream_unavailable", "invalid status code"))?;
        let mut headers = BTreeMap::new();
        for line in lines {
            if let Some((k, v)) = line.split_once(':') {
                headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_owned());
            }
        }
        Ok(HttpResponse {
            status,
            headers,
            body: body.to_owned(),
        })
    }

    impl HttpTransport for LoopbackTcpHttpTransport {
        fn send(&self, req: HttpRequest) -> Result<HttpResponse, PackageError> {
            let (host_port, raw) = format_http_request(&req)?;
            let host_only = host_port
                .split(':')
                .next()
                .unwrap_or("")
                .to_ascii_lowercase();
            if host_only != "127.0.0.1" && host_only != "localhost" {
                return Err(PackageError::new(
                    "ssrf_blocked",
                    "test TCP transport permits loopback targets only",
                ));
            }
            let mut stream = TcpStream::connect(&host_port).map_err(|e| {
                PackageError::new("upstream_unavailable", format!("connect failed: {e}"))
            })?;
            let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
            let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
            stream.write_all(raw.as_bytes()).map_err(|e| {
                PackageError::new("upstream_unavailable", format!("write failed: {e}"))
            })?;
            let mut response_buf = String::new();
            stream.read_to_string(&mut response_buf).map_err(|e| {
                PackageError::new("upstream_unavailable", format!("read failed: {e}"))
            })?;
            parse_http_response(&response_buf)
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PullDetail {
    pub number: u64,
    pub title: String,
    pub state: String,
    pub body: String,
    pub html_url: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PullFile {
    pub filename: String,
    pub status: String,
    pub additions: u64,
    pub deletions: u64,
    pub patch: String,
}

#[derive(Clone, Debug)]
pub struct GithubClient<T: HttpTransport> {
    pub base_url: String,
    pub token: String,
    pub transport: T,
}

impl<T: HttpTransport> GithubClient<T> {
    pub fn new(base_url: impl Into<String>, token: impl Into<String>, transport: T) -> Self {
        Self {
            base_url: base_url.into().trim_end_matches('/').to_owned(),
            token: token.into(),
            transport,
        }
    }

    fn get_json(&self, path: &str) -> Result<Value, PackageError> {
        let mut headers = BTreeMap::new();
        headers.insert(
            "Accept".to_owned(),
            "application/vnd.github+json".to_owned(),
        );
        headers.insert("User-Agent".to_owned(), "rox-github-agent/0.1.3".to_owned());
        if !self.token.is_empty() {
            headers.insert("Authorization".to_owned(), format!("Bearer {}", self.token));
        }
        let resp = send_https(
            &self.transport,
            HttpRequest {
                method: "GET".to_owned(),
                url: format!("{}{}", self.base_url, path),
                headers,
                body: None,
            },
        )?;
        match resp.status {
            200..=299 => serde_json::from_str(&resp.body).map_err(|e| {
                PackageError::new("upstream_unavailable", format!("invalid GitHub JSON: {e}"))
            }),
            401 | 403
                if resp
                    .headers
                    .get("x-ratelimit-remaining")
                    .map(String::as_str)
                    == Some("0") =>
            {
                Err(PackageError::new(
                    "rate_limited",
                    "GitHub API rate limit exceeded",
                ))
            }
            401 => Err(PackageError::new(
                "github_not_linked",
                "GitHub authentication required",
            )),
            403 => Err(PackageError::new(
                "forbidden",
                "GitHub refused access to repository",
            )),
            404 => Err(PackageError::new(
                "item_not_found",
                "GitHub item or repository not found",
            )),
            429 => Err(PackageError::new(
                "rate_limited",
                "GitHub API rate limit exceeded",
            )),
            code => Err(PackageError::new(
                "upstream_unavailable",
                format!("GitHub returned HTTP {code}"),
            )),
        }
    }

    pub fn list_repo_items(
        &self,
        repo: &str,
        include_issues: bool,
        include_prs: bool,
        synced_at: i64,
    ) -> Result<Vec<CachedItem>, PackageError> {
        let val = self.get_json(&format!("/repos/{repo}/issues?state=all&per_page=100"))?;
        let arr = val
            .as_array()
            .ok_or_else(|| PackageError::new("upstream_unavailable", "expected array of items"))?;
        let mut out = Vec::new();
        for row in arr {
            let is_pr = row.get("pull_request").is_some();
            if is_pr && !include_prs {
                continue;
            }
            if !is_pr && !include_issues {
                continue;
            }
            let labels = row
                .get("labels")
                .and_then(Value::as_array)
                .map(|ls| {
                    ls.iter()
                        .filter_map(|l| l.get("name").and_then(Value::as_str).map(str::to_owned))
                        .collect()
                })
                .unwrap_or_default();
            out.push(CachedItem {
                repo: repo.to_owned(),
                kind: if is_pr { ItemKind::Pr } else { ItemKind::Issue },
                number: row.get("number").and_then(Value::as_u64).unwrap_or(0),
                title: row
                    .get("title")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned(),
                state: row
                    .get("state")
                    .and_then(Value::as_str)
                    .unwrap_or("open")
                    .to_owned(),
                labels,
                html_url: row
                    .get("html_url")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned(),
                updated_at: row
                    .get("updated_at")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned(),
                synced_at,
            });
        }
        Ok(out)
    }

    pub fn get_pull(&self, repo: &str, number: u64) -> Result<PullDetail, PackageError> {
        let val = self.get_json(&format!("/repos/{repo}/pulls/{number}"))?;
        Ok(PullDetail {
            number: val.get("number").and_then(Value::as_u64).unwrap_or(number),
            title: val
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned(),
            state: val
                .get("state")
                .and_then(Value::as_str)
                .unwrap_or("open")
                .to_owned(),
            body: val
                .get("body")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned(),
            html_url: val
                .get("html_url")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned(),
        })
    }

    pub fn get_pull_or_issue(&self, repo: &str, number: u64) -> Result<Value, PackageError> {
        let issue = self.get_json(&format!("/repos/{repo}/issues/{number}"))?;
        if issue.get("pull_request").is_some() {
            let files = self.list_pull_files(repo, number)?;
            return Ok(serde_json::json!({
                "kind": "pr",
                "repo": repo,
                "number": number,
                "title": issue.get("title").and_then(Value::as_str).unwrap_or(""),
                "state": issue.get("state").and_then(Value::as_str).unwrap_or("open"),
                "body": issue.get("body").and_then(Value::as_str).unwrap_or(""),
                "files": files,
            }));
        }
        Ok(serde_json::json!({
            "kind": "issue",
            "repo": repo,
            "number": number,
            "title": issue.get("title").and_then(Value::as_str).unwrap_or(""),
            "state": issue.get("state").and_then(Value::as_str).unwrap_or("open"),
            "body": issue.get("body").and_then(Value::as_str).unwrap_or(""),
        }))
    }

    pub fn list_pull_files(&self, repo: &str, number: u64) -> Result<Vec<PullFile>, PackageError> {
        let val = self.get_json(&format!("/repos/{repo}/pulls/{number}/files"))?;
        let arr = val
            .as_array()
            .ok_or_else(|| PackageError::new("upstream_unavailable", "expected array of files"))?;
        Ok(arr
            .iter()
            .map(|f| PullFile {
                filename: f
                    .get("filename")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned(),
                status: f
                    .get("status")
                    .and_then(Value::as_str)
                    .unwrap_or("modified")
                    .to_owned(),
                additions: f.get("additions").and_then(Value::as_u64).unwrap_or(0),
                deletions: f.get("deletions").and_then(Value::as_u64).unwrap_or(0),
                patch: f
                    .get("patch")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned(),
            })
            .collect())
    }
}
