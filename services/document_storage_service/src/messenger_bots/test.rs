use super::*;

#[test]
fn nothing_is_on_unless_it_is_named() {
    let messengers = |names| setup(names, Some("alias/bots"), None).unwrap().messengers;
    assert!(setup(None, None, None).unwrap().messengers.is_empty());
    assert!(messengers(Some(" , ")).is_empty());
    assert_eq!(messengers(Some("telegram")).names(), ["telegram"]);
    assert_eq!(
        messengers(Some("vk_teams, bitrix24,lark")).names(),
        ["bitrix24", "lark", "vk_teams"]
    );
}

#[test]
fn an_incomplete_or_unknown_setup_stops_the_service() {
    assert!(setup(Some("telegram"), None, None).is_err());
    assert!(setup(Some("telegram,whatsapp"), Some("alias/bots"), None).is_err());
    // MAX's certificate is not one that systems trust.
    assert!(setup(Some("max"), Some("alias/bots"), None).is_err());
    assert!(setup(Some("max"), Some("alias/bots"), Some("not a certificate")).is_err());
    assert!(setup(Some("icq"), Some("alias/bots"), None).is_err());
}
