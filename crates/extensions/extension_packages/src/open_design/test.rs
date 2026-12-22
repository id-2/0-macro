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

const DECK: &str = r#"<!doctype html><html><head><title>T</title><style>.a{content:"Old"}</style></head><body><!-- Old --><section data-x="Old"><h1>Old title</h1><p>Tom &amp; Jerry</p><p>Q3 &lt;draft&gt;</p></section><script>const s = "Old title";</script></body></html>"#;

#[test]
fn deck_text_is_only_visible_text() {
    assert_eq!(
        deck_text(DECK, 1024),
        "Old title\nTom & Jerry\nQ3 <draft>\n"
    );
    assert_eq!(deck_text(DECK, 5), "Old t");
}

#[test]
fn replace_text_changes_only_text_runs() {
    let edited = replace_text(
        DECK,
        &[
            Replacement {
                find: "Old title".into(),
                replace: "New <b>".into(),
            },
            Replacement {
                find: "Tom & Jerry".into(),
                replace: "A & B".into(),
            },
        ],
    )
    .unwrap();
    assert!(edited.contains("<h1>New &lt;b&gt;</h1><p>A &amp; B</p>"));
    // Markup, comments, styles and scripts keep their "Old".
    assert!(edited.contains(r#"data-x="Old""#));
    assert!(edited.contains("<!-- Old -->"));
    assert!(edited.contains(r#"content:"Old""#));
    assert!(edited.contains(r#"const s = "Old title";"#));
}

#[test]
fn text_is_read_and_quoted_with_whitespace_collapsed() {
    let deck = "<h2>\n      Quarterly\n      results&nbsp;2026\n    </h2>";
    assert_eq!(deck_text(deck, 1024), "Quarterly results 2026\n");
    let edited = replace_text(
        deck,
        &[Replacement {
            find: "Quarterly results".into(),
            replace: "Annual results".into(),
        }],
    )
    .unwrap();
    assert_eq!(edited, "<h2>\n      Annual results&nbsp;2026\n    </h2>");
}

#[test]
fn markup_inside_quoted_attributes_and_references_stay_whole() {
    let deck = r#"<p title="a > b">Q&amp;A &mdash; &#x41;nswers</p><p>banana</p>"#;
    assert_eq!(deck_text(deck, 1024), "Q&A \u{2014} Answers\nbanana\n");
    let edited = replace_text(
        deck,
        &[Replacement {
            find: "\u{2014} Answers".into(),
            replace: "- FAQ".into(),
        }],
    )
    .unwrap();
    assert_eq!(edited, r#"<p title="a > b">Q&amp;A - FAQ</p><p>banana</p>"#);
    // The quoted `>` is part of an attribute, not text.
    assert_eq!(
        replace_text(
            deck,
            &[Replacement {
                find: "a > b".into(),
                replace: "x".into(),
            }],
        ),
        Err(EditError::NotFound(0))
    );
    // Overlapping matches count as two.
    assert_eq!(
        replace_text(
            deck,
            &[Replacement {
                find: "ana".into(),
                replace: "x".into(),
            }],
        ),
        Err(EditError::Ambiguous(0))
    );
}

#[test]
fn replace_text_refuses_missing_ambiguous_and_overlapping_finds() {
    let one = |find: &str| Replacement {
        find: find.into(),
        replace: "x".into(),
    };
    assert_eq!(
        replace_text(DECK, &[one("Nope")]),
        Err(EditError::NotFound(0))
    );
    assert_eq!(
        replace_text(DECK, &[one("data-x")]),
        Err(EditError::NotFound(0))
    );
    assert_eq!(
        replace_text(DECK, &[one("Old title Tom")]),
        Err(EditError::NotFound(0))
    );
    assert_eq!(
        replace_text(DECK, &[one("Q"), one("e")]),
        Err(EditError::Ambiguous(1))
    );
    assert_eq!(
        replace_text(DECK, &[one("Old"), one("Old title")]),
        Err(EditError::Ambiguous(1))
    );
    assert_eq!(replace_text(DECK, &[one("")]), Err(EditError::Empty(0)));
}

#[test]
fn edit_input_is_bounded() {
    assert_eq!(
        deck_replacements(&json!({ "replacements": [{ "find": "a", "replace": "b" }] })),
        Ok(vec![Replacement {
            find: "a".into(),
            replace: "b".into()
        }])
    );
    assert_eq!(
        deck_replacements(&json!({ "replacements": [] })),
        Err(InvalidInput("replacements"))
    );
    assert_eq!(
        deck_document_id(&json!({})),
        Err(InvalidInput("documentId"))
    );
    assert_eq!(deck_version(&json!({ "version": 7 })), Ok(7));
    assert_eq!(
        deck_version(&json!({ "version": 0 })),
        Err(InvalidInput("version"))
    );
}
