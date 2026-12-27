//! Local HTTP/1.1 wire-protocol contract mock server tests for ALL 5 providers of
//! `rox.external-taskboard` (B19): GitHub, GitLab, Gitea, Linear, Jira.
//! Explicitly verifies local contract servers (not live external accounts).

use super::http::loopback_test_http::{format_http_request, parse_http_response};
use super::*;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

struct FakeTaskboardHost {
    granted: BTreeSet<String>,
    store: TaskboardStore,
}

impl FakeTaskboardHost {
    fn local_test() -> Self {
        Self {
            granted: BTreeSet::from([
                "api.github.com".to_owned(),
                "gitlab.com".to_owned(),
                "gitea.example.com".to_owned(),
                "api.linear.app".to_owned(),
                "*.atlassian.net".to_owned(),
            ]),
            store: TaskboardStore::default(),
        }
    }
}

impl TaskboardHost for FakeTaskboardHost {
    fn now_ms(&self) -> i64 {
        1_730_000_000_000
    }
    fn granted_hosts(&self) -> BTreeSet<String> {
        self.granted.clone()
    }
    fn store(&self) -> &TaskboardStore {
        &self.store
    }
}

type MockHandler =
    Arc<dyn Fn(&str, &str, &str) -> (String, Vec<(String, String)>, String) + Send + Sync>;

/// Local HTTP/1.1 wire-protocol contract mock server. Speaks raw HTTP/1.1
/// request/response frames via [`format_http_request`] and [`parse_http_response`]
/// so it works identically in airgapped/sandboxed runners and CI.
#[derive(Clone)]
struct ContractHttpServer {
    base_url: String,
    recorded_methods: Arc<Mutex<Vec<(String, String)>>>,
    handler: MockHandler,
}

impl ContractHttpServer {
    fn start<F>(handler: F) -> Self
    where
        F: Fn(&str, &str, &str) -> (String, Vec<(String, String)>, String) + Send + Sync + 'static,
    {
        Self::start_with_origin("https://api.github.com", handler)
    }

    fn start_with_origin<F>(base_url: &str, handler: F) -> Self
    where
        F: Fn(&str, &str, &str) -> (String, Vec<(String, String)>, String) + Send + Sync + 'static,
    {
        Self {
            base_url: base_url.to_owned(),
            recorded_methods: Arc::new(Mutex::new(Vec::new())),
            handler: Arc::new(handler),
        }
    }

    fn calls(&self) -> Vec<(String, String)> {
        self.recorded_methods.lock().unwrap().clone()
    }
}

impl HttpTransport for ContractHttpServer {
    fn send(&self, req: HttpRequest) -> Result<HttpResponse, PackageError> {
        let (_host, wire_req) = format_http_request(&req)?;
        let (head, body) = wire_req.split_once("\r\n\r\n").unwrap_or((&wire_req, ""));
        let mut parts = head.lines().next().unwrap_or("").split_whitespace();
        let method = parts.next().unwrap_or("GET").to_owned();
        let path = parts.next().unwrap_or("/").to_owned();
        self.recorded_methods
            .lock()
            .unwrap()
            .push((method.clone(), path.clone()));
        let (status, extra_headers, resp_body) = (self.handler)(&method, &path, body);
        let mut wire_resp = format!("HTTP/1.1 {status}\r\nContent-Type: application/json\r\n");
        for (hk, hv) in extra_headers {
            wire_resp.push_str(&format!("{hk}: {hv}\r\n"));
        }
        wire_resp.push_str(&format!(
            "Content-Length: {}\r\nConnection: close\r\n\r\n{}",
            resp_body.len(),
            resp_body
        ));
        parse_http_response(&wire_resp)
    }
}

fn status_for_index(idx: usize) -> (&'static str, &'static str, &'static str) {
    // Rotates through all 5 categories evenly across 250 issues.
    match idx % 5 {
        0 => ("open", "backlog", "Backlog"),
        1 => ("open", "todo", "Todo"),
        2 => ("open", "in-progress", "In Progress"),
        3 => ("open", "in-review", "In Review"),
        _ => ("closed", "done", "Done"),
    }
}

