use local_services_core::{bundle::DataFormats, choice::Choice};

use super::*;

fn home() -> tempfile::TempDir {
    tempfile::tempdir().unwrap()
}

#[tokio::test]
async fn a_link_that_changes_something_only_asks() {
    let home = home();
    let link = "rox:///services/modules/search/load".to_owned();
    let command = LocalCommand::Open {
        link: link.clone(),
        confirmed: false,
    };
    let answer = run(command, Some(home.path().to_owned())).await.unwrap();
    let answer: serde_json::Value = serde_json::from_str(&answer).unwrap();
    assert_eq!(answer["needsConfirmation"], true);
    assert_eq!(answer["link"], link);
    assert_eq!(std::fs::read_dir(home.path()).unwrap().count(), 0);
}

#[tokio::test]
async fn a_foreign_link_is_an_error() {
    let command = LocalCommand::Open {
        link: "rox:///open?to=%2Fmd%2F1".to_owned(),
        confirmed: true,
    };
    let error = run(command, Some(home().path().to_owned()))
        .await
        .unwrap_err();
    assert!(matches!(
        error,
        LocalCommandError::Link(UriError::NotAServicesLink)
    ));
}

#[test]
fn the_table_says_when_nothing_is_known() {
    let report = Report::new(&Choice::default(), None, &DataFormats::default(), &None, 0);
    let table = table(&report);
    assert!(table.contains("does not answer"));
    assert!(
        table
            .lines()
            .any(|line| line.starts_with("notes") && line.contains("unknown"))
    );
    assert!(!table.lines().any(|line| line.starts_with("mail-")));
}

#[tokio::test]
async fn a_failure_names_its_cause() {
    let home = home();
    std::fs::create_dir(home.path().join("local-modules.json")).unwrap();
    let error = run(LocalCommand::Plan, Some(home.path().to_owned()))
        .await
        .unwrap_err();
    let text = with_causes(&error);
    assert!(text.starts_with("a file of the local installation: "));
    assert!(text.contains("local-modules.json: "), "{text}");
}
