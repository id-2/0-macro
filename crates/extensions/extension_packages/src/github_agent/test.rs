//! Acceptance, negative and cleanup tests for `rox.github-agent` (B04),
//! verified against a local HTTP/1.1 wire-protocol GitHub REST contract server.

use super::http::loopback_test_http::{format_http_request, parse_http_response};
use super::*;
use serde_json::Value;
use serde_json::json;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};

struct FakeHost {
    store: MemoryStore,
    allowed: Mutex<Vec<String>>,
    has_connection: AtomicBool,
    has_network: AtomicBool,
    started_sessions: Mutex<Vec<(String, String, String)>>,
}

impl FakeHost {
    fn new(allowed: Vec<&str>) -> Self {
        Self {
            store: MemoryStore::default(),
            allowed: Mutex::new(allowed.into_iter().map(str::to_owned).collect()),
            has_connection: AtomicBool::new(true),
            has_network: AtomicBool::new(true),
            started_sessions: Mutex::new(Vec::new()),
        }
    }

    fn set_allowed(&self, allowed: Vec<&str>) {
        *self.allowed.lock().unwrap() = allowed.into_iter().map(str::to_owned).collect();
    }
}

impl StoragePort for FakeHost {
    fn storage_get(&self, key: &str) -> Result<Option<Value>, PackageError> {
        self.store.storage_get(key)
    }
    fn storage_set(&self, key: &str, value: Value) -> Result<(), PackageError> {
        self.store.storage_set(key, value)
    }
    fn storage_delete(&self, key: &str) -> Result<(), PackageError> {
        self.store.storage_delete(key)
    }
    fn storage_list(&self, prefix: &str) -> Result<Vec<String>, PackageError> {
        self.store.storage_list(prefix)
    }
}

impl GithubHost for FakeHost {
    fn now_ms(&self) -> i64 {
        1_730_000_000_000
    }
    fn allowed_repos(&self) -> Vec<String> {
        self.allowed.lock().unwrap().clone()
    }
    fn sync_issues(&self) -> bool {
        true
    }
    fn sync_pull_requests(&self) -> bool {
        true
    }
    fn has_connection(&self) -> bool {
        self.has_connection.load(Ordering::SeqCst)
    }
    fn has_network(&self) -> bool {
        self.has_network.load(Ordering::SeqCst)
    }
    fn start_agent_session(
        &self,
        agent_id: &str,
        instructions: &str,
        idempotency_key: &str,
    ) -> Result<String, PackageError> {
        let mut sessions = self.started_sessions.lock().unwrap();
        if let Some((_, _, existing_key)) = sessions.iter().find(|(_, _, k)| k == idempotency_key) {
            return Ok(format!("sess-{}", existing_key.len()));
        }
        let id = format!("sess-{}", sessions.len() + 1);
        sessions.push((
            agent_id.to_owned(),
            instructions.to_owned(),
            idempotency_key.to_owned(),
        ));
        Ok(id)
    }
}

/// Local HTTP/1.1 wire-protocol contract server for GitHub REST fixtures.
/// Runs the full HTTP/1.1 serializer/parser without requiring outbound TCP
/// socket permissions in hermetically sandboxed test runners.
#[derive(Clone)]
struct MockGithubServer {
    base_url: String,
    requests: Arc<Mutex<Vec<String>>>,
}

impl MockGithubServer {
    fn start() -> Self {
        Self {
            base_url: "https://api.github.com".to_owned(),
            requests: Arc::new(Mutex::new(Vec::new())),
        }
    }

    fn recorded_paths(&self) -> Vec<String> {
        self.requests.lock().unwrap().clone()
    }
}

