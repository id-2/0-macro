use super::*;

fn parsed(raw: &str) -> Vec<(String, Option<String>)> {
    parse_address_list(raw)
        .into_iter()
        .map(|address| (address.email_address, address.name))
        .collect()
}

#[test]
fn an_encoded_name_with_a_comma_is_one_address() {
    // "Кот, Кит" and "Cat"
    let raw = "=?UTF-8?B?0JrQvtGCLCDQmtC40YI=?= <One@example.com>, Cat <two@example.com>";
    assert_eq!(
        parsed(raw),
        [
            ("one@example.com".to_owned(), Some("Кот, Кит".to_owned())),
            ("two@example.com".to_owned(), Some("Cat".to_owned())),
        ]
    );
}

#[test]
fn a_name_loses_its_nul_characters() {
    // "a\0b"
    assert_eq!(
        parsed("=?UTF-8?B?YQBi?= <one@example.com>"),
        [("one@example.com".to_owned(), Some("ab".to_owned()))]
    );
}
