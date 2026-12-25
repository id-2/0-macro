use super::*;
use serde_json::json;

fn seed_thread(store: &mut MemoryReviewStore) {
    let comments = vec![
        ReviewComment {
            id: "c-md".to_owned(),
            document_id: "bundle-doc".to_owned(),
            format: DocFormat::Md,
            anchor: ReviewAnchor::Line {
                line_start: 4,
                line_end: Some(8),
            },
            author_id: "alice".to_owned(),
            body: "Tighten intro <script>x</script>".to_owned(),
            status: CommentStatus::Open,
            revision: 1,
            created_at: "2026-12-21T00:00:00Z".to_owned(),
            updated_at: "2026-12-21T00:00:00Z".to_owned(),
            resolved_by: None,
            replies: Vec::new(),
        },
        ReviewComment {
            id: "c-xlsx".to_owned(),
            document_id: "bundle-doc".to_owned(),
            format: DocFormat::Xlsx,
            anchor: ReviewAnchor::Sheet {
                sheet: "Budget".to_owned(),
                cell: "C12".to_owned(),
            },
            author_id: "bob".to_owned(),
            body: "Check sum formula".to_owned(),
            status: CommentStatus::Resolved,
            revision: 2,
            created_at: "2026-12-21T00:00:00Z".to_owned(),
            updated_at: "2026-12-21T00:01:00Z".to_owned(),
            resolved_by: Some("carol".to_owned()),
            replies: Vec::new(),
        },
    ];
    store
        .save_thread(ReviewThread {
            document_id: "bundle-doc".to_owned(),
            format: DocFormat::Md,
            revision: 1,
            comments,
        })
        .unwrap();
}

#[test]
fn validates_all_six_formats_and_anchors() {
    assert_eq!(DocFormat::detect("a.md"), DocFormat::Md);
    assert_eq!(DocFormat::detect("a.pdf"), DocFormat::Pdf);
    assert_eq!(DocFormat::detect("a.docx"), DocFormat::Docx);
    assert_eq!(DocFormat::detect("a.pptx"), DocFormat::Pptx);
    assert_eq!(DocFormat::detect("a.xlsx"), DocFormat::Xlsx);
    assert_eq!(DocFormat::detect("a.html"), DocFormat::Html);

    assert!(
        validate_anchor(&ReviewAnchor::Page {
            page: 3,
            excerpt: None
        })
        .is_ok()
    );
    assert!(
        validate_anchor(&ReviewAnchor::Slide {
            slide: 1,
            excerpt: Some("Title".to_owned())
        })
        .is_ok()
    );
    assert!(
        validate_anchor(&ReviewAnchor::Sheet {
            sheet: "Q4".to_owned(),
            cell: "AB12".to_owned()
        })
        .is_ok()
    );
    assert!(
        validate_anchor(&ReviewAnchor::Selector {
            selector: "#hero".to_owned()
        })
        .is_ok()
    );

    assert!(
        validate_anchor(&ReviewAnchor::Page {
            page: 0,
            excerpt: None
        })
        .is_err()
    );
    assert!(
        validate_anchor(&ReviewAnchor::Line {
            line_start: 10,
            line_end: Some(2)
        })
        .is_err()
    );
    assert!(
        validate_anchor(&ReviewAnchor::Sheet {
            sheet: "Q4".to_owned(),
            cell: "0A".to_owned()
        })
        .is_err()
    );
}

#[test]
fn list_reply_resolve_reopen_and_export_work_with_revision_guard() {
    let mut store = MemoryReviewStore::default();
    seed_thread(&mut store);

    let open_only = DocReview::dispatch(
        &mut store,
        "toolListComments",
        &json!({ "documentId": "bundle-doc", "status": "open" }),
        "agent",
    )
    .unwrap();
    assert_eq!(open_only["comments"].as_array().unwrap().len(), 1);

    let conflict = DocReview::dispatch(
        &mut store,
        "toolResolveComment",
        &json!({
            "documentId": "bundle-doc",
            "commentId": "c-md",
            "action": "resolve",
            "ifRevision": 9
        }),
        "reviewer",
    );
    assert_eq!(conflict.unwrap_err().code, "revision_conflict");

    let replied = DocReview::dispatch(
        &mut store,
        "toolResolveComment",
        &json!({
            "documentId": "bundle-doc",
            "commentId": "c-md",
            "action": "reply",
            "body": "Trimmed to two sentences.",
            "ifRevision": 1
        }),
        "dana",
    )
    .unwrap();
    assert_eq!(replied["revision"], 2);
    assert_eq!(replied["replies"].as_array().unwrap().len(), 1);

    let resolved = DocReview::dispatch(
        &mut store,
        "toolResolveComment",
        &json!({
            "documentId": "bundle-doc",
            "commentId": "c-md",
            "action": "resolve",
            "ifRevision": 2
        }),
        "dana",
    )
    .unwrap();
    assert_eq!(resolved["status"], "resolved");

    let md = DocReview::dispatch(
        &mut store,
        "toolExportReview",
        &json!({ "documentId": "bundle-doc", "format": "markdown", "status": "all" }),
        "dana",
    )
    .unwrap();
    let content = md["content"].as_str().unwrap();
    assert!(content.contains("Lines 4-8"));
    assert!(content.contains("Budget!C12"));
    assert!(content.contains("&lt;script&gt;x&lt;/script&gt;"));
    assert!(!content.contains("<script>"));

    let json_export = DocReview::dispatch(
        &mut store,
        "toolExportReview",
        &json!({ "documentId": "bundle-doc", "format": "json", "status": "resolved" }),
        "dana",
    )
    .unwrap();
    assert_eq!(json_export["counts"]["resolved"], 2);

    let unknown = DocReview::dispatch(&mut store, "nope", &json!({}), "dana");
    assert_eq!(unknown.unwrap_err().code, "not_found");
}

#[test]
fn import_bundle_rejects_unsafe_paths_oversized_and_malformed_payloads() {
    let mut store = MemoryReviewStore::default();
    assert!(!is_safe_import_path("../etc/passwd"));
    assert!(!is_safe_import_path("/abs/file.pdf"));
    assert!(!is_safe_import_path("file:///tmp/x.pdf"));
    assert!(is_safe_import_path("docs/review.pdf"));

    assert_eq!(
        DocReview::import_bundle(&mut store, "doc-1", "not-json", 4096)
            .unwrap_err()
            .code,
        "bundle_malformed"
    );
    assert_eq!(
        DocReview::import_bundle(
            &mut store,
            "doc-1",
            r#"{"sourcePath":"../secret.pdf","comments":[]}"#,
            4096
        )
        .unwrap_err()
        .code,
        "bundle_unsafe_path"
    );
    assert_eq!(
        DocReview::import_bundle(&mut store, "doc-1", &"{}".repeat(100), 32)
            .unwrap_err()
            .code,
        "bundle_too_large"
    );

    let valid = json!({
        "sourcePath": "specs/architecture.pdf",
        "format": "pdf",
        "comments": [{
            "id": "p-1",
            "anchor": { "kind": "page", "page": 2 },
            "authorId": "reviewer",
            "body": "Update diagram",
            "status": "open"
        }]
    })
    .to_string();
    assert_eq!(
        DocReview::import_bundle(&mut store, "doc-1", &valid, MAX_IMPORT_BYTES).unwrap(),
        (1, 1)
    );
    assert_eq!(
        DocReview::import_bundle(&mut store, "doc-1", &valid, MAX_IMPORT_BYTES).unwrap(),
        (0, 1)
    );
}
