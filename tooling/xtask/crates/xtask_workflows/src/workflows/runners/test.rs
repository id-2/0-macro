use gh_workflow::expr::typed::input;

use super::{GITHUB_LINUX, JobPriority, Runner, RunnerHost};

#[test]
fn production_starts_before_dev() {
    assert!(JobPriority::Production.value() < JobPriority::Dev.value());
}

#[test]
fn priority_follows_the_cache_tag() {
    assert_eq!(
        Runner::Mid
            .with_cache_tag("web-ci")
            .with_priority(JobPriority::Production)
            .render(RunnerHost::Namespace),
        "namespace-profile-linux-mid;overrides.cache-tag=web-ci;job.priority=10",
    );
    assert_eq!(
        Runner::Small
            .with_priority(JobPriority::Dev)
            .render(RunnerHost::Namespace),
        "namespace-profile-linux-small;job.priority=50",
    );
}

#[test]
fn a_label_without_settings_is_the_runner() {
    assert_eq!(
        Runner::Mid
            .with_cache_tag("web-ci")
            .render(RunnerHost::Namespace),
        "namespace-profile-linux-mid;overrides.cache-tag=web-ci",
    );
}

#[test]
fn environment_priority_resolves_in_the_label() {
    assert_eq!(
        Runner::Mid
            .with_environment_priority(input("environment"))
            .render(RunnerHost::Namespace),
        "namespace-profile-linux-mid;job.priority=${{ inputs.environment == 'prod' && '10' || '50' }}",
    );
}

#[test]
fn github_labels_drop_namespace_settings() {
    assert_eq!(
        Runner::Large
            .with_cache_tag("sccache-ci")
            .with_priority(JobPriority::Production)
            .render(RunnerHost::GitHub),
        GITHUB_LINUX,
    );
    assert_eq!(
        Runner::MacOsTahoeArm.label(RunnerHost::GitHub),
        "macos-latest"
    );
    assert_eq!(Runner::Windows.label(RunnerHost::GitHub), "windows-latest");
}
