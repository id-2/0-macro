//! Real HTTP adapters for all 5 external trackers (GitHub, GitLab, Gitea,
//! Linear, Jira Cloud) with pagination, loop guards, and read-only contracts.
//! Zero external CLI binaries (`gh`, `glab`, `gt`) are ever spawned.

use super::PackageError;
use super::http::{HttpRequest, HttpResponse, HttpTransport, send_https};
use super::model::{ProjectBinding, StatusCategory, TrackerKind, WorkItem};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug)]
pub struct FetchOutcome {
    pub items: Vec<WorkItem>,
    pub pages_done: usize,
    pub last_cursor: Option<String>,
}

#[derive(Clone, Debug)]
pub struct SyncError {
    pub error: PackageError,
    pub partial_items: Vec<WorkItem>,
    pub pages_done: usize,
}

impl SyncError {
    fn plain(error: PackageError) -> Self {
        Self {
            error,
            partial_items: Vec::new(),
            pages_done: 0,
        }
    }
}

pub fn fetch_all_pages<T: HttpTransport>(
    transport: &T,
    binding: &ProjectBinding,
    token: &str,
    max_pages: usize,
) -> Result<FetchOutcome, SyncError> {
    match binding.source {
        TrackerKind::Github => fetch_github(transport, binding, token, max_pages),
        TrackerKind::Gitlab => fetch_gitlab(transport, binding, token, max_pages),
        TrackerKind::Gitea => fetch_gitea(transport, binding, token, max_pages),
        TrackerKind::Linear => fetch_linear(transport, binding, token, max_pages),
        TrackerKind::Jira => fetch_jira(transport, binding, token, max_pages),
    }
}

fn map_http_status(resp: &HttpResponse) -> Result<(), PackageError> {
    match resp.status {
        200..=299 => Ok(()),
        401 => Err(PackageError::new(
            "AUTH_REQUIRED",
            "tracker rejected authentication (HTTP 401)",
        )),
        403 => Err(PackageError::new(
            "AUTH_REQUIRED",
            "tracker refused access (HTTP 403)",
        )),
        429 => {
            let secs = resp
                .headers
                .get("retry-after")
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(60);
            Err(PackageError::rate_limited(secs))
        }
        code => Err(PackageError::new(
            "upstream_unavailable",
            format!("tracker returned HTTP {code}"),
        )),
    }
}

/// GitHub REST API: `GET /repos/{owner}/{repo}/issues?state=all&per_page=100`.
///
/// Follows RFC 5988 `Link: <...>; rel="next"` header and filters out pull requests.
fn fetch_github<T: HttpTransport>(
    transport: &T,
    binding: &ProjectBinding,
    token: &str,
    max_pages: usize,
) -> Result<FetchOutcome, SyncError> {
    let base = binding.base_url.trim_end_matches('/');
    let mut next_url = Some(format!(
        "{base}/repos/{}/issues?state=all&per_page=100",
        binding.locator
    ));
    let mut seen_urls = BTreeSet::new();
    let mut seen_ids = BTreeSet::new();
    let mut items = Vec::new();
    let mut pages_done = 0usize;

    while let Some(url) = next_url.take() {
        if pages_done >= max_pages {
            break;
        }
        if !seen_urls.insert(url.clone()) {
            return Err(SyncError {
                error: PackageError::new(
                    "PAGINATION_LOOP",
                    "GitHub Link header repeated a page URL",
                ),
                partial_items: items,
                pages_done,
            });
        }
        let mut headers = BTreeMap::new();
        headers.insert(
            "Accept".to_owned(),
            "application/vnd.github+json".to_owned(),
        );
        headers.insert(
            "User-Agent".to_owned(),
            "rox-external-taskboard/0.1.1".to_owned(),
        );
        if !token.is_empty() {
            headers.insert("Authorization".to_owned(), format!("Bearer {token}"));
        }
        let resp = send_https(
            transport,
            HttpRequest {
                method: "GET".to_owned(),
                url: url.clone(),
                headers,
                body: None,
            },
        )
        .map_err(SyncError::plain)?;
        if let Err(err) = map_http_status(&resp) {
            return Err(SyncError {
                error: err,
                partial_items: items,
                pages_done,
            });
        }
        let rows: Vec<Value> = serde_json::from_str(&resp.body).map_err(|e| {
            SyncError::plain(PackageError::new("upstream_unavailable", e.to_string()))
        })?;
        pages_done += 1;

        for row in rows {
            // GitHub returns PRs on /issues; exclude them!
            if row.get("pull_request").is_some() {
                continue;
            }
            let num = row.get("number").and_then(Value::as_u64).unwrap_or(0);
            let ext_id = format!("GH-{num}");
            if !seen_ids.insert(ext_id.clone()) {
                continue;
            }
            let labels: Vec<String> = row
                .get("labels")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(|l| l.get("name").and_then(Value::as_str).map(str::to_owned))
                        .collect()
                })
                .unwrap_or_default();
            let state = row.get("state").and_then(Value::as_str).unwrap_or("open");
            items.push(WorkItem {
                project_id: binding.project_id.clone(),
                source: TrackerKind::Github,
                external_id: ext_id,
                title: row
                    .get("title")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned(),
                status_id: state.to_owned(),
                status_category: StatusCategory::from_status_hint(state, &labels),
                assignee: row
                    .get("assignee")
                    .and_then(|a| a.get("login"))
                    .and_then(Value::as_str)
                    .map(str::to_owned),
                labels,
                url: row
                    .get("html_url")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned(),
                updated_at: row
                    .get("updated_at")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned(),
                account_fingerprint: binding.account_fingerprint.clone(),
            });
        }

        next_url = resp
            .headers
            .get("link")
            .and_then(|link| parse_link_next(link, base));
    }

    Ok(FetchOutcome {
        items,
        pages_done,
        last_cursor: None,
    })
}

