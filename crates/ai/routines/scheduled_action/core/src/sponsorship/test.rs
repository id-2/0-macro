use super::*;
use crate::event_runs::ConfigurationRevision;
use crate::models::{ActionKind, RunVisibility};
use chrono::{Duration, Utc};
use entity_kind::EntityAppearance;
use model_owner::Owner;
use rox_user_id::user_id::RoxUserIdStr;
use rox_uuid::generate_uuid_v7;
use serde_json::json;

const USER: &str = "macro|sponsorship-core@rox.one";

fn action() -> ScheduledAction {
    let owner = RoxUserIdStr::parse_from_str(USER).expect("valid user id");
    ScheduledAction {
        id: Some(generate_uuid_v7()),
        owner: Owner::User(owner),
        name: "sponsored".into(),
        trigger: serde_json::from_value(json!({
            "type": "cron",
            "schedule": "0 0 * * * *",
            "timezone": "UTC"
        }))
        .unwrap(),
        kind: ActionKind::Agent,
        created_at: Utc::now() - Duration::minutes(5),
        updated_at: Utc::now() - Duration::minutes(5),
        configuration_revision: ConfigurationRevision::INITIAL,
        event_activated_at: None,
        task: json!({"model": "test", "prompt": "system", "user_prompt": "original"}),
        claimed: None,
        next_run_at: None,
        enabled: true,
        run_visibility: RunVisibility::Unlisted,
        template_id: None,
        appearance: EntityAppearance::default(),
        suggestion_id: None,
        description: String::new(),
        sub_routine: None,
    }
}

fn payer(holder: &RoxUserIdStr<'static>, spent: i64, held: i64) -> PayerContext {
    PayerContext {
        payer_user_id: holder.clone(),
        payer_account_id: None,
        membership_generation: 0,
        team_id: None,
        payer_eligible: true,
        spent_micro_usd: spent,
        held_micro_usd: held,
    }
}

fn record_for(action: &ScheduledAction, ceiling_micro_usd: i64) -> SponsorshipRecord {
    let now = Utc::now();
    let scope_digest = compute_scope_digest(action);
    let owner = action.owner_user().unwrap();
    let term = SponsorshipTerm {
        starts_at: now - Duration::minutes(1),
        ends_at: None,
    };
    let terms_digest = compute_terms_digest(
        &scope_digest,
        owner.as_ref(),
        None,
        0,
        None,
        term,
        ceiling_micro_usd,
    );
    SponsorshipRecord {
        action_id: action.id.unwrap(),
        terms_version: 1,
        configuration_revision: action.configuration_revision.get(),
        scope_digest,
        terms_digest,
        job_name: action.name.clone(),
        actions_snapshot: summarize_actions(&action.task).0,
        trigger_snapshot: summarize_trigger(&action.trigger),
        payer_user_id: owner.to_string(),
        payer_account_id: None,
        membership_generation: 0,
        team_id: None,
        term,
        ceiling_micro_usd,
        status: SponsorshipStatus::Confirmed,
        pause_reason: None,
        confirmed_at: now - Duration::minutes(1),
        revoked_at: None,
    }
}

#[test]
fn evaluate_sponsorship_counts_held_micro_usd_against_the_ceiling() {
    let action = action();
    let record = record_for(&action, 100);
    let owner = action.owner_user().unwrap().clone();
    let now = Utc::now();

    let below = payer(&owner, 40, 59);
    assert!(evaluate_sponsorship(&action, Some(&record), &below, now).is_ok());

    let at_ceiling = payer(&owner, 40, 60);
    assert_eq!(
        evaluate_sponsorship(&action, Some(&record), &at_ceiling, now).unwrap_err(),
        SponsorshipPauseReason::CeilingReached
    );

    let only_held_at_ceiling = payer(&owner, 0, 100);
    assert_eq!(
        evaluate_sponsorship(&action, Some(&record), &only_held_at_ceiling, now).unwrap_err(),
        SponsorshipPauseReason::CeilingReached
    );

    let spent_plus_held_over = payer(&owner, 99, 2);
    assert_eq!(
        evaluate_sponsorship(&action, Some(&record), &spent_plus_held_over, now).unwrap_err(),
        SponsorshipPauseReason::CeilingReached
    );
}

