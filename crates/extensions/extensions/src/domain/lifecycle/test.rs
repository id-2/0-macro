use std::collections::BTreeSet;

use super::*;
use crate::domain::models::{
    Admission, InstallId, PackageId, PartId, ProfileId, ReleaseFacts, UserId,
};

fn part(raw: &str) -> PartId {
    PartId::parse(raw).unwrap()
}

fn parts(raw: &[&str]) -> BTreeSet<PartId> {
    raw.iter().map(|p| part(p)).collect()
}

fn version(raw: &str) -> Version {
    Version::parse(raw).unwrap()
}

fn release(raw_version: &str, data_version: u32) -> ReleaseFacts {
    ReleaseFacts {
        package_id: PackageId::parse("rox.team-tasks").unwrap(),
        version: version(raw_version),
        admission: Admission::Allowed,
        data_version,
        settings_schema_version: 1,
        default_settings: serde_json::json!({}),
        parts: parts(&["board", "digest", "inbox"]),
        restart: None,
        requested_permissions: Vec::new(),
        published_at: None,
        content_hash: String::new(),
        revocation_reason: None,
    }
}

fn install(enabled: bool, enabled_parts: Option<&[&str]>) -> Install {
    Install {
        id: InstallId::new_v7(),
        profile_id: ProfileId::new_v7(),
        package_id: PackageId::parse("rox.team-tasks").unwrap(),
        state: InstallState::Installed,
        enabled,
        enabled_parts: enabled_parts.map(parts),
        active_version: version("1.0.0"),
        previous_version: None,
        restart_scope: None,
        revision: 0,
        generation: 1,
        authority_epoch: 1,
        created_by: Some(UserId::new("macro|alice@example.com")),
        removed_at: None,
    }
}

fn change(kind: ChangeKind) -> Change {
    Change {
        kind,
        package_id: PackageId::parse("rox.team-tasks").unwrap(),
        version: None,
        parts: None,
        capabilities: None,
        settings: None,
        ttl: None,
        bot: None,
    }
}

#[test]
fn enable_parts_union_and_collapse_to_whole() {
    let release = release("1.0.0", 1);
    let off = install(false, None);
    assert_eq!(
        parts_after_enable(&off, Some(&parts(&["board"])), &release),
        Ok((true, Some(parts(&["board"]))))
    );
    let some = install(true, Some(&["board"]));
    assert_eq!(
        parts_after_enable(&some, Some(&parts(&["digest", "inbox"])), &release),
        Ok((true, None)),
        "every part on collapses to the whole package"
    );
    assert_eq!(
        parts_after_enable(&some, Some(&parts(&["nope"])), &release),
        Err(ErrorCode::RegistrationUnknownPart)
    );
    assert_eq!(parts_after_enable(&some, None, &release), Ok((true, None)));
}

#[test]
fn disable_last_part_turns_the_package_off() {
    let release = release("1.0.0", 1);
    let whole = install(true, None);
    assert_eq!(
        parts_after_disable(&whole, Some(&parts(&["board"])), Some(&release)),
        Ok((true, Some(parts(&["digest", "inbox"]))))
    );
    let one = install(true, Some(&["board"]));
    assert_eq!(
        parts_after_disable(&one, Some(&parts(&["board"])), Some(&release)),
        Ok((false, None))
    );
    assert_eq!(parts_after_disable(&whole, None, None), Ok((false, None)));
    assert_eq!(
        parts_after_disable(&whole, Some(&parts(&["board"])), None),
        Err(ErrorCode::ReleaseUnknown)
    );
}

#[test]
fn switch_drops_parts_the_new_release_lacks() {
    let mut to = release("2.0.0", 2);
    to.parts = parts(&["board"]);
    assert_eq!(
        parts_after_switch(true, Some(&parts(&["board", "digest"])), &to),
        (true, Some(parts(&["board"])))
    );
    assert_eq!(
        parts_after_switch(true, Some(&parts(&["digest"])), &to),
        (false, None)
    );
    assert_eq!(parts_after_switch(true, None, &to), (true, None));
}

