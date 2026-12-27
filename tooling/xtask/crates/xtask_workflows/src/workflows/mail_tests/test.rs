use std::process::Command;

use super::SUITE;

/// The package selection the filter script emits for `selected`, the
/// packages the changes affect, with this workflow's suite.
fn selection(selected: &str) -> String {
    let script = include_str!("../scripts/compute_nextest_filter.sh");
    let start = script
        .find("if [ -n \"${SUITE_PACKAGES:-}\" ]")
        .expect("the suite package block must remain");
    let end = script[start..].find("\nfi\n").expect("block end") + start + "\nfi\n".len();
    let output = Command::new("bash")
        .arg("-c")
        .arg(format!(
            "set -euo pipefail\n{}echo \"$packages\"",
            &script[start..end]
        ))
        .env("packages", selected)
        .env("SUITE_PACKAGES", SUITE.packages)
        .output()
        .expect("run bash");
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout)
        .expect("utf-8")
        .trim()
        .to_owned()
}

/// A change that selects no package, such as one to this workflow, still
/// tests the mail service and outbound crate.
#[test]
fn a_change_selecting_nothing_tests_the_mail_packages() {
    assert_eq!(selection("none"), "email_outbound email_service");
}

#[test]
fn the_mail_packages_join_the_changed_ones_once() {
    assert_eq!(
        selection("email_service imap_engine_core"),
        "email_outbound email_service imap_engine_core"
    );
}

#[test]
fn the_full_suite_stays_the_full_suite() {
    assert_eq!(selection("all"), "all");
}
