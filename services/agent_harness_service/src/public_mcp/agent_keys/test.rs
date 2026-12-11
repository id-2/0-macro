use {feature_flags_core::FlagSnapshot, feature_flags_core::fake::FakeFeatureFlags};

use super::*;

const AGENT: &str = "macro|sam-rivera-abc123@agents.macro.invalid";
const PERSON: &str = "macro|person@example.com";

fn user(id: &str) -> RoxUserIdStr<'static> {
    RoxUserIdStr::try_from(id.to_owned()).unwrap()
}

/// Every key belongs to the account named by the key itself.
struct KeysOf;

impl McpUserApiKeys for KeysOf {
    fn user<'a>(
        &'a self,
        key: &'a str,
    ) -> Pin<Box<dyn Future<Output = Option<RoxUserIdStr<'static>>> + Send + 'a>> {
        Box::pin(async move { RoxUserIdStr::try_from(key.to_owned()).ok() })
    }
}

/// [`PERSON`] invited [`AGENT`].
fn invited_by_person() -> agent_credentials::FakeAgentCreators {
    let mut creators = agent_credentials::FakeAgentCreators::default();
    creators.set(user(AGENT), user(PERSON));
    creators
}

/// The rollout on or off for [`PERSON`], who invited [`AGENT`], and the
/// other way round for the agent's own account.
fn keys(creator_rollout_on: bool) -> AgentUserApiKeys<KeysOf> {
    let mut flags = FakeFeatureFlags::default();
    flags.set(
        user(PERSON),
        Ok(FlagSnapshot::new([(
            agent_credentials::AGENT_TEAMMATES_FLAG.into(),
            feature_flags_core::FlagValue::Boolean(creator_rollout_on),
        )])),
    );
    flags.set(
        user(AGENT),
        Ok(FlagSnapshot::new([(
            agent_credentials::AGENT_TEAMMATES_FLAG.into(),
            feature_flags_core::FlagValue::Boolean(!creator_rollout_on),
        )])),
    );
    AgentUserApiKeys::new(KeysOf, BrainRollout::new(invited_by_person(), flags))
}

#[tokio::test]
async fn an_agent_with_the_rollout_on_for_its_creator_signs_in_with_its_own_key() {
    assert_eq!(keys(true).user(AGENT).await, Some(user(AGENT)));
}

#[tokio::test]
async fn a_person_or_an_agent_with_the_rollout_off_for_its_creator_is_refused() {
    // The rollout is on for the person, but they are no agent teammate.
    assert_eq!(keys(true).user(PERSON).await, None);
    // The provider answered `false` for the agent's creator.
    assert_eq!(keys(false).user(AGENT).await, None);
    // No agent directory wired: nobody is a known agent teammate.
    let unwired = AgentUserApiKeys::new(KeysOf, BrainRollout::default());
    assert_eq!(unwired.user(AGENT).await, None);
}

#[tokio::test]
async fn without_a_flag_provider_an_invited_agent_signs_in_and_a_person_does_not() {
    let keys = AgentUserApiKeys::new(
        KeysOf,
        BrainRollout::with_provider(invited_by_person(), None::<FakeFeatureFlags>),
    );
    assert_eq!(keys.user(AGENT).await, Some(user(AGENT)));
    assert_eq!(keys.user(PERSON).await, None);
}

#[tokio::test]
async fn an_invited_agent_signs_in_when_its_creators_flags_give_no_answer() {
    for result in [
        // The load failed.
        Err("flag service unavailable".to_owned()),
        // The provider does not know the key.
        Ok(FlagSnapshot::default()),
    ] {
        let mut flags = FakeFeatureFlags::default();
        flags.set(user(PERSON), result);
        let keys = AgentUserApiKeys::new(KeysOf, BrainRollout::new(invited_by_person(), flags));
        assert_eq!(keys.user(AGENT).await, Some(user(AGENT)));
    }
}
