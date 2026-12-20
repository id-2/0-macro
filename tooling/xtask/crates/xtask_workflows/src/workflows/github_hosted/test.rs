use crate::workflows::{WORKFLOWS, pr_ci};

/// GitHub queues a job until a runner with its label appears, and this
/// repository has none from Namespace.
#[test]
fn pull_request_checks_need_no_namespace_runner() {
    let mut files: Vec<String> = pr_ci::called_files();
    files.extend(["pr-ci.yml".to_owned(), "pr-privacy-check.yml".to_owned()]);

    for file in files {
        let workflow = WORKFLOWS
            .iter()
            .find(|workflow| workflow.file_name == file)
            .unwrap_or_else(|| panic!("{file} is not generated"));
        let yaml = (workflow.render_yaml)().expect("workflow renders");
        for needle in ["namespace-profile-", "nscloud-", "nsc cache"] {
            assert!(
                !yaml.contains(needle),
                "{file} contains {needle:?}: render it with render_on_github"
            );
        }
    }
}
