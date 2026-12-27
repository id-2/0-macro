use super::*;
use feature_flags_core::FlagValue;
use rox_user_id::{cowlike::CowLike, user_id::RoxUserIdStr};
use std::sync::atomic::{AtomicUsize, Ordering};

/// The key that gated human admission before the rollout completed. Nothing
/// reads it now; the tests below prove it neither admits nor refuses anyone.
const RETIRED_HUMAN_KEY: &str = "enable-passwords-v1";

// Human readiness must never reach the flag transport.
struct UnreadFlags {
    loads: AtomicUsize,
}
impl FeatureFlags for UnreadFlags {
    async fn load(&self, _: &RoxUserIdStr<'_>) -> Result<FlagSnapshot, rootcause::Report> {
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

struct UserFlags {
    result: Result<FlagSnapshot, String>,
    loads: AtomicUsize,
}
impl FeatureFlags for UserFlags {
    async fn load(&self, _: &RoxUserIdStr<'_>) -> Result<FlagSnapshot, rootcause::Report> {
        self.loads.fetch_add(1, Ordering::SeqCst);
        self.result
            .clone()
            .map_err(|msg| rootcause::report!("{msg}"))
    }
}

#[tokio::test]
async fn agent_vault_reads_the_agent_teammates_product_key_for_the_given_user() {
    let keys = |values: &[(&str, bool)]| {
        Ok(FlagSnapshot::new(values.iter().map(|(key, value)| {
            ((*key).to_owned(), FlagValue::Boolean(*value))
        })))
    };
<<<<<<< HEAD
    let teammates_key = AGENT_TEAMMATES_FLAG.read_key();
||||||| 969dd62ca1
    let only = |key: &str| Ok(FlagSnapshot::new([(key.into(), FlagValue::Boolean(true))]));
=======
    let only = |key: feature_flags_core::Flag| {
        Ok(FlagSnapshot::new([(key.into(), FlagValue::Boolean(true))]))
    };
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
    for (result, expected) in [
        (keys(&[(teammates_key, true)]), true),
        (keys(&[(teammates_key, false)]), false),
        // Retired human, retired agent-vault and legacy keys never disable the `-v2` product key.
        (
            keys(&[
                (RETIRED_HUMAN_KEY, false),
                ("enable-agent-vault", false),
                (AGENT_TEAMMATES_FLAG.legacy_key(), false),
            ]),
            true,
        ),
        (
            keys(&[
                (RETIRED_HUMAN_KEY, true),
                ("enable-agent-vault", true),
                (teammates_key, false),
            ]),
            false,
        ),
        (Ok(FlagSnapshot::default()), true),
        (Err("remote evaluation failed".to_owned()), true),
    ] {
        let availability = PasswordAvailability {
            flags: UserFlags {
                result,
                loads: AtomicUsize::new(0),
            },
            provider_configured: true,
        };
        let human = RoxUserIdStr::parse_from_str("macro|human@example.test")
            .unwrap()
            .into_owned();
        assert_eq!(availability.agent_vault_enabled(&human).await, expected);
        assert_eq!(availability.flags.loads.load(Ordering::SeqCst), 1);
    }
}

#[tokio::test]
async fn local_snapshot_turns_on_the_agent_teammates_key_and_nothing_else() {
    let user = RoxUserIdStr::parse_from_str("macro|human@example.test")
        .unwrap()
        .into_owned();
    let snapshot = LocalPasswordsFlags.load(&user).await.unwrap();
    assert!(snapshot.product_enabled(AGENT_TEAMMATES_FLAG));
    assert!(snapshot.is_enabled(AGENT_TEAMMATES_FLAG.read_key()));
    assert!(!snapshot.is_enabled(RETIRED_HUMAN_KEY));
}

#[tokio::test]
async fn an_explicitly_disabled_owner_product_key_is_not_found() {
    use crate::test_support::agent_vault::*;
    use passwords_core::agent::{
        AgentError,
        service::{AgentCall, SearchQuery},
    };
    use std::sync::Arc;

    struct DisabledOwnerFlags;
    impl FeatureFlags for DisabledOwnerFlags {
        async fn load(&self, _: &RoxUserIdStr<'_>) -> Result<FlagSnapshot, rootcause::Report> {
            Ok(FlagSnapshot::new([(
                AGENT_TEAMMATES_FLAG.into(),
                FlagValue::Boolean(false),
            )]))
        }
    }
    let mut vault = vault();
    vault.service.availability = Arc::new(PasswordAvailability {
        flags: DisabledOwnerFlags,
        provider_configured: true,
    });
    let call = AgentCall {
        key_user: user(AGENT),
        team: TEAM,
        wake: Some(uuid::Uuid::now_v7().to_string()),
        run: None,
    };
    let result = vault
        .service
        .search(call, SearchQuery::parse(None, None, None))
        .await;
    assert!(matches!(result, Err(AgentError::NotFound)));
    assert_eq!(vault.agents.calls.load(Ordering::SeqCst), 0);
}
