use super::*;
use serde_json::json;

/// SHA-256 of `macro|user@example.com`; `personId.test.ts` checks the same.
const PERSON: &str = "40ee6e4ff273c794401bce3b33dd7ce1e5012d30e4e958c50197b69687feeaad";

#[test]
fn every_form_of_one_address_gives_one_id() {
    for text in [
        "macro|user@example.com",
        "macro%7Cuser%40example.com",
        "User@Example.com",
        "user%40example.com",
    ] {
        assert_eq!(hash_emails(text), PERSON, "{text}");
    }
}

#[test]
fn addresses_inside_text_are_replaced_and_the_rest_is_kept() {
    assert_eq!(
        hash_emails("/people/user%40example.com?tab=mail"),
        format!("/people/{PERSON}?tab=mail")
    );
    assert_eq!(hash_emails("pkg@1.2.3 and @team"), "pkg@1.2.3 and @team");
}

#[test]
fn nested_properties_are_hashed() {
    let mut value = json!({
        "owner_id": "macro|user@example.com",
        "$groups": { "team": "t1" },
        "invited": ["user@example.com", 3, null],
    });
    hash_emails_in(&mut value);
    assert_eq!(
        value,
        json!({
            "owner_id": PERSON,
            "$groups": { "team": "t1" },
            "invited": [PERSON, 3, null],
        })
    );
}
