use super::{
    CardSettings, MAX_INPUT_BYTES, MAX_TEXT_BYTES, MAX_WIDGETS, ToolErrorCode, check_markdown,
    present,
};
use serde_json::{Value, json};

fn answer_view() -> Value {
    json!({
        "view": {
            "title": "Release plan",
            "widgets": [
                { "type": "md", "markdown": "Two plans fit. See [the doc](https://rox.one/d/1)." },
                {
                    "type": "chart",
                    "kind": "bar",
                    "title": "Plan duration",
                    "labels": ["Plan A", "Plan B"],
                    "series": [{ "name": "Days", "values": [3, 5] }]
                },
                {
                    "type": "choice",
                    "choiceId": "plan",
                    "prompt": "Which plan?",
                    "options": [{ "value": "a", "label": "Plan A" }, { "value": "b", "label": "Plan B" }]
                }
            ]
        }
    })
}

/// Success: a chart and a choice come back decoded, with their text version,
/// and a repeated call with the same call id gives the same result.
#[test]
fn a_valid_view_returns_the_card_and_its_text_version() {
    let settings = CardSettings::default();
    let output = present("call-1", &answer_view(), &settings).expect("the view is allowed");
    assert_eq!(output.data["cardId"], "call-1");
    assert_eq!(output.data["view"]["widgets"][2]["choiceId"], "plan");
    let markdown = output.data["markdown"].as_str().unwrap();
    assert!(markdown.contains("| Plan A | 3 |"), "{markdown}");
    assert!(markdown.contains("- Plan B (`b`)"), "{markdown}");
    assert!(
        output
            .text
            .starts_with("Card call-1 is shown to the person.\n")
    );
    assert!(output.text.contains("Card call-1 answered:"));
    assert_eq!(present("call-1", &answer_view(), &settings), Ok(output));
}

/// Negative: a script link in Markdown is refused, by place, without the
/// value; a script in a chart label decodes and stays text.
#[test]
fn a_script_link_is_refused_and_a_script_label_stays_text() {
    let settings = CardSettings::default();
    let refused = present(
        "call-2",
        &json!({ "view": { "widgets": [{ "type": "md", "markdown": "[x](javascript:alert(1))" }] } }),
        &settings,
    )
    .expect_err("a script link is refused");
    assert_eq!(refused.code, ToolErrorCode::InvalidInput);
    assert_eq!(
        refused.problem,
        "view.widgets[0].markdown should not name a script address"
    );
    assert!(!refused.problem.contains("alert"));

    let shown = present(
        "call-3",
        &json!({ "view": { "widgets": [{
            "type": "chart", "kind": "line", "title": "Trend",
            "labels": ["<script>alert(1)</script>"],
            "series": [{ "name": "n", "values": [1] }]
        }] } }),
        &settings,
    )
    .expect("a label is text");
    let markdown = shown.data["markdown"].as_str().unwrap();
    assert!(!markdown.contains("<script>"), "{markdown}");
}

/// Negative: what would load, run or navigate is refused in Markdown.
#[test]
fn markdown_that_loads_or_navigates_is_refused() {
    let cases = [
        (
            "![chart](https://evil.example/x.png)",
            "should hold no images",
        ),
        (
            "<img src=x onerror=alert(1)>",
            "should hold no HTML tags or autolinks",
        ),
        ("<https://rox.one>", "should hold no HTML tags or autolinks"),
        (
            "[x](http://insecure.example)",
            "should link only to https or mailto addresses",
        ),
        (
            "[x](data:text/html;base64,AAAA)",
            "should link only to https or mailto addresses",
        ),
        (
            "[x][1]\n\n[1]: ftp://files.example/a",
            "should link only to https or mailto addresses",
        ),
        ("[x](VBScript:run)", "should not name a script address"),
    ];
    for (markdown, problem) in cases {
        let found = check_markdown(markdown, "view.widgets[0]").expect_err(markdown);
        assert_eq!(
            found,
            format!("view.widgets[0].markdown {problem}"),
            "{markdown}"
        );
    }
    for markdown in [
        "Plain **bold** text, a [link](https://rox.one) and [mail](mailto:a@b.c).",
        "| a | b |\n|---|---|\n| 1 | 2 |",
        "The data: 3 rows; 2 < 3.",
    ] {
        assert_eq!(
            check_markdown(markdown, "view.widgets[0]"),
            Ok(()),
            "{markdown}"
        );
    }
}