fn parse_link_next(link_header: &str, base: &str) -> Option<String> {
    for part in link_header.split(',') {
        let trimmed = part.trim();
        if trimmed.contains("rel=\"next\"") {
            let start = trimmed.find('<')? + 1;
            let end = trimmed.find('>')?;
            let href = &trimmed[start..end];
            if href.starts_with("https://") {
                return Some(href.to_owned());
            }
            if href.starts_with("http://") {
                return None;
            }
            return Some(format!("{base}{href}"));
        }
    }
    None
}

/// GitLab REST API v4: `GET /api/v4/projects/:id/issues?per_page=100&page={n}`.
///
/// Follows `x-next-page` response header.
fn fetch_gitlab<T: HttpTransport>(
    transport: &T,
    binding: &ProjectBinding,
    token: &str,
    max_pages: usize,
) -> Result<FetchOutcome, SyncError> {
    let base = binding.base_url.trim_end_matches('/');
    let encoded_project = binding.locator.replace('/', "%2F");
    let mut page: Option<String> = Some("1".to_owned());
    let mut seen_pages = BTreeSet::new();
    let mut seen_ids = BTreeSet::new();
    let mut items = Vec::new();
    let mut pages_done = 0usize;

    while let Some(cur_page) = page.take() {
        if pages_done >= max_pages {
            break;
        }
        if !seen_pages.insert(cur_page.clone()) {
            return Err(SyncError {
                error: PackageError::new("PAGINATION_LOOP", "GitLab x-next-page repeated a page"),
                partial_items: items,
                pages_done,
            });
        }
        let mut headers = BTreeMap::new();
        if !token.is_empty() {
            headers.insert("PRIVATE-TOKEN".to_owned(), token.to_owned());
        }
        let resp = send_https(
            transport,
            HttpRequest {
                method: "GET".to_owned(),
                url: format!(
                    "{base}/api/v4/projects/{encoded_project}/issues?per_page=100&page={cur_page}"
                ),
                headers,
                body: None,
            },
        )
        .map_err(SyncError::plain)?;
        if let Err(err) = map_http_status(&resp) {
            return Err(SyncError {
                error: err,
                partial_items: items,
                pages_done,
            });
        }
        let rows: Vec<Value> = serde_json::from_str(&resp.body).map_err(|e| {
            SyncError::plain(PackageError::new("upstream_unavailable", e.to_string()))
        })?;
        pages_done += 1;

        for row in rows {
            let iid = row.get("iid").and_then(Value::as_u64).unwrap_or(0);
            let ext_id = format!("GL-{iid}");
            if !seen_ids.insert(ext_id.clone()) {
                continue;
            }
            let labels: Vec<String> = row
                .get("labels")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str().map(str::to_owned))
                        .collect()
                })
                .unwrap_or_default();
            let state = row.get("state").and_then(Value::as_str).unwrap_or("opened");
            items.push(WorkItem {
                project_id: binding.project_id.clone(),
                source: TrackerKind::Gitlab,
                external_id: ext_id,
                title: row
                    .get("title")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned(),
                status_id: state.to_owned(),
                status_category: StatusCategory::from_status_hint(state, &labels),
                assignee: row
                    .get("assignee")
                    .and_then(|a| a.get("username"))
                    .and_then(Value::as_str)
                    .map(str::to_owned),
                labels,
                url: row
                    .get("web_url")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned(),
                updated_at: row
                    .get("updated_at")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned(),
                account_fingerprint: binding.account_fingerprint.clone(),
            });
        }

        page = resp
            .headers
            .get("x-next-page")
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty());
    }

    Ok(FetchOutcome {
        items,
        pages_done,
        last_cursor: None,
    })
}