#[test]
fn b19_success_all_five_providers_paginate_250_unique_issues_and_group_into_5_kanban_columns() {
    // 1. GitHub contract server: 250 issues over 3 Link-header pages + 3 PRs excluded.
    let gh_server = ContractHttpServer::start(|_m, path, _b| {
        let page = if path.contains("page=2") {
            2
        } else if path.contains("page=3") {
            3
        } else {
            1
        };
        let (start, end, next) = match page {
            1 => (
                1,
                100,
                Some("/repos/acme/app/issues?state=all&per_page=100&page=2"),
            ),
            2 => (
                101,
                200,
                Some("/repos/acme/app/issues?state=all&per_page=100&page=3"),
            ),
            _ => (201, 250, None),
        };
        let mut rows: Vec<Value> = (start..=end)
            .map(|i| {
                let (state, label, _) = status_for_index(i);
                json!({
                    "number": i,
                    "title": format!("GH issue {i}"),
                    "state": state,
                    "labels": [{"name": label}],
                    "html_url": format!("https://github.com/acme/app/issues/{i}"),
                    "updated_at": "2026-12-01T00:00:00Z"
                })
            })
            .collect();
        if page == 1 {
            // Mix in a PR to verify PR exclusion.
            rows.push(json!({
                "number": 999,
                "title": "PR should be excluded",
                "state": "open",
                "labels": [],
                "pull_request": {"url": "https://api.github.com/repos/acme/app/pulls/999"}
            }));
        }
        let headers = next
            .map(|u| vec![("Link".to_owned(), format!("<{u}>; rel=\"next\""))])
            .unwrap_or_default();
        ("200 OK".to_owned(), headers, Value::Array(rows).to_string())
    });

    // 2. GitLab contract server: 250 issues over 3 x-next-page pages.
    let gl_server = ContractHttpServer::start_with_origin("https://gitlab.com", |_m, path, _b| {
        let page = if path.contains("page=2") {
            2
        } else if path.contains("page=3") {
            3
        } else {
            1
        };
        let (start, end, next) = match page {
            1 => (1, 100, "2"),
            2 => (101, 200, "3"),
            _ => (201, 250, ""),
        };
        let rows: Vec<Value> = (start..=end)
            .map(|i| {
                let (state, label, _) = status_for_index(i);
                json!({
                    "iid": i,
                    "title": format!("GL issue {i}"),
                    "state": if state == "closed" { "closed" } else { "opened" },
                    "labels": [label],
                    "web_url": format!("https://gitlab.com/acme/app/-/issues/{i}"),
                    "updated_at": "2026-12-01T00:00:00Z"
                })
            })
            .collect();
        (
            "200 OK".to_owned(),
            vec![("x-next-page".to_owned(), next.to_owned())],
            Value::Array(rows).to_string(),
        )
    });

    // 3. Gitea contract server: caps page size at 30 while adapter requests limit=50!
    let gt_server =
        ContractHttpServer::start_with_origin("https://gitea.example.com", |_m, path, _b| {
            let page: usize = path
                .split("page=")
                .nth(1)
                .and_then(|s| s.split('&').next())
                .and_then(|s| s.parse().ok())
                .unwrap_or(1);
            let cap = 30usize;
            let start = (page - 1) * cap + 1;
            if start > 250 {
                return ("200 OK".to_owned(), vec![], "[]".to_owned());
            }
            let end = (start + cap - 1).min(250);
            let mut rows: Vec<Value> = (start..=end)
                .map(|i| {
                    let (state, label, _) = status_for_index(i);
                    json!({
                        "number": i,
                        "title": format!("GT issue {i}"),
                        "state": state,
                        "labels": [{"name": label}],
                        "html_url": format!("https://git.local/acme/app/issues/{i}"),
                        "updated_at": "2026-12-01T00:00:00Z"
                    })
                })
                .collect();
            if page == 1 {
                rows.push(
                json!({ "number": 888, "title": "Gitea PR", "state": "open", "pull_request": {} }),
            );
            }
            ("200 OK".to_owned(), vec![], Value::Array(rows).to_string())
        });

    // 4. Linear GraphQL contract server: 250 issues across 3 endCursor pages.
    let lin_server =
        ContractHttpServer::start_with_origin("https://api.linear.app", |_m, _path, body| {
            let parsed: Value = serde_json::from_str(body).unwrap_or(json!({}));
            let after = parsed["variables"]["after"].as_str().unwrap_or("");
            let (start, end, has_next, next_cur) = match after {
                "" => (1, 100, true, Some("cur-2")),
                "cur-2" => (101, 200, true, Some("cur-3")),
                _ => (201, 250, false, None),
            };
            let nodes: Vec<Value> = (start..=end)
                .map(|i| {
                    let (st_type, st_name) = match i % 5 {
                        0 => ("backlog", "Backlog"),
                        1 => ("unstarted", "Todo"),
                        2 => ("started", "In Progress"),
                        3 => ("started", "In Review"),
                        _ => ("completed", "Done"),
                    };
                    json!({
                        "id": format!("id-{i}"),
                        "identifier": format!("ENG-{i}"),
                        "title": format!("Linear issue {i}"),
                        "url": format!("https://linear.app/acme/issue/ENG-{i}"),
                        "updatedAt": "2026-12-01T00:00:00Z",
                        "state": { "name": st_name, "type": st_type },
                        "labels": { "nodes": [] }
                    })
                })
                .collect();
            let resp = json!({
                "data": {
                    "issues": {
                        "nodes": nodes,
                        "pageInfo": { "hasNextPage": has_next, "endCursor": next_cur }
                    }
                }
            });
            ("200 OK".to_owned(), vec![], resp.to_string())
        });

    // 5. Jira Cloud v3 contract server: POST /rest/api/3/search/jql with nextPageToken.
    let jira_server =
        ContractHttpServer::start_with_origin("https://acme.atlassian.net", |_m, _path, body| {
            let parsed: Value = serde_json::from_str(body).unwrap_or(json!({}));
            let tok = parsed["nextPageToken"].as_str().unwrap_or("");
            let (start, end, next_tok) = match tok {
                "" => (1, 100, Some("tok-2")),
                "tok-2" => (101, 200, Some("tok-3")),
                _ => (201, 250, None),
            };
            let issues: Vec<Value> = (start..=end)
                .map(|i| {
                    let (cat_key, st_name) = match i % 5 {
                        0 => ("new", "Backlog"),
                        1 => ("new", "To Do"),
                        2 => ("indeterminate", "In Progress"),
                        3 => ("indeterminate", "In Review"),
                        _ => ("done", "Done"),
                    };
                    json!({
                        "key": format!("APP-{i}"),
                        "fields": {
                            "summary": format!("Jira issue {i}"),
                            "status": { "name": st_name, "statusCategory": { "key": cat_key } },
                            "labels": [],
                            "updated": "2026-12-01T00:00:00Z"
                        }
                    })
                })
                .collect();
            let mut resp = json!({ "issues": issues });
            if let Some(nt) = next_tok {
                resp["nextPageToken"] = json!(nt);
            }
            ("200 OK".to_owned(), vec![], resp.to_string())
        });

    let cases = [
        (
            "proj-gh",
            TrackerKind::Github,
            &gh_server,
            "acme/app",
            3usize,
        ),
        (
            "proj-gl",
            TrackerKind::Gitlab,
            &gl_server,
            "acme/app",
            3usize,
        ),
        (
            "proj-gt",
            TrackerKind::Gitea,
            &gt_server,
            "acme/app",
            9usize,
        ),
        ("proj-lin", TrackerKind::Linear, &lin_server, "ENG", 3usize),
        ("proj-jira", TrackerKind::Jira, &jira_server, "APP", 3usize),
    ];

    let host = FakeTaskboardHost::local_test();
    for (proj_id, kind, server, locator, expected_pages) in cases {
        let binding = ProjectBinding {
            project_id: proj_id.to_owned(),
            source: kind,
            base_url: server.base_url.clone(),
            locator: locator.to_owned(),
            account_fingerprint: "acct-A".to_owned(),
        };
        let state = ExternalTaskboard::sync_project(&host, server, &binding, "tok")
            .unwrap_or_else(|e| panic!("sync failed for {kind:?}: {e:?}"));
        assert_eq!(state.status, SyncStatus::Ok);
        assert_eq!(state.pages_done, expected_pages);
        assert_eq!(state.items_loaded, 250);

        let listed = ExternalTaskboard::call_tool(
            &host,
            "taskboard-list",
            &json!({ "projectId": proj_id, "layout": "board" }),
        )
        .unwrap();
        assert_eq!(listed["count"], 250);
        // Every one of the 5 kanban columns has 50 items.
        assert_eq!(listed["board"]["backlog"].as_array().unwrap().len(), 50);
        assert_eq!(listed["board"]["todo"].as_array().unwrap().len(), 50);
        assert_eq!(listed["board"]["inProgress"].as_array().unwrap().len(), 50);
        assert_eq!(listed["board"]["inReview"].as_array().unwrap().len(), 50);
        assert_eq!(listed["board"]["done"].as_array().unwrap().len(), 50);
    }
}