/// Negative: malformed, oversized, crowded or off-limits views are refused
/// before anything is shown.
#[test]
fn malformed_and_oversized_views_are_refused() {
    let settings = CardSettings::default();
    let many: Vec<Value> = (0..=MAX_WIDGETS)
        .map(|_| json!({ "type": "md", "markdown": "x" }))
        .collect();
    let huge = "y".repeat(MAX_INPUT_BYTES);
    let cases = [
        (json!({}), "input is missing \"view\"".to_owned()),
        (json!({ "view": {} }), "view is missing \"widgets\"".to_owned()),
        (json!({ "view": { "widgets": [] } }), "view.widgets should hold at least one widget".to_owned()),
        (
            json!({ "view": { "widgets": many } }),
            format!("view should hold at most {MAX_WIDGETS} widgets"),
        ),
        (
            json!({ "view": { "widgets": [{ "type": "md", "markdown": huge }] } }),
            format!("input should be at most {MAX_INPUT_BYTES} bytes"),
        ),
        (
            json!({ "view": { "widgets": [{ "type": "container", "children": [{ "type": "container", "children": [{ "type": "container", "children": [{ "type": "md", "markdown": "deep" }] }] }] }] } }),
            "view.widgets[0].children[0].children[0].children[0] should be nested at most 3 levels deep".to_owned(),
        ),
        (
            json!({ "view": { "widgets": [{ "type": "cards", "items": [{ "type": "document", "id": "d" }] }] } }),
            "view.widgets[0] should be a declarative widget, not a workspace entity widget".to_owned(),
        ),
        (
            json!({ "view": { "widgets": [{ "type": "chart", "kind": "bar", "title": "Comparison", "labels": ["a", "b"], "series": [{ "name": "n", "values": [1] }] }] } }),
            "view.widgets[0] should give series[0] 2 values, one per label".to_owned(),
        ),
    ];
    for (input, problem) in cases {
        let refused = present("call-4", &input, &settings).expect_err("refused");
        assert_eq!(refused.code, ToolErrorCode::InvalidInput, "{problem}");
        assert_eq!(refused.problem, problem);
    }
}

/// Negative: a widget the person switched off is refused with
/// `policy_denied`; the other widgets still pass.
#[test]
fn a_switched_off_widget_is_refused() {
    let settings = CardSettings::from_settings(&json!({ "allow-choices": false }));
    assert_eq!(
        settings,
        CardSettings {
            allow_charts: true,
            allow_choices: false
        }
    );
    let refused = present("call-5", &answer_view(), &settings).expect_err("choice is off");
    assert_eq!(refused.code.as_str(), "policy_denied");
    assert_eq!(
        refused.problem,
        "view.widgets[2] is a choice, which the person switched off; ask in text"
    );
    let no_choice = json!({ "view": { "widgets": [{ "type": "md", "markdown": "ok" }] } });
    assert!(present("call-5", &no_choice, &settings).is_ok());
}

/// Declarative widgets pass validation, while submitChoice respects allow-choices
/// and non-https images are refused.
#[test]
fn declarative_widgets_are_allowed_and_policy_checked() {
    let settings = CardSettings::default();
    let view = json!({
        "view": {
            "state": { "seats": 5.0 },
            "widgets": [
                { "type": "metric", "label": "Seats", "value": "5", "bind": "seats" },
                { "type": "callout", "title": "Note", "body": "Ready", "tone": "good" },
                { "type": "tabs", "items": [{ "value": "a", "label": "A", "children": [{ "type": "badge", "text": "ok" }] }] },
                { "type": "button", "label": "Go", "action": { "kind": "submitChoice", "choiceId": "go", "values": ["yes"] } }
            ]
        }
    });
    assert!(present("call-7", &view, &settings).is_ok());

    let no_choices = CardSettings {
        allow_charts: true,
        allow_choices: false,
    };
    let refused = present("call-7", &view, &no_choices).expect_err("submitChoice is off");
    assert_eq!(refused.code, ToolErrorCode::PolicyDenied);

    let bad_image = json!({
        "view": { "widgets": [{ "type": "image", "url": "http://example.com/x.png", "alt": "x" }] }
    });
    let refused_img = present("call-8", &bad_image, &settings).expect_err("http image refused");
    assert_eq!(refused_img.code, ToolErrorCode::InvalidInput);
}

/// The model text never exceeds the host's cut and ends on a character.
#[test]
fn the_model_text_is_cut_on_a_character() {
    let long = "ж".repeat(3000);
    let output = present(
        "call-6",
        &json!({ "view": { "widgets": [{ "type": "md", "markdown": long }] } }),
        &CardSettings::default(),
    )
    .unwrap();
    assert!(output.text.len() <= MAX_TEXT_BYTES);
    assert!(output.text.ends_with('…'));
    assert_eq!(
        output.data["markdown"].as_str().unwrap().chars().count(),
        3000
    );
}
