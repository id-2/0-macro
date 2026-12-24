use super::*;
use serde_json::json;

#[test]
fn validates_urls_and_selectors() {
    assert!(validate_page_url("https://example.com/app").is_ok());
    assert!(validate_page_url("http://127.0.0.1:8080/ui").is_ok());
    assert!(validate_page_url("http://localhost:3000").is_ok());
    assert!(validate_page_url("http://example.com").is_err());
    assert!(validate_page_url("javascript:alert(1)").is_err());
    assert!(validate_page_url("data:text/html,hi").is_err());
    assert!(validate_page_url("https://user:pass@example.com").is_err());

    assert!(validate_css_selector("#nav a[data-role=\"primary\"]").is_ok());
    assert!(validate_css_selector("div:not(.hidden)").is_ok());
    assert!(validate_css_selector("[unclosed").is_err());
    assert!(validate_css_selector("div)").is_err());
    assert!(validate_css_selector("<script>alert(1)</script>").is_err());
}

#[test]
fn creates_and_updates_annotation_pins() {
    let mut pins = Vec::new();
    let created = tool_create_annotation(
        &mut pins,
        &json!({
            "targetUrl": "https://example.com/docs",
            "selector": ".hero button",
            "comment": "Check focus ring",
            "severity": "warning",
            "tags": ["a11y", "A11Y", "layout"]
        }),
        "pin-1",
        "2026-12-21T00:00:00Z",
    )
    .unwrap();
    assert_eq!(created["pin"]["severity"], "warning");
    assert_eq!(pins[0].tags, vec!["a11y", "layout"]);

    let updated = tool_update_comment(
        &mut pins,
        &json!({
            "annotationId": "pin-1",
            "comment": "Focus ring verified",
            "status": "resolved"
        }),
        "2026-12-21T00:10:00Z",
    )
    .unwrap();
    assert_eq!(updated["pin"]["status"], "resolved");
    assert_eq!(updated["pin"]["comment"], "Focus ring verified");
}

#[test]
fn rejects_missing_pin_and_unsafe_create() {
    let mut pins = Vec::new();
    assert!(
        tool_create_annotation(
            &mut pins,
            &json!({
                "targetUrl": "file:///etc/passwd",
                "selector": ".a",
                "comment": "bad"
            }),
            "pin-x",
            "now",
        )
        .is_err()
    );
    assert!(
        tool_update_comment(
            &mut pins,
            &json!({ "annotationId": "nope", "comment": "hi" }),
            "now",
        )
        .is_err()
    );
}
