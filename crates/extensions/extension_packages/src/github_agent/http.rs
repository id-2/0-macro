//! Real GitHub REST API HTTP adapter (no `gh` CLI spawning).

use super::PackageError;
use super::store::{CachedItem, ItemKind};
use serde::{Deserialize, Serialize};
use serde_json::Value;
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

/// Real HTTP/1.1 client over `std::net::TcpStream` for local contract tests and
/// plain-HTTP loopback proxies.
#[derive(Clone, Debug, Default)]
pub struct TcpHttpTransport;

/// Serializes an [`HttpRequest`] into raw HTTP/1.1 wire bytes.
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
        headers.insert("User-Agent".to_owned(), "rox-github-agent/0.1.1".to_owned());
        if !self.token.is_empty() {
            headers.insert("Authorization".to_owned(), format!("Bearer {}", self.token));
        }
        let resp = self.transport.send(HttpRequest {
            method: "GET".to_owned(),
            url: format!("{}{}", self.base_url, path),
            headers,
            body: None,
        })?;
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
