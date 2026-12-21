use super::*;
use serde_json::json;

fn post(body: Value) -> String {
    digest(&Action::request("POST", "/messages/channel/1", None, &body))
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
