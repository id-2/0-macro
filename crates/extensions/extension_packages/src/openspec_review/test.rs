use super::*;
use serde_json::json;

fn seed_thread(store: &mut MemoryOpenspecStore) {
    store
        .save_thread(OpenspecThread {
            spec_id: "api-v2.spec".to_owned(),
            revision: 1,
            comments: vec![
                OpenspecComment {
                    id: "os-1".to_owned(),
                    spec_id: "api-v2.spec".to_owned(),
                    section: "Auth".to_owned(),
                    author_id: "alice".to_owned(),
                    severity: CommentSeverity::Blocker,
                    status: OpenspecStatus::Open,
                    summary: "Disable plain HTTP".to_owned(),
                    body: "Require TLS <script>x</script>".to_owned(),
                    before_snippet: "allowHttp: true".to_owned(),
                    after_snippet: "allowHttp: false".to_owned(),
                    revision: 1,
                    created_at: "2026-12-21T00:00:00Z".to_owned(),
                    updated_at: "2026-12-21T00:00:00Z".to_owned(),
                    resolved_by: None,
                    resolution_note: None,
                },
                OpenspecComment {
                    id: "os-2".to_owned(),
                    spec_id: "api-v2.spec".to_owned(),
                    section: "Quotas".to_owned(),
                    author_id: "bob".to_owned(),
                    severity: CommentSeverity::Minor,
                    status: OpenspecStatus::Dismissed,
                    summary: "Raise burst".to_owned(),
                    body: "Optional tuning".to_owned(),
                    before_snippet: "burst: 10".to_owned(),
                    after_snippet: "burst: 20".to_owned(),
                    revision: 2,
                    created_at: "2026-12-21T00:00:00Z".to_owned(),
                    updated_at: "2026-12-21T00:01:00Z".to_owned(),
                    resolved_by: Some("carol".to_owned()),
                    resolution_note: Some("Deferred".to_owned()),
                },
            ],
        })
        .unwrap();
}

#[test]
fn state_machine_and_revision_guard_protect_transitions() {
    let mut store = MemoryOpenspecStore::default();
    seed_thread(&mut store);

    let bad_rev = OpenspecReview::dispatch(
        &mut store,
        "toolApplyComment",
        &json!({
            "specId": "api-v2.spec",
            "commentId": "os-1",
            "action": "apply",
            "ifRevision": 5
        }),
        "alice",
    );
    assert_eq!(bad_rev.unwrap_err().code, "revision_conflict");

    let bad_transition = OpenspecReview::dispatch(
        &mut store,
        "toolApplyComment",
        &json!({
            "specId": "api-v2.spec",
            "commentId": "os-1",
            "action": "reopen",
            "ifRevision": 1
        }),
        "alice",
    );
    assert_eq!(bad_transition.unwrap_err().code, "invalid_transition");

    let applied = OpenspecReview::dispatch(
        &mut store,
        "toolApplyComment",
        &json!({
            "specId": "api-v2.spec",
            "commentId": "os-1",
            "action": "apply",
            "ifRevision": 1,
            "note": "Applied patch"
        }),
        "alice",
    )
    .unwrap();
    assert_eq!(applied["status"], "applied");
    assert_eq!(applied["revision"], 2);
    assert_eq!(applied["resolutionNote"], "Applied patch");

    let resolved = OpenspecReview::dispatch(
        &mut store,
        "toolApplyComment",
        &json!({
            "specId": "api-v2.spec",
            "commentId": "os-1",
            "action": "resolve",
            "ifRevision": 2
        }),
        "alice",
    )
    .unwrap();
    assert_eq!(resolved["status"], "resolved");
    assert_eq!(resolved["revision"], 3);
}

#[test]
fn list_filters_patch_builder_and_safe_markdown_export() {
    let mut store = MemoryOpenspecStore::default();
    seed_thread(&mut store);

    let blockers = OpenspecReview::dispatch(
        &mut store,
        "toolListComments",
        &json!({
            "specId": "api-v2.spec",
            "status": "open",
            "severity": "blocker"
        }),
        "agent",
    )
    .unwrap();
    let items = blockers["items"].as_array().unwrap();
    assert_eq!(items.len(), 1);
    assert!(
        items[0]["patch"]
            .as_str()
            .unwrap()
            .contains("+allowHttp: false")
    );

    let thread = store.get_thread("api-v2.spec").unwrap();
    let md = export_safe_markdown(&thread.spec_id, &thread.comments);
    assert!(md.contains("blocker=1, major=0, minor=1, nit=0"));
    assert!(md.contains("&lt;script&gt;x&lt;/script&gt;"));
    assert!(!md.contains("<script>"));

    let unknown = OpenspecReview::dispatch(&mut store, "unknown", &json!({}), "agent");
    assert_eq!(unknown.unwrap_err().code, "not_found");
}
