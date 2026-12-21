use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fmt;
use std::net::{Ipv4Addr, Ipv6Addr};
use std::str::FromStr;

pub const PACKAGE_ID: &str = "rox.github-actions";
pub const VERSION: &str = "0.1.0";
pub const ALLOWED_HOST: &str = "api.github.com";
pub const DEFAULT_BASE_URL: &str = "https://api.github.com";
pub const HANDLERS: &[&str] = &["toolListRuns", "toolRerun", "toolCancel"];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActionsError {
    pub code: &'static str,
    pub detail: String,
}

impl ActionsError {
    pub fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }
}

impl fmt::Display for ActionsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.detail)
    }
}

impl std::error::Error for ActionsError {}

/// Opaque credential reference. Raw tokens are rejected at construction time.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecretRef(String);

impl SecretRef {
    pub fn parse(raw: &str) -> Result<Self, ActionsError> {
        let trimmed = raw.trim();
        let Some(id) = trimmed.strip_prefix("secret_ref:") else {
            return Err(ActionsError::new(
                "invalid_secret_ref",
                "credential must use opaque secret_ref:<id> format",
            ));
        };
        if id.is_empty()
            || id.len() > 96
            || id.contains("ghp_")
            || id.contains("github_pat_")
            || id.contains("sk-")
            || id.chars().any(|c| c.is_whitespace() || c.is_control())
        {
            return Err(ActionsError::new(
                "invalid_secret_ref",
                "raw credential material is forbidden in secret reference",
            ));
        }
        Ok(Self(trimmed.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug)]
pub struct HttpRequest {
    pub method: String,
    pub url: String,
    pub headers: BTreeMap<String, String>,
    pub body: Option<String>,
    pub secret_ref: Option<SecretRef>,
}

#[derive(Clone, Debug)]
pub struct HttpResponse {
    pub status: u16,
    pub headers: BTreeMap<String, String>,
    pub body: String,
}

/// Transport boundary for outbound HTTPS calls to `api.github.com`.
pub trait HttpTransport {
    fn send(&self, req: HttpRequest) -> Result<HttpResponse, ActionsError>;
}

/// Validates HTTPS scheme, forbids userinfo/control chars, blocks SSRF targets,
/// and enforces the strict `api.github.com` host allowlist.
pub fn validate_github_https_url(url: &str) -> Result<String, ActionsError> {
    if url.is_empty()
        || url
            .chars()
            .any(|c| c.is_ascii_control() || c.is_whitespace())
    {
        return Err(ActionsError::new(
            "invalid_url",
            "URL must not be empty or contain whitespace or control characters",
        ));
    }
    let Some(scheme_sep) = url.find("://") else {
        return Err(ActionsError::new(
            "https_required",
            "URL must use https://",
        ));
    };
    if !url[..scheme_sep].eq_ignore_ascii_case("https") {
        return Err(ActionsError::new(
            "https_required",
            "only https:// URLs are permitted",
        ));
    }

    let rest = &url[scheme_sep + 3..];
    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..authority_end];
    if authority.is_empty() || authority.contains('@') {
        return Err(ActionsError::new(
            "invalid_url",
            "URL must include a host without embedded userinfo",
        ));
    }

    if let Some(after_open) = authority.strip_prefix('[') {
        let Some(close_idx) = after_open.find(']') else {
            return Err(ActionsError::new("invalid_url", "malformed IPv6 literal"));
        };
        let ipv6_str = &after_open[..close_idx];
        let ipv6 = Ipv6Addr::from_str(ipv6_str)
            .map_err(|_| ActionsError::new("invalid_url", "invalid IPv6 literal"))?;
        if is_blocked_ipv6(ipv6) {
            return Err(ActionsError::new(
                "ssrf_blocked",
                "IPv6 target is not permitted",
            ));
        }
        return Err(ActionsError::new(
            "host_not_allowed",
            "only api.github.com is permitted",
        ));
    }

    let (host_part, port_part) = match authority.split_once(':') {
        Some((h, p)) => {
            if p.contains(':') {
                return Err(ActionsError::new("invalid_url", "malformed host or port"));
            }
            (h, Some(p))
        }
        None => (authority, None),
    };
    if let Some(port) = port_part {
        let parsed = port
            .parse::<u16>()
            .map_err(|_| ActionsError::new("invalid_url", "invalid port"))?;
        if parsed != 443 {
            return Err(ActionsError::new(
                "invalid_url",
                "only port 443 is permitted for api.github.com",
            ));
        }
    }

    let normalized = host_part.trim_end_matches('.').to_ascii_lowercase();
    if normalized.is_empty() {
        return Err(ActionsError::new("invalid_url", "missing host in URL"));
    }
    if is_blocked_hostname(&normalized) {
        return Err(ActionsError::new(
            "ssrf_blocked",
            format!("host {normalized} is blocked"),
        ));
    }
    if let Ok(ipv4) = Ipv4Addr::from_str(&normalized) {
        if is_blocked_ipv4(ipv4) {
            return Err(ActionsError::new(
                "ssrf_blocked",
                format!("IPv4 target {ipv4} is blocked"),
            ));
        }
        return Err(ActionsError::new(
            "host_not_allowed",
            "numeric IP hosts are not permitted",
        ));
    }
    if looks_like_obfuscated_ipv4(&normalized) {
        return Err(ActionsError::new(
            "ssrf_blocked",
            "non-canonical numeric IPv4 host is blocked",
        ));
    }
    if normalized != ALLOWED_HOST {
        return Err(ActionsError::new(
            "host_not_allowed",
            format!("host {normalized} is not in allowlist ({ALLOWED_HOST})"),
        ));
    }
    Ok(normalized)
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
    host.split('.').any(|p| p.starts_with("0x"))
        && host
            .bytes()
            .all(|b| b.is_ascii_hexdigit() || b == b'x' || b == b'.')
}

pub fn send_https<T: HttpTransport>(
    transport: &T,
    req: HttpRequest,
) -> Result<HttpResponse, ActionsError> {
    validate_github_https_url(&req.url)?;
    transport.send(req)
}

/// Default fail-closed transport when no TLS HTTP client is attached.
#[derive(Clone, Debug, Default)]
pub struct UnavailableTlsTransport;

impl HttpTransport for UnavailableTlsTransport {
    fn send(&self, req: HttpRequest) -> Result<HttpResponse, ActionsError> {
        validate_github_https_url(&req.url)?;
        Err(ActionsError::new(
            "tls_transport_unavailable",
            "no TLS HTTP transport is configured for outbound HTTPS requests",
        ))
    }
}

/// Wrapper enforcing URL/SSRF validation before calling any inner transport.
#[derive(Clone, Debug)]
pub struct HttpsOnlyTransport<T: HttpTransport>(pub T);

impl<T: HttpTransport> HttpTransport for HttpsOnlyTransport<T> {
    fn send(&self, req: HttpRequest) -> Result<HttpResponse, ActionsError> {
        send_https(&self.0, req)
    }
}

pub fn validate_repo(repo: &str) -> Result<String, ActionsError> {
    let trimmed = repo.trim().to_ascii_lowercase();
    let mut parts = trimmed.split('/');
    let owner = parts.next().unwrap_or("");
    let name = parts.next().unwrap_or("");
    if owner.is_empty()
        || name.is_empty()
        || parts.next().is_some()
        || trimmed.contains("..")
        || trimmed.starts_with('-')
        || !trimmed
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'-' | b'_' | b'.'))
    {
        return Err(ActionsError::new(
            "invalid_input",
            "repo must be a valid owner/repo slug",
        ));
    }
    Ok(trimmed)
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowJob {
    pub id: u64,
    pub name: String,
    pub status: String,
    pub conclusion: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowRun {
    pub id: u64,
    pub run_number: u64,
    pub repo: String,
    pub workflow: String,
    pub branch: String,
    pub status: String,
    pub conclusion: Option<String>,
    pub jobs: Vec<WorkflowJob>,
}

pub fn compute_pass_rate_percent(runs: &[WorkflowRun]) -> u8 {
    let mut passed = 0usize;
    let mut decided = 0usize;
    for run in runs {
        if run.status != "completed" {
            continue;
        }
        match run.conclusion.as_deref() {
            Some("success") => {
                passed += 1;
                decided += 1;
            }
            Some("failure") => {
                decided += 1;
            }
            _ => {}
        }
    }
    if decided == 0 {
        0
    } else {
        ((passed * 100 + decided / 2) / decided) as u8
    }
}

pub trait ActionsHost {
    fn has_permission(&self, capability: &str) -> bool;
    fn secret_ref(&self) -> Option<SecretRef>;
}

pub struct GithubActionsService<T: HttpTransport> {
    pub base_url: String,
    pub transport: T,
}

impl<T: HttpTransport> GithubActionsService<T> {
    pub fn new(transport: T) -> Self {
        Self {
            base_url: DEFAULT_BASE_URL.to_owned(),
            transport,
        }
    }

    fn require_network<H: ActionsHost>(&self, host: &H) -> Result<(), ActionsError> {
        if !host.has_permission("sessions.read") || !host.has_permission("network.connect") {
            return Err(ActionsError::new(
                "permission_denied",
                "sessions.read and network.connect are required",
            ));
        }
        Ok(())
    }

    fn request_json<H: ActionsHost>(
        &self,
        host: &H,
        method: &str,
        path: &str,
        body: Option<String>,
    ) -> Result<Value, ActionsError> {
        self.require_network(host)?;
        let mut headers = BTreeMap::new();
        headers.insert(
            "Accept".to_owned(),
            "application/vnd.github+json".to_owned(),
        );
        headers.insert("User-Agent".to_owned(), "rox-github-actions/0.1.0".to_owned());
        let resp = send_https(
            &self.transport,
            HttpRequest {
                method: method.to_owned(),
                url: format!("{}{}", self.base_url.trim_end_matches('/'), path),
                headers,
                body,
                secret_ref: host.secret_ref(),
            },
        )?;
        match resp.status {
            200..=299 if resp.body.trim().is_empty() => Ok(json!({})),
            200..=299 => serde_json::from_str(&resp.body).map_err(|e| {
                ActionsError::new("upstream_unavailable", format!("invalid GitHub JSON: {e}"))
            }),
            401 => Err(ActionsError::new("unauthorized", "GitHub auth required")),
            403 => Err(ActionsError::new("forbidden", "GitHub access denied")),
            404 => Err(ActionsError::new("not_found", "workflow run not found")),
            429 => Err(ActionsError::new("rate_limited", "GitHub rate limit hit")),
            code => Err(ActionsError::new(
                "upstream_unavailable",
                format!("GitHub returned HTTP {code}"),
            )),
        }
    }

    pub fn handle_tool<H: ActionsHost>(
        &self,
        host: &H,
        handler: &str,
        input: Value,
    ) -> Result<Value, ActionsError> {
        match handler {
            "toolListRuns" => self.tool_list_runs(host, input),
            "toolRerun" => self.tool_rerun(host, input),
            "toolCancel" => self.tool_cancel(host, input),
            other => Err(ActionsError::new(
                "unknown_handler",
                format!("unsupported handler {other}"),
            )),
        }
    }

    pub fn tool_list_runs<H: ActionsHost>(
        &self,
        host: &H,
        input: Value,
    ) -> Result<Value, ActionsError> {
        let repo = validate_repo(
            input
                .get("repo")
                .and_then(Value::as_str)
                .ok_or_else(|| ActionsError::new("invalid_input", "repo is required"))?,
        )?;
        let limit = input
            .get("limit")
            .and_then(Value::as_u64)
            .unwrap_or(25)
            .clamp(1, 100);
        let status_filter = input
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or("all");
        let branch_filter = input.get("branch").and_then(Value::as_str).unwrap_or("");
        let mut path = format!("/repos/{repo}/actions/runs?per_page={limit}");
        if status_filter != "all" {
            path.push_str(&format!("&status={status_filter}"));
        }
        if !branch_filter.is_empty() {
            if branch_filter
                .chars()
                .any(|c| c.is_whitespace() || c.is_control() || c == '&' || c == '?')
            {
                return Err(ActionsError::new("invalid_input", "invalid branch filter"));
            }
            path.push_str(&format!("&branch={branch_filter}"));
        }

        let payload = self.request_json(host, "GET", &path, None)?;
        let arr = payload
            .get("workflow_runs")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let runs: Vec<WorkflowRun> = arr
            .into_iter()
            .map(|row| WorkflowRun {
                id: row.get("id").and_then(Value::as_u64).unwrap_or(0),
                run_number: row.get("run_number").and_then(Value::as_u64).unwrap_or(0),
                repo: repo.clone(),
                workflow: row
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("workflow")
                    .to_owned(),
                branch: row
                    .get("head_branch")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned(),
                status: row
                    .get("status")
                    .and_then(Value::as_str)
                    .unwrap_or("queued")
                    .to_owned(),
                conclusion: row
                    .get("conclusion")
                    .and_then(Value::as_str)
                    .map(str::to_owned),
                jobs: Vec::new(),
            })
            .collect();
        let pass_rate = compute_pass_rate_percent(&runs);
        Ok(json!({
            "repo": repo,
            "runs": runs,
            "passRatePercent": pass_rate
        }))
    }

    pub fn tool_rerun<H: ActionsHost>(
        &self,
        host: &H,
        input: Value,
    ) -> Result<Value, ActionsError> {
        let repo = validate_repo(
            input
                .get("repo")
                .and_then(Value::as_str)
                .ok_or_else(|| ActionsError::new("invalid_input", "repo is required"))?,
        )?;
        let run_id = input
            .get("runId")
            .and_then(Value::as_u64)
            .filter(|id| *id > 0)
            .ok_or_else(|| ActionsError::new("invalid_input", "positive runId is required"))?;
        let failed_only = input
            .get("failedJobsOnly")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let endpoint = if failed_only {
            format!("/repos/{repo}/actions/runs/{run_id}/rerun-failed-jobs")
        } else {
            format!("/repos/{repo}/actions/runs/{run_id}/rerun")
        };
        self.request_json(host, "POST", &endpoint, None)?;
        Ok(json!({
            "repo": repo,
            "runId": run_id,
            "action": "rerun",
            "failedJobsOnly": failed_only,
            "accepted": true
        }))
    }

    pub fn tool_cancel<H: ActionsHost>(
        &self,
        host: &H,
        input: Value,
    ) -> Result<Value, ActionsError> {
        let repo = validate_repo(
            input
                .get("repo")
                .and_then(Value::as_str)
                .ok_or_else(|| ActionsError::new("invalid_input", "repo is required"))?,
        )?;
        let run_id = input
            .get("runId")
            .and_then(Value::as_u64)
            .filter(|id| *id > 0)
            .ok_or_else(|| ActionsError::new("invalid_input", "positive runId is required"))?;
        let endpoint = format!("/repos/{repo}/actions/runs/{run_id}/cancel");
        self.request_json(host, "POST", &endpoint, None)?;
        Ok(json!({
            "repo": repo,
            "runId": run_id,
            "action": "cancel",
            "accepted": true
        }))
    }
}
