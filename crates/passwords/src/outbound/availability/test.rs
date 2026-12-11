use super::*;
use macro_user_id::{cowlike::CowLike, user_id::MacroUserIdStr};
use std::sync::atomic::{AtomicUsize, Ordering};

/// The key that gated human admission before the rollout completed. Nothing
/// reads it now; the tests below prove it neither admits nor refuses anyone.
const RETIRED_HUMAN_KEY: &str = "enable-passwords-v1";

// Human readiness must never reach the flag transport.
struct UnreadFlags {
    loads: AtomicUsize,
}
impl FeatureFlags for UnreadFlags {
    async fn load(&self, _: &MacroUserIdStr<'_>) -> Result<FlagSnapshot, rootcause::Report> {
        self.loads.fetch_add(1, Ordering::SeqCst);
        Err(rootcause::report!("synthetic flag load failure"))
    }
}

#[test]
fn human_readiness_follows_provider_configuration_and_never_loads_flags() {
    for configured in [false, true] {
        let availability = PasswordAvailability {
            flags: UnreadFlags {
                loads: AtomicUsize::new(0),
            },
            provider_configured: configured,
        };
        let readiness = availability.require_provider();
        if configured {
            assert!(readiness.is_ok());
        } else {
            assert!(matches!(readiness, Err(Error::Unavailable)));
        }
        assert_eq!(availability.flags.loads.load(Ordering::SeqCst), 0);
    }
}

// The agent's own snapshot; the responsible human is never evaluated.
struct AgentFlags {
    result: Result<FlagSnapshot, String>,
    loads: AtomicUsize,
}
impl FeatureFlags for AgentFlags {
    async fn load(&self, user: &MacroUserIdStr<'_>) -> Result<FlagSnapshot, rootcause::Report> {
        assert_eq!(user.as_ref(), "macro|agent@example.test");
        self.loads.fetch_add(1, Ordering::SeqCst);
        self.result
            .clone()
            .map_err(|_| rootcause::report!("synthetic flag load failure"))
    }
}

#[tokio::test]
async fn agent_vault_requires_only_its_own_key_and_fails_closed() {
    let keys = |values: &[(&str, bool)]| {
        Ok(FlagSnapshot::new(values.iter().map(|(key, value)| {
            ((*key).to_owned(), FlagValue::Boolean(*value))
        })))
    };
    for (result, expected) in [
        (keys(&[(AGENT_VAULT_FLAG, true)]), true),
        // The retired human key no longer takes part, whatever it says.
        (
            keys(&[(RETIRED_HUMAN_KEY, false), (AGENT_VAULT_FLAG, true)]),
            true,
        ),
        (
            keys(&[(RETIRED_HUMAN_KEY, true), (AGENT_VAULT_FLAG, false)]),
            false,
        ),
        (keys(&[(RETIRED_HUMAN_KEY, true)]), false),
        (keys(&[(AGENT_VAULT_FLAG, false)]), false),
        (Ok(FlagSnapshot::default()), false),
        (Err("remote evaluation failed".to_owned()), false),
    ] {
        let availability = PasswordAvailability {
            flags: AgentFlags {
                result,
                loads: AtomicUsize::new(0),
            },
            provider_configured: true,
        };
        let agent = MacroUserIdStr::parse_from_str("macro|agent@example.test")
            .unwrap()
            .into_owned();
        assert_eq!(availability.agent_vault_enabled(&agent).await, expected);
        assert_eq!(availability.flags.loads.load(Ordering::SeqCst), 1);
    }
}

#[tokio::test]
async fn local_snapshot_turns_on_the_agent_vault_key_and_nothing_else() {
    let user = MacroUserIdStr::parse_from_str("macro|human@example.test")
        .unwrap()
        .into_owned();
    let snapshot = LocalPasswordsFlags.load(&user).await.unwrap();
    assert!(snapshot.is_enabled(AGENT_VAULT_FLAG));
    assert!(!snapshot.is_enabled(RETIRED_HUMAN_KEY));
}
