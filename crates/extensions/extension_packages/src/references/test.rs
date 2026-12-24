use super::*;
use serde_json::json;

#[test]
fn rejects_non_https_private_and_metadata_urls() {
    assert!(validate_https_image_url("https://images.example.com/poster.png").is_ok());
    assert!(validate_https_image_url("https://cdn.example.com:8443/img.webp?v=1").is_ok());

    let blocked = [
        "http://images.example.com/a.png",
        "javascript:alert(1)",
        "data:image/png;base64,AAAA",
        "file:///etc/passwd",
        "ftp://example.com/a.png",
        "blob:https://example.com/123",
        "//images.example.com/a.png",
        "https://user:pass@images.example.com/a.png",
        "https://localhost/a.png",
        "https://localhost./a.png",
        "https://app.local/a.png",
        "https://service.internal/a.png",
        "https://metadata.google.internal/computeMetadata/v1/",
        "https://127.0.0.1/a.png",
        "https://10.0.0.1/a.png",
        "https://172.16.5.4/a.png",
        "https://192.168.1.10/a.png",
        "https://169.254.169.254/latest/meta-data/",
        "https://0.0.0.0/a.png",
        "https://100.64.0.1/a.png",
        "https://224.0.0.1/a.png",
        "https://[::1]/a.png",
        "https://[fe80::1]/a.png",
        "https://[fc00::1]/a.png",
        "https://[::ffff:127.0.0.1]/a.png",
        "https://[::ffff:169.254.169.254]/a.png",
        "https://2130706433/a.png",
        "https://0x7f000001/a.png",
        "https://0177.0.0.1/a.png",
    ];
    for url in blocked {
        assert!(
            validate_https_image_url(url).is_err(),
            "expected blocked url: {url}"
        );
    }
}

#[test]
fn adds_pins_and_lists_references() {
    let mut items = Vec::new();
    let added = tool_add(
        &mut items,
        &json!({
            "title": "Grid Study",
            "imageUrl": "https://images.example.com/grid.png",
            "note": "Swiss 16-column layout",
            "tags": ["Grid", "Layout", "grid"],
            "targetId": "proj-1"
        }),
        "ref-1",
        "2026-12-21T00:00:00Z",
    )
    .unwrap();
    assert_eq!(added["reference"]["pinned"], false);
    assert_eq!(items[0].tags, vec!["grid", "layout"]);

    let pinned = tool_pin(
        &mut items,
        &json!({ "referenceId": "ref-1", "pinned": true }),
    )
    .unwrap();
    assert_eq!(pinned["reference"]["pinned"], true);

    let listed = tool_list(
        &items,
        &json!({ "tag": "grid", "pinnedOnly": true, "targetId": "proj-1" }),
    )
    .unwrap();
    assert_eq!(listed["count"], 1);
    assert_eq!(
        tool_list(&items, &json!({ "tag": "other" })).unwrap()["count"],
        0
    );
}
