use rox_authorization_core::models::{CredentialOrigin, RoxUserAuthentication};
use rox_authorization_inbound::CODE_EXECUTION_HEADER;

use super::*;

fn user(origin: CredentialOrigin) -> RoxUserAuthentication {
    RoxUserAuthentication {
        origin,
        agent_id: None,
        agent_via: None,
        routine_id: None,
        artifact_id: None,
        rox_user_id: RoxUserIdStr::try_from("macro|owner@example.com".to_owned()).unwrap(),
        user_context: Default::default(),
    }
}

/// An owner's API key or token may be in a program's hands, so what it changes
/// about a personal bot is proposed, as a program's changes are.
#[test]
fn only_the_owners_own_session_speaks_for_them() {
    let browser = HeaderMap::new();
    let mut code = HeaderMap::new();
    code.insert(CODE_EXECUTION_HEADER, "1".parse().unwrap());

    for (origin, headers, in_person) in [
        (CredentialOrigin::Session, &browser, true),
        (CredentialOrigin::Session, &code, false),
        (CredentialOrigin::UserApiKey, &browser, false),
        (CredentialOrigin::RoxApiJwt, &browser, false),
    ] {
        let principal = RoxAuthorization::User(user(origin.clone()));
        let caller = principal_caller(&principal, headers);
        assert_eq!(matches!(caller, BotCaller::Owner), in_person, "{origin:?}");
    }
}
