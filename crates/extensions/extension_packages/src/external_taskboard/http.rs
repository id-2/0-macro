//! HTTP transport, host allowlist/SSRF guard, and Jira origin validation for B19.

use super::PackageError;
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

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

/// Real HTTP/1.1 client over `std::net::TcpStream` for local contract tests.
#[derive(Clone, Debug, Default)]
pub struct TcpHttpTransport;

pub fn format_http_request(req: &HttpRequest) -> Result<(String, String), PackageError> {
    let stripped = req
        .url
        .strip_prefix("http://")
        .or_else(|| req.url.strip_prefix("https://"))
        .ok_or_else(|| PackageError::new("upstream_unavailable", "unsupported scheme"))?;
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

pub fn parse_http_response(response_buf: &str) -> Result<HttpResponse, PackageError> {
    let (head, body) = response_buf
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

impl HttpTransport for TcpHttpTransport {
    fn send(&self, req: HttpRequest) -> Result<HttpResponse, PackageError> {
        let (host_port, raw) = format_http_request(&req)?;
        let mut stream = TcpStream::connect(&host_port).map_err(|e| {
            PackageError::new("upstream_unavailable", format!("connect failed: {e}"))
        })?;
        let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
        stream
            .write_all(raw.as_bytes())
            .map_err(|e| PackageError::new("upstream_unavailable", format!("write failed: {e}")))?;
        let mut response_buf = String::new();
        stream
            .read_to_string(&mut response_buf)
            .map_err(|e| PackageError::new("upstream_unavailable", format!("read failed: {e}")))?;

        parse_http_response(&response_buf)
    }
}

pub fn extract_host(url: &str) -> Result<String, PackageError> {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .ok_or_else(|| {
            PackageError::new("invalid_input", "URL must start with http:// or https://")
        })?;
    let authority = rest.split('/').next().unwrap_or("");
    let host = authority
        .split(':')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    if host.is_empty() {
        return Err(PackageError::new("invalid_input", "missing host in URL"));
    }
    Ok(host)
}

pub fn host_matches_pattern(host: &str, pattern: &str) -> bool {
    let h = host.to_ascii_lowercase();
    let p = pattern.to_ascii_lowercase();
    if let Some(suffix) = p.strip_prefix("*.") {
        if let Some(prefix) = h.strip_suffix(suffix) {
            // Exactly one subdomain level: `foo.` without extra dots.
            let label = prefix.strip_suffix('.').unwrap_or("");
            return !label.is_empty() && !label.contains('.');
        }
        false
    } else {
        h == p
    }
}

/// Validates Jira Cloud URL: must be HTTPS `https://<site>.atlassian.net` with
/// no embedded credentials, query string, or path traversal (adapted from
/// `bb-plugin-taskboard` `credential-contract.ts`, MIT).
pub fn validate_jira_origin(url: &str) -> Result<(), PackageError> {
    let Some(rest) = url.strip_prefix("https://") else {
        return Err(PackageError::new(
            "JIRA_URL_INVALID",
            "Jira URL must use https://",
        ));
    };
    if rest.contains('@') || rest.contains('?') || rest.contains('#') {
        return Err(PackageError::new(
            "JIRA_URL_INVALID",
            "Jira URL must not contain credentials or query strings",
        ));
    }
    let host = rest.trim_end_matches('/');
    if host.contains('/') || !host_matches_pattern(host, "*.atlassian.net") {
        return Err(PackageError::new(
            "JIRA_URL_INVALID",
            "Jira URL must be https://<site>.atlassian.net",
        ));
    }
    Ok(())
}