impl HttpTransport for MockGithubServer {
    fn send(&self, req: HttpRequest) -> Result<HttpResponse, PackageError> {
        let (_host, wire_req) = format_http_request(&req)?;
        let path = wire_req
            .lines()
            .next()
            .and_then(|l| l.split_whitespace().nth(1))
            .unwrap_or("/")
            .to_owned();
        self.requests.lock().unwrap().push(path.clone());
        let (status, body) = route_github_fixture(&path);
        let wire_resp = format!(
            "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        );
        parse_http_response(&wire_resp)
    }
}

fn route_github_fixture(path: &str) -> (&'static str, String) {
    match path {
        "/repos/acme/app/issues?state=all&per_page=100" => (
            "200 OK",
            json!([
                { "number": 1, "title": "Fix login timeout", "state": "open", "labels": [{"name": "bug"}], "html_url": "https://github.com/acme/app/issues/1", "updated_at": "2026-12-01T10:00:00Z" },
                { "number": 2, "title": "Add audit log", "state": "open", "labels": [{"name": "security"}], "html_url": "https://github.com/acme/app/issues/2", "updated_at": "2026-12-01T11:00:00Z" },
                { "number": 3, "title": "Update docs", "state": "closed", "labels": [], "html_url": "https://github.com/acme/app/issues/3", "updated_at": "2026-12-01T12:00:00Z" },
                { "number": 4, "title": "Refactor cache", "state": "open", "labels": [], "html_url": "https://github.com/acme/app/issues/4", "updated_at": "2026-12-01T13:00:00Z" },
                { "number": 7, "title": "Harden session token check", "state": "open", "labels": [{"name": "security"}], "html_url": "https://github.com/acme/app/pull/7", "updated_at": "2026-12-02T09:00:00Z", "pull_request": {"url": "https://api.github.com/repos/acme/app/pulls/7"} }
            ])
            .to_string(),
        ),
        "/repos/acme/app/pulls/7" => (
            "200 OK",
            json!({
                "number": 7,
                "title": "Harden session token check",
                "state": "open",
                "body": "Validates expiry before accepting session tokens.",
                "html_url": "https://github.com/acme/app/pull/7"
            })
            .to_string(),
        ),
        "/repos/acme/app/pulls/7/files" => (
            "200 OK",
            json!([
                {
                    "filename": "src/auth.rs",
                    "status": "modified",
                    "additions": 3,
                    "deletions": 1,
                    "patch": "@@ -9,4 +9,6 @@\n fn check(tok: &Token) -> bool {\n-    !tok.raw.is_empty()\n+    if tok.expired() {\n+        return false;\n+    }\n+    !tok.raw.is_empty()\n }"
                },
                {
                    "filename": "src/session.rs",
                    "status": "modified",
                    "additions": 1,
                    "deletions": 0,
                    "patch": "@@ -1,2 +1,3 @@\n pub struct Session;\n+pub const MAX_TTL: u64 = 3600;"
                },
                {
                    "filename": "README.md",
                    "status": "modified",
                    "additions": 1,
                    "deletions": 0,
                    "patch": "@@ -1,1 +1,2 @@\n # App\n+Tokens expire strictly."
                }
            ])
            .to_string(),
        ),
        _ => ("404 Not Found", json!({"message": "Not Found"}).to_string()),
    }
}

#[test]
fn b04_success_sync_and_send_selected_diff_fragment_to_agent() {
    let server = MockGithubServer::start();
    let host = FakeHost::new(vec!["acme/app"]);
    let client = GithubClient::new(&server.base_url, "test-token", server.clone());

    let sync_res = GithubAgent::run_sync(&host, &client).expect("sync ok");
    assert_eq!(sync_res["items"], 5);

    let call = ToolCall {
        contribution_id: "send-diff-fragment".to_owned(),
        call_id: "call-1".to_owned(),
        input: json!({
            "repo": "acme/app",
            "number": 7,
            "filePath": "src/auth.rs",
            "startLine": 10,
            "endLine": 13,
            "agentId": "reviewer"
        }),
    };
    let out = GithubAgent::call_tool(&host, &client, &call).expect("send diff ok");
    assert_eq!(out["title"], "Harden session token check");
    assert_eq!(out["state"], "open");
    assert_eq!(out["fragment"]["filePath"], "src/auth.rs");
    assert_eq!(out["fragment"]["startLine"], 10);
    assert_eq!(out["fragment"]["endLine"], 13);

    let ctx = out["agentContext"].as_str().unwrap();
    assert!(ctx.contains("Harden session token check"));
    assert!(ctx.contains("State: open"));
    assert!(ctx.contains("src/auth.rs:10-13"));
    assert!(ctx.contains("+    if tok.expired() {"));
    // Other files in the 3-file PR are NOT leaked into the selected fragment.
    assert!(!ctx.contains("MAX_TTL"));
    assert!(!ctx.contains("Tokens expire strictly."));
}

#[test]
fn b04_negative_disallowed_repo_refused_with_zero_http_calls() {
    let server = MockGithubServer::start();
    let host = FakeHost::new(vec!["acme/app"]);
    let client = GithubClient::new(&server.base_url, "test-token", server.clone());

    let call = ToolCall {
        contribution_id: "get-item".to_owned(),
        call_id: "call-deny".to_owned(),
        input: json!({ "repo": "acme/secret", "number": 1 }),
    };
    let err = GithubAgent::call_tool(&host, &client, &call).unwrap_err();
    assert_eq!(err.code, "repository_not_allowed");
    assert!(
        server.recorded_paths().is_empty(),
        "must make zero HTTP calls for disallowed repo"
    );
}

#[test]
fn b04_cleanup_revoked_repo_purged_immediately_and_delete_data_empties_store() {
    let server = MockGithubServer::start();
    let host = FakeHost::new(vec!["acme/app"]);
    let client = GithubClient::new(&server.base_url, "test-token", server.clone());

    GithubAgent::run_sync(&host, &client).expect("initial sync");
    let before = GithubAgent::call_tool(
        &host,
        &client,
        &ToolCall {
            contribution_id: "list-items".to_owned(),
            call_id: "c1".to_owned(),
            input: json!({ "query": "token" }),
        },
    )
    .expect("search before revoke");
    assert_eq!(before["count"], 1);

    // Revoke acme/app from allowed repositories.
    host.set_allowed(vec![]);
    let purged = GithubAgent::revoke_repository(&host, "acme/app").expect("purge ok");
    assert!(purged >= 1);

    let after = GithubAgent::call_tool(
        &host,
        &client,
        &ToolCall {
            contribution_id: "list-items".to_owned(),
            call_id: "c2".to_owned(),
            input: json!({ "query": "token" }),
        },
    )
    .expect("search after revoke");
    assert_eq!(after["count"], 0);

    let reqs_before = server.recorded_paths().len();
    let resync = GithubAgent::run_sync(&host, &client).expect("resync with empty allowlist");
    assert_eq!(resync["syncedRepos"], 0);
    assert_eq!(server.recorded_paths().len(), reqs_before);

    // Diagnostics report missing allowlist when empty; delete_data cleans everything.
    let diags = GithubAgent::diagnose(&host);
    assert!(diags.iter().any(|d| d.code == "no_repos_allowed"));
    let deleted = GithubAgent::delete_data(&host).expect("delete data");
    assert_eq!(deleted, 0);
    assert!(host.store.is_empty());

    // Previous 0.1.0 rollback entry works on same store contract.
    assert_eq!(previous::VERSION, "0.1.0");
    assert_eq!(previous::GithubAgentV010::HANDLERS, GithubAgent::HANDLERS);
}

#[test]
fn b04_security_rejects_non_https_ssrf_and_reports_unavailable_tls_transport() {
    for blocked in [
        "http://api.github.com/repos/acme/app/issues",
        "ftp://api.github.com/repos/acme/app/issues",
        "https://user:pass@api.example.com/repos/acme/app/issues",
        "https://127.0.0.1/repos/acme/app/issues",
        "https://localhost/repos/acme/app/issues",
        "https://10.0.0.1/repos/acme/app/issues",
        "https://172.16.0.1/repos/acme/app/issues",
        "https://192.168.1.1/repos/acme/app/issues",
        "https://169.254.169.254/latest/meta-data/",
        "https://[::1]/repos/acme/app/issues",
        "https://[::ffff:127.0.0.1]/repos/acme/app/issues",
        "https://metadata.google.internal/computeMetadata/v1/",
        "https://2130706433/repos/acme/app/issues",
    ] {
        assert!(
            validate_https_url(blocked).is_err(),
            "expected URL to be rejected: {blocked}"
        );
    }

    assert_eq!(
        validate_https_url("https://api.github.com/repos/acme/app/issues").unwrap(),
        "api.github.com"
    );

    let err = UnavailableTlsTransport
        .send(HttpRequest {
            method: "GET".to_owned(),
            url: "https://api.github.com/repos/acme/app/issues".to_owned(),
            headers: std::collections::BTreeMap::new(),
            body: None,
        })
        .unwrap_err();
    assert_eq!(err.code, "tls_transport_unavailable");
}
