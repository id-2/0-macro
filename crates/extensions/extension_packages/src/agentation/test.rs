use super::*;
use serde_json::json;

fn sample_items() -> Vec<UiAnnotation> {
    vec![
        UiAnnotation {
            id: "ann-1".to_owned(),
            route: "/workspace/docs".to_owned(),
            selector: ".toolbar".to_owned(),
            component_path: "apps/web/src/Toolbar.tsx".to_owned(),
            comment: "Align icons".to_owned(),
            status: AnnotationStatus::Pending,
            created_at: "2026-12-21T00:00:00Z".to_owned(),
            updated_at: "2026-12-21T00:00:00Z".to_owned(),
            replies: Vec::new(),
        },
        UiAnnotation {
            id: "ann-2".to_owned(),
            route: "/settings".to_owned(),
            selector: "#save".to_owned(),
            component_path: "apps/web/src/Settings.tsx".to_owned(),
            comment: "Clipped label".to_owned(),
            status: AnnotationStatus::Resolved,
            created_at: "2026-12-21T00:00:00Z".to_owned(),
            updated_at: "2026-12-21T00:00:00Z".to_owned(),
            replies: Vec::new(),
        },
    ]
}

#[test]
fn validates_route_selector_and_component() {
    assert!(validate_route("/workspace").is_ok());
    assert!(validate_route("//evil.example").is_err());
    assert!(validate_route("javascript:alert(1)").is_err());
    assert!(validate_selector("[data-id='a']").is_ok());
    assert!(validate_selector("<script>x</script>").is_err());
    assert!(validate_component_path("src/Panel.tsx").is_ok());
    assert!(validate_component_path("../escape").is_err());
}

#[test]
fn lists_acknowledges_replies_and_resolves() {
    let mut items = sample_items();

    let listed = tool_list_pending(&items, &json!({ "status": "pending" })).unwrap();
    assert_eq!(listed["count"], 1);
    assert_eq!(listed["pendingCount"], 1);

    let ack = tool_acknowledge(
        &mut items,
        &json!({ "annotationId": "ann-1", "note": "Investigating" }),
        "2026-12-21T00:05:00Z",
    )
    .unwrap();
    assert_eq!(ack["annotation"]["status"], "acknowledged");
    assert_eq!(items[0].replies.len(), 1);

    let rep = tool_reply(
        &mut items,
        &json!({ "annotationId": "ann-1", "body": "Flex gap updated", "author": "agent" }),
        "2026-12-21T00:06:00Z",
    )
    .unwrap();
    assert_eq!(rep["reply"]["author"], "agent");
    assert_eq!(items[0].replies.len(), 2);

    let res = tool_resolve(
        &mut items,
        &json!({ "annotationId": "ann-1", "status": "resolved", "summary": "Fixed" }),
        "2026-12-21T00:07:00Z",
    )
    .unwrap();
    assert_eq!(res["annotation"]["status"], "resolved");
    assert_eq!(items[0].replies.len(), 3);
}

#[test]
fn rejects_unknown_id_and_invalid_status() {
    let mut items = sample_items();
    assert!(tool_acknowledge(&mut items, &json!({ "annotationId": "missing" }), "now").is_err());
    assert!(tool_list_pending(&items, &json!({ "status": "unknown" })).is_err());
    assert!(
        tool_resolve(
            &mut items,
            &json!({ "annotationId": "ann-1", "status": "open" }),
            "now"
        )
        .is_err()
    );
    assert!(
        tool_reply(
            &mut items,
            &json!({ "annotationId": "ann-1", "body": "   " }),
            "now"
        )
        .is_err()
    );
}