#[test]
fn b19_negative_auth_loop_ratelimit_host_not_granted_and_jira_origin_validation() {
    // 1. GitHub 401 -> AUTH_REQUIRED (keeps prior cached items marked stale).
    let gh_401 = ContractHttpServer::start(|_m, _p, _b| {
        (
            "401 Unauthorized".to_owned(),
            vec![],
            json!({"message": "Bad credentials"}).to_string(),
        )
    });
    let host = FakeTaskboardHost::local_test();
    // Seed 1 prior cached row so we can assert it stays and becomes Stale.
    host.store.replace_project_items(
        "proj-gh",
        "acct-A",
        vec![WorkItem {
            project_id: "proj-gh".to_owned(),
            source: TrackerKind::Github,
            external_id: "GH-1".to_owned(),
            title: "Cached item".to_owned(),
            status_id: "open".to_owned(),
            status_category: StatusCategory::Todo,
            assignee: None,
            labels: vec![],
            url: String::new(),
            updated_at: String::new(),
            account_fingerprint: "acct-A".to_owned(),
        }],
    );
    let err_auth = ExternalTaskboard::sync_project(
        &host,
        &gh_401,
        &ProjectBinding {
            project_id: "proj-gh".to_owned(),
            source: TrackerKind::Github,
            base_url: gh_401.base_url.clone(),
            locator: "acme/app".to_owned(),
            account_fingerprint: "acct-A".to_owned(),
        },
        "bad-tok",
    )
    .unwrap_err();
    assert_eq!(err_auth.code, "AUTH_REQUIRED");
    assert_eq!(host.store.count_items("proj-gh"), 1);
    assert_eq!(
        host.store.get_sync_state("proj-gh").unwrap().status,
        SyncStatus::Stale
    );

    // 2. Linear repeated cursor -> PAGINATION_LOOP.
    let lin_loop = ContractHttpServer::start_with_origin("https://api.linear.app", |_m, _p, _b| {
        (
            "200 OK".to_owned(),
            vec![],
            json!({
                "data": {
                    "issues": {
                        "nodes": [{ "identifier": "ENG-1", "title": "Loop", "url": "", "updatedAt": "", "state": { "name": "Todo", "type": "unstarted" }, "labels": { "nodes": [] } }],
                        "pageInfo": { "hasNextPage": true, "endCursor": "stuck-cursor" }
                    }
                }
            })
            .to_string(),
        )
    });
    let err_loop = ExternalTaskboard::sync_project(
        &host,
        &lin_loop,
        &ProjectBinding {
            project_id: "proj-lin".to_owned(),
            source: TrackerKind::Linear,
            base_url: lin_loop.base_url.clone(),
            locator: "ENG".to_owned(),
            account_fingerprint: "acct-A".to_owned(),
        },
        "tok",
    )
    .unwrap_err();
    assert_eq!(err_loop.code, "PAGINATION_LOOP");

    // 3. Jira 429 with Retry-After -> RATE_LIMITED, single call (no retry loop).
    let jira_429 =
        ContractHttpServer::start_with_origin("https://acme.atlassian.net", |_m, _p, _b| {
            (
                "429 Too Many Requests".to_owned(),
                vec![("Retry-After".to_owned(), "45".to_owned())],
                json!({"errorMessages": ["Rate limit"]}).to_string(),
            )
        });
    let err_rate = ExternalTaskboard::sync_project(
        &host,
        &jira_429,
        &ProjectBinding {
            project_id: "proj-jira".to_owned(),
            source: TrackerKind::Jira,
            base_url: jira_429.base_url.clone(),
            locator: "APP".to_owned(),
            account_fingerprint: "acct-A".to_owned(),
        },
        "tok",
    )
    .unwrap_err();
    assert_eq!(err_rate.code, "RATE_LIMITED");
    assert_eq!(err_rate.retry_after_seconds, Some(45));
    assert_eq!(jira_429.calls().len(), 1, "must not auto-retry on 429");

    // 4. Gitea ungranted host -> HOST_NOT_GRANTED with ZERO HTTP calls reaching server.
    let ungranted_host = FakeTaskboardHost {
        granted: BTreeSet::from(["api.github.com".to_owned()]),
        store: TaskboardStore::default(),
    };
    let gt_ungranted =
        ContractHttpServer::start_with_origin("https://gitea.example.com", |_m, _p, _b| {
            ("200 OK".to_owned(), vec![], "[]".to_owned())
        });
    let err_host = ExternalTaskboard::sync_project(
        &ungranted_host,
        &gt_ungranted,
        &ProjectBinding {
            project_id: "proj-gt".to_owned(),
            source: TrackerKind::Gitea,
            base_url: gt_ungranted.base_url.clone(),
            locator: "acme/app".to_owned(),
            account_fingerprint: "acct-A".to_owned(),
        },
        "tok",
    )
    .unwrap_err();
    assert_eq!(err_host.code, "HOST_NOT_GRANTED");
    assert!(
        gt_ungranted.calls().is_empty(),
        "zero fetches to ungranted host"
    );

    // 5. Production Jira URL validation rejects non-atlassian.net / HTTP URLs.
    assert_eq!(
        validate_jira_origin("http://evil.example.com")
            .unwrap_err()
            .code,
        "JIRA_URL_INVALID"
    );
    assert!(validate_jira_origin("https://acme.atlassian.net").is_ok());

    // 6. HTTPS-only and SSRF guard rejects insecure/private/metadata targets and reports unavailable TLS transport.
    for blocked in [
        "http://api.github.com/repos/acme/app/issues",
        "https://user:pass@api.example.com/repos/acme/app/issues",
        "https://127.0.0.1/repos/acme/app/issues",
        "https://localhost/repos/acme/app/issues",
        "https://10.0.0.1/api/v1/repos/a/b/issues",
        "https://172.16.0.1/api/v1/repos/a/b/issues",
        "https://192.168.1.1/api/v1/repos/a/b/issues",
        "https://169.254.169.254/latest/meta-data/",
        "https://[::1]/api/v1/repos/a/b/issues",
        "https://metadata.google.internal/computeMetadata/v1/",
    ] {
        assert!(
            validate_https_url(blocked).is_err(),
            "expected URL to be rejected: {blocked}"
        );
    }
    let tls_err = UnavailableTlsTransport
        .send(HttpRequest {
            method: "GET".to_owned(),
            url: "https://api.github.com/repos/acme/app/issues".to_owned(),
            headers: std::collections::BTreeMap::new(),
            body: None,
        })
        .unwrap_err();
    assert_eq!(tls_err.code, "tls_transport_unavailable");
}