/// Gitea API v1: `GET /api/v1/repos/{owner}/{repo}/issues?type=issues&state=all&limit=50&page={n}`.
///
/// Handles server-capped page sizes (e.g., server returns 30 when 50 is requested)
/// by continuing to advance pages until an empty page is returned (or no new IDs).
fn fetch_gitea<T: HttpTransport>(
    transport: &T,
    binding: &ProjectBinding,
    token: &str,
    max_pages: usize,
) -> Result<FetchOutcome, SyncError> {
    let base = binding.base_url.trim_end_matches('/');
    let mut seen_ids = BTreeSet::new();
    let mut items = Vec::new();
    let mut pages_done = 0usize;

    for page in 1..=max_pages {
        let mut headers = BTreeMap::new();
        if !token.is_empty() {
            headers.insert("Authorization".to_owned(), format!("token {token}"));
        }
        let resp = send_https(
            transport,
            HttpRequest {
                method: "GET".to_owned(),
                url: format!(
                    "{base}/api/v1/repos/{}/issues?type=issues&state=all&limit=50&page={page}",
                    binding.locator
                ),
                headers,
                body: None,
            },
        )
        .map_err(SyncError::plain)?;
        if let Err(err) = map_http_status(&resp) {
            return Err(SyncError {
                error: err,
                partial_items: items,
                pages_done,
            });
        }
        let rows: Vec<Value> = serde_json::from_str(&resp.body).map_err(|e| {
            SyncError::plain(PackageError::new("upstream_unavailable", e.to_string()))
        })?;
        if rows.is_empty() {
            break;
        }
        pages_done += 1;

        let mut added_on_page = 0usize;
        for row in rows {
            if row.get("pull_request").is_some() {
                continue;
            }
            let num = row.get("number").and_then(Value::as_u64).unwrap_or(0);
            let ext_id = format!("GT-{num}");
            if !seen_ids.insert(ext_id.clone()) {
                continue;
            }
            added_on_page += 1;
            let labels: Vec<String> = row
                .get("labels")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(|l| l.get("name").and_then(Value::as_str).map(str::to_owned))
                        .collect()
                })
                .unwrap_or_default();
            let state = row.get("state").and_then(Value::as_str).unwrap_or("open");
            items.push(WorkItem {
                project_id: binding.project_id.clone(),
                source: TrackerKind::Gitea,
                external_id: ext_id,
                title: row
                    .get("title")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned(),
                status_id: state.to_owned(),
                status_category: StatusCategory::from_status_hint(state, &labels),
                assignee: row
                    .get("assignee")
                    .and_then(|a| a.get("login"))
                    .and_then(Value::as_str)
                    .map(str::to_owned),
                labels,
                url: row
                    .get("html_url")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned(),
                updated_at: row
                    .get("updated_at")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned(),
                account_fingerprint: binding.account_fingerprint.clone(),
            });
        }
        if added_on_page == 0 {
            return Err(SyncError {
                error: PackageError::new(
                    "PAGINATION_LOOP",
                    "Gitea page returned only duplicate issues",
                ),
                partial_items: items,
                pages_done,
            });
        }
    }

    Ok(FetchOutcome {
        items,
        pages_done,
        last_cursor: None,
    })
}

