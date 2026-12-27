//! Unit tests for `rox.forage`.

use serde_json::json;

use super::{Forage, HANDLERS, validate_https_url};

#[test]
fn handlers_match_manifest() {
    assert_eq!(HANDLERS, &["toolSearch", "toolFetch", "toolDiff"]);
}

#[test]
fn enforces_https_only_urls() {
    assert!(validate_https_url("https://docs.rs/serde").is_ok());
    assert!(validate_https_url("http://docs.rs/serde").is_err());
    assert!(validate_https_url("javascript:alert(1)").is_err());
    assert!(validate_https_url("https://user@example.com/serde").is_err());
}

#[test]
fn hashes_searches_and_diffs_snapshots() {
    let mut forage = Forage::new();
    let s1 = forage
        .store_snapshot("https://docs.rs/serde", "line a\nline b")
        .unwrap();
    let s2 = forage
        .store_snapshot("https://docs.rs/serde", "line a\nline c")
        .unwrap();
    assert_ne!(s1.content_hash, s2.content_hash);

    let hits = forage.tool_search(&json!({ "query": "serde" })).unwrap();
    assert_eq!(hits["results"].as_array().unwrap().len(), 2);

    let diff = forage
        .tool_diff(&json!({
            "beforeSnapshotId": s1.id,
            "afterSnapshotId": s2.id
        }))
        .unwrap();
    assert_eq!(diff["additions"], 1);
    assert_eq!(diff["deletions"], 1);
    assert!(diff["patch"].as_str().unwrap().contains("+line c"));
}