#[test]
fn personal_payer_context_has_no_holds() {
    let owner = RoxUserIdStr::parse_from_str(USER).expect("valid user id");
    assert_eq!(PayerContext::personal(owner).held_micro_usd, 0);
}

#[test]
fn hold_state_round_trips_database_codes() {
    for state in [
        SponsorshipHoldState::Held,
        SponsorshipHoldState::Settled,
        SponsorshipHoldState::Released,
        SponsorshipHoldState::Forfeited,
    ] {
        assert_eq!(
            SponsorshipHoldState::from_db(state.as_db()),
            Some(state)
        );
    }
    assert_eq!(SponsorshipHoldState::from_db("unknown"), None);
}

fn sponsored_run(expires_at: chrono::DateTime<Utc>) -> SponsoredRun {
    SponsoredRun {
        run_id: generate_uuid_v7(),
        scheduled_action_id: generate_uuid_v7(),
        bot_id: bot_id::BotId::new_from_uuid(generate_uuid_v7()),
        payer: USER.to_owned(),
        terms_version: 7,
        membership_generation: 5,
        expires_at,
    }
}

#[test]
fn a_minted_binding_verifies_to_its_run_and_bot_until_the_run_expires() {
    let signer = BindingSigner::new("binding secret");
    let run = sponsored_run(Utc::now() + Duration::minutes(5));
    let token = signer.mint(&run);
    let exp = chrono::DateTime::from_timestamp(run.expires_at.timestamp(), 0).unwrap();

    let claims = signer
        .verify_at(token.expose_secret(), exp - Duration::seconds(1))
        .unwrap();
    assert_eq!(
        claims,
        BindingClaims {
            run_id: run.run_id,
            bot_id: run.bot_id,
            exp,
        }
    );
    // Another replica given the same secret accepts it too.
    assert_eq!(
        BindingSigner::new("binding secret")
            .verify_at(token.expose_secret(), exp - Duration::seconds(1)),
        Ok(claims)
    );
    assert_eq!(
        signer.verify_at(token.expose_secret(), exp),
        Err(BindingError::Expired)
    );
}

#[test]
fn a_binding_from_another_secret_or_with_altered_claims_is_refused() {
    let signer = BindingSigner::new("binding secret");
    let run = sponsored_run(Utc::now() + Duration::minutes(5));
    let token = signer.mint(&run);

    assert_eq!(
        BindingSigner::new("another secret").verify(token.expose_secret()),
        Err(BindingError::BadSignature)
    );

    let parts: Vec<&str> = token.expose_secret().split('.').collect();
    let other_run = generate_uuid_v7().simple().to_string();
    let other_bot = generate_uuid_v7().simple().to_string();
    let later = (run.expires_at + Duration::days(1)).timestamp().to_string();
    for altered in [
        [parts[0], &other_run, parts[2], parts[3], parts[4]],
        [parts[0], parts[1], &other_bot, parts[3], parts[4]],
        [parts[0], parts[1], parts[2], &later, parts[4]],
        ["v2", parts[1], parts[2], parts[3], parts[4]],
    ] {
        assert_eq!(
            signer.verify(&altered.join(".")),
            Err(BindingError::BadSignature),
            "{altered:?}"
        );
    }
}

#[test]
fn input_that_is_not_a_binding_is_malformed() {
    let signer = BindingSigner::new("binding secret");
    let run = sponsored_run(Utc::now() + Duration::minutes(5));
    let token = signer.mint(&run);
    let (claims, _) = token.expose_secret().rsplit_once('.').unwrap();

    for input in [
        String::new(),
        "   ".to_owned(),
        "not-a-binding".to_owned(),
        format!("{claims}.not-hex"),
        "a".repeat(4096),
    ] {
        assert_eq!(
            signer.verify(&input),
            Err(BindingError::Malformed),
            "{input:?}"
        );
    }
}
