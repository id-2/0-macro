use feature_flags_core::fake::FakeFeatureFlags;
use rox_user_id::cowlike::CowLike;
use {feature_flags_core::FlagSnapshot, feature_flags_core::FlagValue};

use super::*;

const AGENT: &str = "macro|sam-rivera-abc123@agents.macro.invalid";
const CREATOR: &str = "macro|admin@rox.one";

fn user(id: &str) -> RoxUserIdStr<'static> {
    RoxUserIdStr::parse_from_str(id).unwrap().into_owned()
}

fn rollout(on: bool) -> Result<FlagSnapshot, String> {
    Ok(FlagSnapshot::new([(
        AGENT_TEAMMATES_FLAG.into(),
        FlagValue::Boolean(on),
    )]))
}

fn invited_by_creator() -> FakeAgentCreators {
    let mut creators = FakeAgentCreators::default();
    creators.set(user(AGENT), user(CREATOR));
    creators
}

#[tokio::test]
async fn an_agent_follows_its_creators_rollout_not_its_own() {
    let mut flags = FakeFeatureFlags::default();
    flags.set(user(CREATOR), rollout(true));
    flags.set(user(AGENT), rollout(false));

    assert!(agent_teammates_enabled(&invited_by_creator(), Some(&flags), &user(AGENT)).await);
}

#[tokio::test]
async fn with_the_rollout_off_for_its_creator_an_agent_is_off() {
    let mut flags = FakeFeatureFlags::default();
    flags.set(user(CREATOR), rollout(false));
    flags.set(user(AGENT), rollout(true));

    assert!(!agent_teammates_enabled(&invited_by_creator(), Some(&flags), &user(AGENT)).await);
}

#[tokio::test]
async fn an_agent_without_a_creator_is_off() {
    let mut flags = FakeFeatureFlags::default();
    flags.set(user(AGENT), rollout(true));

    assert!(
        !agent_teammates_enabled(&FakeAgentCreators::default(), Some(&flags), &user(AGENT)).await
    );
}

#[tokio::test]
async fn without_a_flag_provider_an_invited_agent_is_on() {
    assert!(
        agent_teammates_enabled(
            &invited_by_creator(),
            None::<&FakeFeatureFlags>,
            &user(AGENT)
        )
        .await
    );
}

#[tokio::test]
async fn without_a_flag_provider_an_agent_without_a_creator_is_still_off() {
    assert!(
        !agent_teammates_enabled(
            &FakeAgentCreators::default(),
            None::<&FakeFeatureFlags>,
            &user(AGENT)
        )
        .await
    );
}

#[tokio::test]
async fn when_the_creators_flags_fail_to_load_an_agent_is_on() {
    let mut failing = FakeFeatureFlags::default();
    failing.set(user(CREATOR), Err("PostHog is down".to_owned()));
    assert!(agent_teammates_enabled(&invited_by_creator(), Some(&failing), &user(AGENT)).await);
}

#[tokio::test]
async fn when_the_provider_does_not_know_the_key_an_agent_is_on() {
    let mut flags = FakeFeatureFlags::default();
    flags.set(user(CREATOR), Ok(FlagSnapshot::default()));
    assert!(agent_teammates_enabled(&invited_by_creator(), Some(&flags), &user(AGENT)).await);
}
