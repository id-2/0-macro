use local_services_core::{choice::Choice, status::Report};

use super::*;

fn report() -> Report {
    Report::new(
        &Choice::default(),
        None,
        &bundle::DataFormats::default(),
        &None,
        1,
    )
}

#[test]
fn a_new_computer_has_nothing() {
    let home = tempfile::tempdir().unwrap();
    let files = Files::new(home.path().join("not-made-yet"));
    assert_eq!(files.bundle().unwrap(), None);
    assert_eq!(files.choice().unwrap(), None);
}

#[test]
fn files_of_others_in_the_directory_are_left_alone() {
    let home = tempfile::tempdir().unwrap();
    let others = ["macrod.toml", "storage-mode.json"];
    for name in others {
        std::fs::write(home.path().join(name), name).unwrap();
    }
    let files = Files::new(home.path().to_owned());
    files.set_choice("a choice").unwrap();
    files.set_data_formats("{}").unwrap();
    files.publish(&report()).unwrap();
    assert_eq!(files.choice().unwrap().as_deref(), Some("a choice"));
    for name in others {
        assert_eq!(
            std::fs::read_to_string(home.path().join(name)).unwrap(),
            name
        );
    }
}

#[cfg(unix)]
#[test]
fn only_the_status_page_is_readable_by_others() {
    use std::os::unix::fs::PermissionsExt as _;
    let home = tempfile::tempdir().unwrap();
    let files = Files::new(home.path().to_owned());
    files.set_choice("a choice").unwrap();
    files.publish(&report()).unwrap();
    let mode = |path: PathBuf| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(home.path().join("local-modules.json")), 0o600);
    assert_eq!(mode(files.status_directory().join("status.json")), 0o644);
    assert_eq!(mode(files.status_directory().join("index.html")), 0o644);
}

#[test]
fn an_unreadable_file_is_an_error_and_not_an_absent_one() {
    let home = tempfile::tempdir().unwrap();
    std::fs::create_dir(home.path().join("local-modules.json")).unwrap();
    let files = Files::new(home.path().to_owned());
    assert!(files.choice().is_err());
}

#[test]
fn a_second_command_waits_for_the_first() {
    let home = tempfile::tempdir().unwrap();
    let files = Files::new(home.path().to_owned());
    let held = files.lock().unwrap();
    let other = File::create(home.path().join("local/lock")).unwrap();
    assert!(matches!(
        other.try_lock(),
        Err(std::fs::TryLockError::WouldBlock)
    ));
    drop(held);
    other.try_lock().unwrap();
}