/// Linear GraphQL API: `POST /graphql` with `pageInfo { hasNextPage endCursor }`.
///
/// Detects repeated cursor and aborts with `PAGINATION_LOOP`.
fn fetch_linear<T: HttpTransport>(
    transport: &T,
    binding: &ProjectBinding,
    token: &str,
    max_pages: usize,
) -> Result<FetchOutcome, SyncError> {
    let base = binding.base_url.trim_end_matches('/');
    let mut cursor: Option<String> = None;
    let mut seen_cursors = BTreeSet::new();
    let mut seen_ids = BTreeSet::new();
    let mut items = Vec::new();
    let mut pages_done = 0usize;

    loop {
        if pages_done >= max_pages {
            break;
        }
        let body = json!({
            "query": "query TeamIssues($teamKey: String!, $after: String) { issues(filter: { team: { key: { eq: $teamKey } } }, first: 100, after: $after) { nodes { id identifier title url updatedAt state { name type } assignee { name } labels { nodes { name } } } pageInfo { hasNextPage endCursor } } }",
            "variables": {
                "teamKey": binding.locator,
                "after": cursor,
            }
        })
        .to_string();
        let mut headers = BTreeMap::new();
        headers.insert("Content-Type".to_owned(), "application/json".to_owned());
        if !token.is_empty() {
            headers.insert("Authorization".to_owned(), token.to_owned());
        }
        let resp = send_https(
            transport,
            HttpRequest {
                method: "POST".to_owned(),
                url: format!("{base}/graphql"),
                headers,
                body: Some(body),
            },
        )
        .map_err(SyncError::plain)?;
        if let Err(err) = map_http_status(&resp) {
            return Err(SyncError {
                error: err,
                partial_items: items,
                pages_done,
            });
        }
        let payload: Value = serde_json::from_str(&resp.body).map_err(|e| {
            SyncError::plain(PackageError::new("upstream_unavailable", e.to_string()))
        })?;
        let issues_obj = &payload["data"]["issues"];
        let nodes = issues_obj["nodes"].as_array().cloned().unwrap_or_default();
        pages_done += 1;

        for node in nodes {
            let ext_id = node
                .get("identifier")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            if ext_id.is_empty() || !seen_ids.insert(ext_id.clone()) {
                continue;
            }
            let state_name = node["state"]["name"].as_str().unwrap_or("Todo");
            let state_type = node["state"]["type"].as_str().unwrap_or("unstarted");
            let labels: Vec<String> = node["labels"]["nodes"]
                .as_array()
                .map(|arr| {
                    arr.iter()
                        .filter_map(|l| l.get("name").and_then(Value::as_str).map(str::to_owned))
                        .collect()
                })
                .unwrap_or_default();
            let category = match state_type {
                "backlog" | "triage" => StatusCategory::Backlog,
                "unstarted" => StatusCategory::Todo,
                "started" => {
                    if state_name.to_ascii_lowercase().contains("review") {
                        StatusCategory::InReview
                    } else {
                        StatusCategory::InProgress
                    }
                }
                "completed" | "canceled" => StatusCategory::Done,
                _ => StatusCategory::from_status_hint(state_name, &labels),
            };
            items.push(WorkItem {
                project_id: binding.project_id.clone(),
                source: TrackerKind::Linear,
                external_id: ext_id,
                title: node
                    .get("title")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned(),
                status_id: state_name.to_owned(),
                status_category: category,
                assignee: node["assignee"]["name"].as_str().map(str::to_owned),
                labels,
                url: node
                    .get("url")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned(),
                updated_at: node
                    .get("updatedAt")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned(),
                account_fingerprint: binding.account_fingerprint.clone(),
            });
        }

        let has_next = issues_obj["pageInfo"]["hasNextPage"]
            .as_bool()
            .unwrap_or(false);
        let end_cursor = issues_obj["pageInfo"]["endCursor"]
            .as_str()
            .map(str::to_owned);
        if !has_next {
            cursor = end_cursor;
            break;
        }
        let Some(next_cur) = end_cursor.filter(|c| !c.is_empty()) else {
            break;
        };
        if !seen_cursors.insert(next_cur.clone()) {
            return Err(SyncError {
                error: PackageError::new(
                    "PAGINATION_LOOP",
                    format!("Linear repeated endCursor {next_cur}"),
                ),
                partial_items: items,
                pages_done,
            });
        }
        cursor = Some(next_cur);
    }

    Ok(FetchOutcome {
        items,
        pages_done,
        last_cursor: cursor,
    })
}