#[test]
fn b19_cleanup_account_switch_clears_all_old_account_rows_and_delete_data_empties_cache() {
    let host = FakeTaskboardHost::local_test();

    // Cache 120 rows under account A.
    let rows_a: Vec<WorkItem> = (1..=120)
        .map(|i| WorkItem {
            project_id: "proj-X".to_owned(),
            source: TrackerKind::Github,
            external_id: format!("GH-A-{i}"),
            title: format!("Account A issue {i}"),
            status_id: "open".to_owned(),
            status_category: StatusCategory::Todo,
            assignee: None,
            labels: vec![],
            url: String::new(),
            updated_at: String::new(),
            account_fingerprint: "acct-A".to_owned(),
        })
        .collect();
    host.store.replace_project_items("proj-X", "acct-A", rows_a);
    assert_eq!(host.store.count_items("proj-X"), 120);

    // Switch to account B: purge_previous_account immediately wipes all 120 rows of A
    // BEFORE first row of B is shown.
    let purged = host.store.purge_previous_account("proj-X", "acct-B");
    assert_eq!(purged, 120);
    assert_eq!(host.store.count_items("proj-X"), 0);

    // Sync account B from local contract server.
    let srv_b = ContractHttpServer::start(|_m, _p, _b| {
        (
            "200 OK".to_owned(),
            vec![],
            json!([
                { "number": 501, "title": "Account B issue 1", "state": "open", "labels": [], "html_url": "", "updated_at": "" }
            ])
            .to_string(),
        )
    });
    let state = ExternalTaskboard::sync_project(
        &host,
        &srv_b,
        &ProjectBinding {
            project_id: "proj-X".to_owned(),
            source: TrackerKind::Github,
            base_url: srv_b.base_url.clone(),
            locator: "acme/b".to_owned(),
            account_fingerprint: "acct-B".to_owned(),
        },
        "tok-b",
    )
    .unwrap();
    assert_eq!(state.items_loaded, 1);
    let items = host.store.list_items("proj-X");
    assert!(items.iter().all(|i| i.account_fingerprint == "acct-B"));
    assert!(items.iter().all(|i| i.account_fingerprint != "acct-A"));
    // Verify strictly read-only: only GET was used.
    assert!(srv_b.calls().iter().all(|(m, _)| m == "GET"));

    // delete_data clears everything cleanly.
    assert!(ExternalTaskboard::delete_data(&host) >= 2);
    assert_eq!(host.store.count_items("proj-X"), 0);
    assert_eq!(previous::VERSION, "0.1.0");
}
