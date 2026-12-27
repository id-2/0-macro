use super::*;
use serde_json::json;

fn post(body: Value) -> String {
    digest(&Action::request("POST", "/messages/channel/1", None, &body))
}

/// A connected app's own field may be named like one of the SDK's retry keys and
/// still say what happens, such as which payment is repeated.
#[test]
fn every_argument_of_a_connected_app_is_part_of_the_approval() {
    let call = |key: &str| {
        let arguments = json!({"title": "Pay", "operationId": key});
        [
            digest(&Action::connected_tool("bank", "create_order", &arguments)),
            digest(&Action::connected_tool(
                "bank",
                "create_order",
                &json!({"body": arguments}),
            )),
        ]
    };
    for (one, other) in call("1").iter().zip(&call("2")) {
        assert_ne!(one, other);
    }
}

/// A page is read again while its owner thinks, and every reading numbers its
/// elements anew.
#[test]
fn an_approved_step_on_a_website_is_the_same_after_another_reading() {
    let step = |more: Value| {
        let mut arguments = json!({
            "browserSessionId": "browser-1", "ref": "a1-2", "action": "fill",
            "host": "shop.example.com", "role": "textbox", "name": "City", "value": "Oslo",
        });
        for (field, value) in more.as_object().unwrap() {
            arguments[field] = value.clone();
        }
        digest(&Action::tool(
            "ext__rox_agent_browser__browser_run",
            &arguments,
        ))
    };
    let asked = step(json!({}));
    assert_eq!(asked, step(json!({"ref": "b7-3"})));
    assert_eq!(
        asked,
        step(json!({"ref": "b7-3", "browserSessionId": "browser-2"}))
    );
    for changed in [
        json!({"host": "evil.example.net"}),
        json!({"role": "button"}),
        json!({"name": "Card number"}),
        json!({"action": "click"}),
        json!({"value": "Bergen"}),
        json!({"selector": "#pay"}),
    ] {
        assert_ne!(asked, step(changed.clone()), "{changed}");
    }
    // Without a name only its place tells which element it is.
    let nameless = |place: &str| step(json!({"name": "", "ref": place}));
    assert_ne!(nameless("a1-2"), nameless("b7-3"));
}

/// The order of fields and the SDK's own retry keys say nothing about what an
/// action does. Everything else is part of what the owner approved.
#[test]
fn an_approval_is_for_the_content_and_not_for_one_attempt() {
    let asked = post(json!({"content": "Hi", "nonce": "1", "options": {"a": 1, "b": [1, 2]}}));
    assert_eq!(
        asked,
        post(json!({"options": {"b": [1, 2], "a": 1}, "content": "Hi", "nonce": "2"}))
    );
    for changed in [
        json!({"content": "Hi!", "options": {"a": 1, "b": [1, 2]}}),
        json!({"content": "Hi", "options": {"a": 1, "b": [2, 1]}}),
        json!({"content": "Hi", "options": {"a": 1, "b": [1, 2], "nonce": "1"}}),
        json!({"content": "Hi", "options": {"a": 1, "b": [1, 2]}, "attachments": []}),
    ] {
        assert_ne!(asked, post(changed.clone()), "{changed}");
    }
    let body = json!({"content": "Hi"});
    assert_ne!(
        digest(&Action::request("POST", "/messages/channel/1", None, &body)),
        digest(&Action::request("POST", "/messages/channel/2", None, &body)),
    );
    assert_ne!(
        digest(&Action::request("POST", "/messages/channel/1", None, &body)),
        digest(&Action::request(
            "POST",
            "/messages/channel/1",
            Some("silent=0"),
            &body
        )),
    );
}
