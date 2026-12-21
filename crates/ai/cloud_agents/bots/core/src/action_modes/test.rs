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