#[test]
fn fields_outside_the_kind_are_invalid() {
    let mut configure = change(ChangeKind::Configure);
    assert_eq!(
        check_fields(&configure),
        Err(ErrorCode::InvalidInput),
        "settings required"
    );
    configure.settings = Some(serde_json::json!({ "a": 1 }));
    assert_eq!(check_fields(&configure), Ok(()));
    let mut enable = change(ChangeKind::Enable);
    enable.settings = Some(serde_json::json!({}));
    assert_eq!(check_fields(&enable), Err(ErrorCode::InvalidInput));
    let mut remove = change(ChangeKind::Remove);
    remove.parts = Some(parts(&["board"]));
    assert_eq!(check_fields(&remove), Err(ErrorCode::InvalidInput));
    let mut empty = change(ChangeKind::Enable);
    empty.parts = Some(BTreeSet::new());
    assert_eq!(check_fields(&empty), Err(ErrorCode::InvalidInput));
}

#[test]
fn update_and_rollback_steps() {
    let from = release("1.0.0", 1);
    let to = release("2.0.0", 2);
    let current = install(true, None);
    let step = plan_step(
        &change(ChangeKind::Update),
        Some(&current),
        Some(&from),
        Some(&to),
    )
    .unwrap();
    assert!(step.changes_state);
    assert_eq!(step.to_version, Some(version("2.0.0")));

    let same = plan_step(
        &change(ChangeKind::Update),
        Some(&current),
        Some(&from),
        Some(&from),
    )
    .unwrap();
    assert!(!same.changes_state);

    assert_eq!(
        plan_step(
            &change(ChangeKind::Rollback),
            Some(&current),
            Some(&from),
            None
        ),
        Err(ErrorCode::NoPreviousVersion)
    );
    let mut updated = install(true, None);
    updated.active_version = version("2.0.0");
    updated.previous_version = Some(version("1.0.0"));
    let step = plan_step(
        &change(ChangeKind::Rollback),
        Some(&updated),
        Some(&to),
        Some(&from),
    )
    .unwrap();
    assert_eq!(step.to_version, Some(version("1.0.0")));
    assert!(step.consequences.contains(&Consequence::DataReverted));

    let mut revoked = from.clone();
    revoked.admission = Admission::Revoked;
    assert_eq!(
        plan_step(
            &change(ChangeKind::Rollback),
            Some(&updated),
            Some(&to),
            Some(&revoked)
        ),
        Err(ErrorCode::ReleaseRevoked)
    );
}

#[test]
fn every_kind_but_install_needs_a_live_install() {
    for kind in ChangeKind::ALL
        .iter()
        .copied()
        .filter(|kind| *kind != ChangeKind::Install)
    {
        let mut request = change(kind);
        if kind == ChangeKind::Configure {
            request.settings = Some(serde_json::json!({}));
        }
        if kind == ChangeKind::Grant {
            request.capabilities = Some(vec!["tasks.read".to_owned()]);
        }
        assert_eq!(
            plan_step(&request, None, None, Some(&release("1.0.0", 1))),
            Err(ErrorCode::NotInstalled),
            "{kind}"
        );
    }
    let mut tombstone = install(false, None);
    tombstone.state = InstallState::Removed;
    assert_eq!(
        plan_step(&change(ChangeKind::Enable), Some(&tombstone), None, None),
        Err(ErrorCode::NotInstalled)
    );
}

#[test]
fn remove_and_disable_list_what_stays() {
    let current = install(true, None);
    let remove = plan_step(&change(ChangeKind::Remove), Some(&current), None, None).unwrap();
    assert!(remove.consequences.contains(&Consequence::DataKept));
    assert!(remove.consequences.contains(&Consequence::GrantsRevoked));
    let disable = plan_step(&change(ChangeKind::Disable), Some(&current), None, None).unwrap();
    assert!(disable.consequences.contains(&Consequence::DataKept));
    assert!(disable.consequences.contains(&Consequence::SettingsKept));
}
