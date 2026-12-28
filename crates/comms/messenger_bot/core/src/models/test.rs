use super::*;

#[test]
fn a_remote_id_names_the_account_and_the_chat() {
    let account = Uuid::now_v7();
    let remote_id = external_remote_id(account, "-100:7");
    assert_eq!(parse_remote_id(&remote_id), Some((account, "-100:7")));
    assert_eq!(parse_remote_id("-1007"), None);
    assert_eq!(parse_remote_id(&format!("{account}:")), None);
}

#[test]
fn a_person_is_the_same_in_one_chat_only() {
    let (chat, other) = (Uuid::now_v7(), Uuid::now_v7());
    assert_eq!(person_id(chat, "42"), person_id(chat, "42"));
    assert_ne!(person_id(chat, "42"), person_id(other, "42"));
    assert_ne!(person_id(chat, "42"), person_id(chat, "43"));
}
