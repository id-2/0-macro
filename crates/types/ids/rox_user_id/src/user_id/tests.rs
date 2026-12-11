use crate::email::ReadEmailParts;

use super::*;

#[test]
fn it_should_parse() {
    let valid_emails = [
        "macro|sean@rox.one",
        "macro|sean+testing.thing@example.gc.ca",
        "macro|###hello###+weird@something-strange.world.tour",
    ];
    let res: Result<Vec<_>, _> = valid_emails
        .iter()
        .copied()
        .map(RoxUserId::parse_from_str)
        .collect();
    res.unwrap();
}

#[test]
fn it_should_fail() {
    let invalid_emails = [
        "macro|sean@rox.one ",
        "macro| sean@rox.one",
        "macro|sean@rox.one\n",
        "macro|\nsean@rox.one",
        "macro|sean..aye@rox.one",
        "macro|sean@@rox.one",
        "schmacro|sean@rox.one",
    ];
    invalid_emails
        .iter()
        .copied()
        .map(RoxUserId::parse_from_str)
        .for_each(|res| {
            res.unwrap_err();
        });
}

#[test]
fn email_works() {
    let id = RoxUserId::parse_from_str("macro|###hello###+weird@something-strange.world.tour")
        .unwrap();

    dbg!(&id);

    assert_eq!(
        id.email_part().email_str(),
        "###hello###+weird@something-strange.world.tour"
    );
}

#[test]
fn domain_part_works() {
    let id = RoxUserId::parse_from_str("macro|###hello###+weird@something-strange.world.tour")
        .unwrap();

    dbg!(&id);

    assert_eq!(
        id.email_part().domain_part(),
        "something-strange.world.tour"
    );
}

#[test]
fn local_part_works() {
    let id = RoxUserId::parse_from_str("macro|###hello###+weird@something-strange.world.tour")
        .unwrap();

    dbg!(&id);

    assert_eq!(id.email_part().local_part(), "###hello###+weird");
}

#[test]
fn casing_matters_for_prefix() {
    let _id = RoxUserId::parse_from_str("macRo|###hello###+weird@something-strange.world.tour")
        .unwrap_err();
}

#[test]
fn incomplete_input_does_not_panic() {
    assert!(RoxUserId::parse_from_str("").is_err());
    assert!(RoxUserId::parse_from_str("macro").is_err());
    assert!(RoxUserId::parse_from_str("macro|").is_err());
}

#[test]
fn casing_ignored_for_email() {
    let id = RoxUserId::parse_from_str("macro|###hello###+WEIRD@something-strange.world.tour")
        .unwrap();

    assert_eq!(id.email_part().local_part(), "###hello###+WEIRD");
}

#[test]
fn debug_output_is_simple_string() {
    let id = RoxUserId::parse_from_str("macro|hutch@rox.one").unwrap();
    assert_eq!(format!("{:?}", id), "macro|hutch@rox.one");

    let id_str = RoxUserIdStr::parse_from_str("macro|hutch@rox.one").unwrap();
    assert_eq!(format!("{:?}", id_str), "macro|hutch@rox.one");
}

#[test]
fn rox_domain_without_registry_grant_is_not_staff() {
    let id = RoxUserIdStr::parse_from_str("macro|newuser@rox.one").unwrap();
    assert!(!id.is_macro_staff());
}

#[test]
fn registered_staff_is_admitted_but_plus_alias_is_rejected() {
    let _grant = crate::staff::ScopedStaffGrant::grant("macro|verified-staff@rox.one");

    let staff = RoxUserIdStr::parse_from_str("macro|verified-staff@rox.one").unwrap();
    assert!(staff.is_macro_staff());

    let plus_alias = RoxUserIdStr::parse_from_str("macro|verified-staff+notify@rox.one").unwrap();
    assert!(!plus_alias.is_macro_staff());
}

#[test]
fn non_macro_domains_are_not_staff() {
    let id = RoxUserIdStr::parse_from_str("macro|teo@example.com").unwrap();
    assert!(!id.is_macro_staff());
}

#[test]
fn it_should_fail_this() {
    RoxUserIdStr::parse_from_str("macro|a'or$1=$1or'x'='x@y.com").unwrap_err();
}
