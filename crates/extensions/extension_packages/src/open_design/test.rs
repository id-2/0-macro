use std::collections::BTreeSet;
use std::path::Path;

use serde_json::json;

use super::*;

#[test]
fn templates_match_the_vendored_directories() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join(
        "../../../apps/web/src/extensions/rox.open-design/vendor/open-design/design-templates",
    );
    let vendored: BTreeSet<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| {
            let name = entry.unwrap().file_name().into_string().unwrap();
            name.strip_prefix("html-ppt-").unwrap().to_owned()
        })
        .collect();
    let listed: BTreeSet<String> = TEMPLATES.iter().map(|(id, _)| (*id).to_owned()).collect();
    assert_eq!(listed, vendored);
}

#[test]
fn create_deck_accepts_only_known_templates_and_a_title() {
    let output =
        create_deck(&json!({ "templateId": "zhangzara-coral", "title": " Q3 plan " })).unwrap();
    assert_eq!(
        output.data,
        json!({ "templateId": "zhangzara-coral", "title": "Q3 plan" })
    );
    assert_eq!(
        create_deck(&json!({ "templateId": "other", "title": "X" })),
        Err(InvalidInput("templateId"))
    );
    assert_eq!(
        create_deck(&json!({ "templateId": "zhangzara-coral", "title": "  " })),
        Err(InvalidInput("title"))
    );
    let long = "x".repeat(MAX_TITLE_CHARS + 1);
    assert_eq!(
        create_deck(&json!({ "templateId": "zhangzara-coral", "title": long })),
        Err(InvalidInput("title"))
    );
}

#[test]
fn choose_template_hands_the_topic_to_the_card() {
    let output = choose_template(&json!({ "topic": "Coffee" })).unwrap();
    assert_eq!(output.data, json!({ "topic": "Coffee" }));
    assert!(output.text.contains("zhangzara-coral (Coral)"));
    assert_eq!(choose_template(&json!({})), Err(InvalidInput("topic")));
}
