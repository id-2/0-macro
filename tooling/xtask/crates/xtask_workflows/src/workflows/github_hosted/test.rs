use gh_workflow::JobKind;

use super::github_hosted;
use crate::workflows::{WORKFLOWS, cloud_storage_tests, pr_ci};

/// GitHub queues a job until a runner with its label appears, and this
/// repository has none from Namespace.
#[test]
fn checks_and_main_tests_need_no_namespace_runner() {
    let mut files: Vec<String> = pr_ci::called_files();
    files.extend(
        [
            "pr-ci.yml",
            "pr-privacy-check.yml",
            "main_tests.yml",
            "web-app-tests.yml",
            "cloud_storage_tests.yml",
        ]
        .map(str::to_owned),
    );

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

/// The workspace compiles cold there, on 4 vCPUs instead of 32.
#[test]
fn the_nextest_job_fits_a_github_hosted_machine() {
    let jobs = github_hosted(cloud_storage_tests::cloud_storage_tests())
        .jobs
        .expect("the workflow has jobs");
    let Some(JobKind::Run(test)) = jobs.get("test") else {
        panic!("test is not a job of its own");
    };

    assert_eq!(test.timeout_minutes, Some(360));
    let env = test.env.as_ref().expect("the job sets its environment");
    assert_eq!(env.0["NEXTEST_TEST_THREADS"], "4");
}