/// Jira Cloud REST API v3: `POST /rest/api/3/search/jql` with `nextPageToken`.
fn fetch_jira<T: HttpTransport>(
    transport: &T,
    binding: &ProjectBinding,
    token: &str,
    max_pages: usize,
) -> Result<FetchOutcome, SyncError> {
    let base = binding.base_url.trim_end_matches('/');
    let mut next_token: Option<String> = None;
    let mut seen_tokens = BTreeSet::new();
    let mut seen_ids = BTreeSet::new();
    let mut items = Vec::new();
    let mut pages_done = 0usize;

    loop {
        if pages_done >= max_pages {
            break;
        }
        let mut req_body = json!({
            "jql": format!("project = \"{}\" ORDER BY updated DESC", binding.locator),
            "maxResults": 100,
            "fields": ["summary", "status", "assignee", "labels", "updated"]
        });
        if let Some(tok) = &next_token {
            req_body["nextPageToken"] = json!(tok);
        }
        let mut headers = BTreeMap::new();
        headers.insert("Content-Type".to_owned(), "application/json".to_owned());
        headers.insert("Accept".to_owned(), "application/json".to_owned());
        if !token.is_empty() {
            headers.insert("Authorization".to_owned(), format!("Bearer {token}"));
        }
        let resp = send_https(
            transport,
            HttpRequest {
                method: "POST".to_owned(),
                url: format!("{base}/rest/api/3/search/jql"),
                headers,
                body: Some(req_body.to_string()),
            },
        )
        .map_err(SyncError::plain)?;
        if let Err(err) = map_http_status(&resp) {
            return Err(SyncError {
                error: err,
                partial_items: items,
                pages_done,
            });
        }
        let payload: Value = serde_json::from_str(&resp.body).map_err(|e| {
            SyncError::plain(PackageError::new("upstream_unavailable", e.to_string()))
        })?;
        let issues = payload["issues"].as_array().cloned().unwrap_or_default();
        pages_done += 1;

        for row in issues {
            let key = row
                .get("key")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            if key.is_empty() || !seen_ids.insert(key.clone()) {
                continue;
            }
            let fields = &row["fields"];
            let status_name = fields["status"]["name"].as_str().unwrap_or("To Do");
            let status_cat_key = fields["status"]["statusCategory"]["key"]
                .as_str()
                .unwrap_or("new");
            let labels: Vec<String> = fields["labels"]
                .as_array()
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str().map(str::to_owned))
                        .collect()
                })
                .unwrap_or_default();
            let category = match status_cat_key {
                "done" => StatusCategory::Done,
                "indeterminate" => {
                    if status_name.to_ascii_lowercase().contains("review") {
                        StatusCategory::InReview
                    } else {
                        StatusCategory::InProgress
                    }
                }
                _ => {
                    if status_name.to_ascii_lowercase().contains("backlog") {
                        StatusCategory::Backlog
                    } else {
                        StatusCategory::Todo
                    }
                }
            };
            items.push(WorkItem {
                project_id: binding.project_id.clone(),
                source: TrackerKind::Jira,
                external_id: key.clone(),
                title: fields["summary"].as_str().unwrap_or("").to_owned(),
                status_id: status_name.to_owned(),
                status_category: category,
                assignee: fields["assignee"]["displayName"]
                    .as_str()
                    .map(str::to_owned),
                labels,
                url: format!("{base}/browse/{key}"),
                updated_at: fields["updated"].as_str().unwrap_or("").to_owned(),
                account_fingerprint: binding.account_fingerprint.clone(),
            });
        }

        let next = payload
            .get("nextPageToken")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .filter(|s| !s.is_empty());
        let Some(tok) = next else {
            break;
        };
        if !seen_tokens.insert(tok.clone()) {
            return Err(SyncError {
                error: PackageError::new(
                    "PAGINATION_LOOP",
                    format!("Jira repeated nextPageToken {tok}"),
                ),
                partial_items: items,
                pages_done,
            });
        }
        next_token = Some(tok);
    }

    Ok(FetchOutcome {
        items,
        pages_done,
        last_cursor: next_token,
    })
}
