use super::*;
use serde_json::json;

fn valid_scene_json() -> String {
    json!({
        "version": 1,
        "title": "Pipeline Flow",
        "width": 640,
        "height": 240,
        "nodes": [
            { "id": "a", "label": "Input", "x": 40, "y": 80, "width": 120, "height": 52, "tone": "neutral" },
            { "id": "b", "label": "Worker", "x": 260, "y": 80, "width": 120, "height": 52, "tone": "accent" }
        ],
        "edges": [
            { "id": "e1", "from": "a", "to": "b", "label": "dispatch" }
        ],
        "steps": [
            { "id": "s1", "title": "Start", "caption": "Receive job", "activeNodeIds": ["a"], "activeEdgeIds": [] },
            { "id": "s2", "title": "Run", "caption": "Execute task", "activeNodeIds": ["b"], "activeEdgeIds": ["e1"] }
        ]
    })
    .to_string()
}

#[test]
fn validates_scene_paths_and_rejects_traversal() {
    assert_eq!(
        validate_scene_path("docs/flow.scene.json").as_deref(),
        Some("docs/flow.scene.json")
    );
    assert!(validate_scene_path("../evil.scene.json").is_none());
    assert!(validate_scene_path("/abs/flow.scene.json").is_none());
    assert!(validate_scene_path("a\\b.scene.json").is_none());
    assert!(validate_scene_path("javascript:x.scene.json").is_none());
    assert!(validate_scene_path("docs/flow.json").is_none());
}

#[test]
fn validates_scene_json_and_builds_directive() {
    let result = tool_validate(&json!({
        "sceneJson": valid_scene_json(),
        "file": "docs/flow.scene.json",
        "height": 480
    }))
    .unwrap();
    assert_eq!(result["valid"], true);
    assert_eq!(result["nodeCount"], 2);
    assert_eq!(result["edgeCount"], 1);
    assert_eq!(result["stepCount"], 2);
    assert_eq!(
        result["directive"],
        "::scene{file=\"docs/flow.scene.json\" height=480}"
    );
}

#[test]
fn rejects_broken_refs_and_duplicate_ids() {
    let bad_edge = json!({
        "version": 1,
        "title": "Bad",
        "nodes": [{ "id": "a", "label": "A", "x": 0, "y": 0 }],
        "edges": [{ "id": "e1", "from": "a", "to": "missing" }],
        "steps": [{ "id": "s1", "title": "One", "caption": "" }]
    })
    .to_string();
    assert!(validate_scene_json(&bad_edge).is_err());

    let dup_node = json!({
        "version": 1,
        "title": "Dup",
        "nodes": [
            { "id": "a", "label": "A", "x": 0, "y": 0 },
            { "id": "a", "label": "B", "x": 10, "y": 10 }
        ],
        "edges": [],
        "steps": [{ "id": "s1", "title": "One", "caption": "" }]
    })
    .to_string();
    assert!(validate_scene_json(&dup_node).is_err());
}

#[test]
fn exports_zero_cdn_html_and_escapes_xss() {
    let evil = json!({
        "version": 1,
        "title": "<script>alert(1)</script>",
        "nodes": [
            { "id": "a", "label": "</script><img src=x onerror=alert(1)>", "x": 20, "y": 20 }
        ],
        "edges": [],
        "steps": [
            { "id": "s1", "title": "<b>Step</b>", "caption": "safe", "activeNodeIds": ["a"], "activeEdgeIds": [] }
        ]
    })
    .to_string();

    let exported = tool_export_html(&json!({ "sceneJson": evil })).unwrap();
    let html = exported["html"].as_str().unwrap();
    assert_eq!(exported["zeroCdn"], true);
    assert!(html.contains("Content-Security-Policy"));
    assert!(html.contains("default-src 'none'"));
    assert!(!html.contains("<script>alert(1)</script>"));
    assert!(!html.contains("</script><img"));
    assert!(!html.contains("https://"));
    assert!(html.contains("\\u003c/script\\u003e"));
}
