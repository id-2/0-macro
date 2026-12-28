use super::*;

#[test]
fn a_code_mode_program_or_an_agent_token_counts_as_an_agent_run() {
    let mut program = HeaderMap::new();
    program.insert(CODE_EXECUTION_HEADER, "1".parse().unwrap());
    let browser = HeaderMap::new();

    assert!(
        is_agent_run(CredentialAttribution::Person, &program),
        "a request code mode marked, whatever its credential"
    );
    assert!(
        is_agent_run(CredentialAttribution::Agent, &browser),
        "an agent-attributed token"
    );
    assert!(
        !is_agent_run(CredentialAttribution::Routine, &browser),
        "an owner routine step may still send and create"
    );
    assert!(
        !is_agent_run(CredentialAttribution::Person, &browser),
        "a person in the app"
    );
}

#[test]
fn every_program_counts_as_a_program_run() {
    let mut program = HeaderMap::new();
    program.insert(CODE_EXECUTION_HEADER, "1".parse().unwrap());
    let browser = HeaderMap::new();

    assert!(is_program_run(CredentialAttribution::Person, &program));
    assert!(is_program_run(CredentialAttribution::Agent, &browser));
    assert!(is_program_run(CredentialAttribution::Routine, &browser));
    assert!(!is_program_run(CredentialAttribution::Person, &browser));
}

/// Any other credential of the person's may be in a program's hands, so it is
/// not them in person even when nothing marks a program.
#[test]
fn only_the_persons_own_session_without_a_program_is_in_person() {
    use rox_authorization_core::models::{AccountManagerCredential, CredentialOrigin};
    use rox_user_id::user_id::RoxUserIdStr;

    let person = || RoxUserIdStr::try_from("macro|person@example.com".to_owned()).unwrap();
    let user = |origin| RoxUserAuthentication {
        origin,
        agent_id: None,
        agent_via: None,
        routine_id: None,
        artifact_id: None,
        rox_user_id: person(),
        user_context: Default::default(),
    };
    let browser = HeaderMap::new();
    let mut program = HeaderMap::new();
    program.insert(CODE_EXECUTION_HEADER, "1".parse().unwrap());

    let session = user(CredentialOrigin::Session);
    assert!(is_in_person(&session, &browser));
    assert!(!is_in_person(&session, &program));
    let mut routine = session;
    routine.routine_id = Some(uuid::Uuid::nil());
    assert!(!is_in_person(&routine, &browser));

    for origin in [
        CredentialOrigin::RoxApiJwt,
        CredentialOrigin::ScopedMacroApiJwt,
        CredentialOrigin::UserApiKey,
        CredentialOrigin::AccountManager(AccountManagerCredential {
            grant_id: uuid::Uuid::nil(),
            manager_user_id: person(),
            scopes: rox_authorization_core::models::ScopeSet::ALL,
            via: rox_authorization_core::models::AccountManagerVia::Delegated,
        }),
        CredentialOrigin::Bot,
        CredentialOrigin::Harness,
        CredentialOrigin::Internal,
    ] {
        assert!(!is_in_person(&user(origin.clone()), &browser), "{origin:?}");
    }
}

/// An artifact's page runs code its editor wrote as the person viewing it, so
/// every refusal for programs applies to it, the ones that only ask a program
/// to confirm included.
#[test]
fn an_artifact_page_is_a_program_and_an_agent_run() {
    let browser = HeaderMap::new();
    assert!(is_program_run(CredentialAttribution::Artifact, &browser));
    assert!(is_agent_run(CredentialAttribution::Artifact, &browser));
}

/// The bootstrap marks every request a code step makes, owner routines' too,
/// so the header alone must not turn a signed owner step into an agent run.
/// Only a signed agent, or a header without any signed program attribution,
/// counts.
#[test]
fn a_signed_owner_routine_step_is_not_an_agent_run_even_with_the_header() {
    let mut program = HeaderMap::new();
    program.insert(CODE_EXECUTION_HEADER, "1".parse().unwrap());
    let browser = HeaderMap::new();

    assert!(
        !is_agent_run(CredentialAttribution::Routine, &program),
        "an owner routine code step (dangerously_operate_as_user)"
    );
    for headers in [&program, &browser] {
        assert!(
            is_agent_run(CredentialAttribution::Agent, headers),
            "an agent program, or a routine acting as its agent, header or not"
        );
    }
    // Still a program run: only a person may decide reviews and approvals.
    assert!(is_program_run(CredentialAttribution::Routine, &program));
}

/// An account manager's credential is another account's agent acting as the
/// person: it may not decide what only the person decides, and it confirms
/// sends and creates the way an agent does. The program header changes
/// neither.
#[test]
fn an_account_manager_is_a_program_and_an_agent_run() {
    let mut program = HeaderMap::new();
    program.insert(CODE_EXECUTION_HEADER, "1".parse().unwrap());
    let browser = HeaderMap::new();
    for headers in [&browser, &program] {
        assert!(is_program_run(
            CredentialAttribution::AccountManager,
            headers
        ));
        assert!(is_agent_run(CredentialAttribution::AccountManager, headers));
    }
}
