//! The install state machine as pure functions.
//!
//! `plan` and `apply` call the same functions: `plan` against the state at plan
//! time, `apply` again against the state under the profile lock. Nothing here
//! reads storage or the clock.

use std::collections::BTreeSet;

use super::models::{
    Change, ChangeKind, Consequence, ErrorCode, Install, InstallState, MAX_TEMPORARY_ENABLE_SECS,
    PartId, PlannedStep, ReleaseFacts, Version,
};

#[cfg(test)]
mod test;

/// Which release a change pins or reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReleaseTarget {
    /// The current release of the build (default install, update), or an explicitly
    /// requested bundled release for install.
    Current,
    /// The release the install pins now (enable, configure, grant).
    Active,
    /// The install's previous release (rollback).
    Previous,
    /// No release is needed (disable, remove).
    None,
}

/// The release a change of this kind needs.
pub fn release_target(kind: ChangeKind) -> ReleaseTarget {
    match kind {
        ChangeKind::Install | ChangeKind::Update => ReleaseTarget::Current,
        ChangeKind::Enable | ChangeKind::Configure | ChangeKind::Grant => ReleaseTarget::Active,
        ChangeKind::Rollback => ReleaseTarget::Previous,
        ChangeKind::Disable | ChangeKind::Remove => ReleaseTarget::None,
    }
}

/// Fields a change of this kind may carry. Anything else is `invalid_input`.
pub fn check_fields(change: &Change) -> Result<(), ErrorCode> {
    let parts_ok =
        change.parts.is_none() || matches!(change.kind, ChangeKind::Enable | ChangeKind::Disable);
    let settings_ok = match change.kind {
        ChangeKind::Configure => change
            .settings
            .as_ref()
            .is_some_and(|value| value.is_object()),
        _ => change.settings.is_none(),
    };
    let capabilities_ok = match change.kind {
        ChangeKind::Grant => change
            .capabilities
            .as_ref()
            .is_some_and(|capabilities| !capabilities.is_empty()),
        _ => change.capabilities.is_none(),
    };
    let version_ok =
        change.version.is_none() || matches!(change.kind, ChangeKind::Install | ChangeKind::Update);
    let parts_nonempty = change.parts.as_ref().is_none_or(|parts| !parts.is_empty());
    let ttl_ok = change.ttl.is_none_or(|ttl| {
        change.kind == ChangeKind::Enable && (1..=MAX_TEMPORARY_ENABLE_SECS).contains(&ttl)
    });
    let bot_ok = change.bot.is_none() || change.kind == ChangeKind::Install;
    if parts_ok
        && settings_ok
        && capabilities_ok
        && version_ok
        && parts_nonempty
        && ttl_ok
        && bot_ok
    {
        Ok(())
    } else {
        Err(ErrorCode::InvalidInput)
    }
}

/// Every requested part must be declared by the release.
fn check_parts(requested: &BTreeSet<PartId>, release: &ReleaseFacts) -> Result<(), ErrorCode> {
    if requested.is_subset(&release.parts) {
        Ok(())
    } else {
        Err(ErrorCode::RegistrationUnknownPart)
    }
}

/// `(enabled, enabled_parts)` after an enable of `requested` (`None` = whole package).
pub fn parts_after_enable(
    install: &Install,
    requested: Option<&BTreeSet<PartId>>,
    release: &ReleaseFacts,
) -> Result<(bool, Option<BTreeSet<PartId>>), ErrorCode> {
    let Some(requested) = requested else {
        return Ok((true, None));
    };
    check_parts(requested, release)?;
    let parts = match (install.enabled, &install.enabled_parts) {
        // Already on as a whole: every part is on.
        (true, None) => None,
        (true, Some(current)) => {
            let union: BTreeSet<PartId> = current.union(requested).cloned().collect();
            if union == release.parts {
                None
            } else {
                Some(union)
            }
        }
        (false, _) => {
            if *requested == release.parts {
                None
            } else {
                Some(requested.clone())
            }
        }
    };
    Ok((true, parts))
}

/// `(enabled, enabled_parts)` after a disable of `requested` (`None` = whole package).
/// Disabling the last part turns the package off.
pub fn parts_after_disable(
    install: &Install,
    requested: Option<&BTreeSet<PartId>>,
    release: Option<&ReleaseFacts>,
) -> Result<(bool, Option<BTreeSet<PartId>>), ErrorCode> {
    let Some(requested) = requested else {
        return Ok((false, install.enabled_parts.clone()));
    };
    if !install.enabled {
        return Ok((false, install.enabled_parts.clone()));
    }
    // A part disable needs the declared parts; a release the catalog no longer
    // knows can still be disabled as a whole.
    let release = release.ok_or(ErrorCode::ReleaseUnknown)?;
    check_parts(requested, release)?;
    let current = install
        .enabled_parts
        .clone()
        .unwrap_or_else(|| release.parts.clone());
    let remaining: BTreeSet<PartId> = current.difference(requested).cloned().collect();
    if remaining.is_empty() {
        Ok((false, None))
    } else {
        Ok((true, Some(remaining)))
    }
}

/// Parts of an install after it moves to `to`: parts the new release no longer
/// declares are dropped. `(enabled, parts)`.
pub fn parts_after_switch(
    enabled: bool,
    parts: Option<&BTreeSet<PartId>>,
    to: &ReleaseFacts,
) -> (bool, Option<BTreeSet<PartId>>) {
    match parts {
        None => (enabled, None),
        Some(parts) => {
            let kept: BTreeSet<PartId> = parts.intersection(&to.parts).cloned().collect();
            if kept.is_empty() {
                (false, None)
            } else {
                (enabled, Some(kept))
            }
        }
    }
}

/// Resolve one change against the current state. `Err` is the refusal `apply`
/// would return; `plan` lists it in `blockedBy`.
///
/// - `install`: the live install, if any.
/// - `from`: the release the install pins now, if the catalog knows it.
/// - `to`: the release [`release_target`] names, if the catalog knows it.
pub fn plan_step(
    change: &Change,
    install: Option<&Install>,
    from: Option<&ReleaseFacts>,
    to: Option<&ReleaseFacts>,
) -> Result<PlannedStep, ErrorCode> {
    check_fields(change)?;
    let mut step = PlannedStep {
        kind: change.kind,
        package_id: change.package_id.clone(),
        from_version: install.map(|install| install.active_version.clone()),
        to_version: None,
        changes_state: true,
        consequences: Vec::new(),
        restart: None,
    };

    if change.kind == ChangeKind::Install {
        let to = to.ok_or(ErrorCode::UnknownPackage)?;
        check_requested_version(change.version.as_ref(), to)?;
        to.admission.check()?;
        step.to_version = Some(to.version.clone());
        step.changes_state = install.is_none();
        return Ok(step);
    }

    let install = install.ok_or(ErrorCode::NotInstalled)?;
    if install.state == InstallState::Removed {
        return Err(ErrorCode::NotInstalled);
    }

    match change.kind {
        ChangeKind::Install => unreachable!("handled above"),
        ChangeKind::Enable => {
            let to = to.ok_or(ErrorCode::ReleaseUnknown)?;
            to.admission.check()?;
            let after = parts_after_enable(install, change.parts.as_ref(), to)?;
            step.to_version = Some(install.active_version.clone());
            step.changes_state = after != (install.enabled, install.enabled_parts.clone());
            step.restart = if step.changes_state { to.restart } else { None };
        }
        ChangeKind::Disable => {
            let after = parts_after_disable(install, change.parts.as_ref(), from)?;
            step.to_version = Some(install.active_version.clone());
            step.changes_state = after != (install.enabled, install.enabled_parts.clone());
            step.consequences = vec![
                Consequence::ListenersRemoved,
                Consequence::SettingsKept,
                Consequence::DataKept,
            ];
        }
        ChangeKind::Configure => {
            to.ok_or(ErrorCode::ReleaseUnknown)?;
            step.to_version = Some(install.active_version.clone());
        }
        ChangeKind::Grant => {
            let to = to.ok_or(ErrorCode::ReleaseUnknown)?;
            to.admission.check()?;
            step.to_version = Some(install.active_version.clone());
        }
        ChangeKind::Update => {
            let to = to.ok_or(ErrorCode::UnknownPackage)?;
            check_requested_version(change.version.as_ref(), to)?;
            to.admission.check()?;
            from.ok_or(ErrorCode::ReleaseUnknown)?;
            step.to_version = Some(to.version.clone());
            step.changes_state = to.version != install.active_version;
            step.restart = if step.changes_state { to.restart } else { None };
        }
        ChangeKind::Rollback => {
            let previous = install
                .previous_version
                .as_ref()
                .ok_or(ErrorCode::NoPreviousVersion)?;
            let to = to.ok_or(ErrorCode::ReleaseNotBundled)?;
            to.admission.check()?;
            step.to_version = Some(previous.clone());
            step.consequences = vec![Consequence::SettingsReverted];
            if from.is_some_and(|from| from.data_version != to.data_version) {
                step.consequences.push(Consequence::DataReverted);
            }
            step.restart = to.restart;
        }
        ChangeKind::Remove => {
            step.to_version = None;
            step.consequences = vec![
                Consequence::ListenersRemoved,
                Consequence::GrantsRevoked,
                Consequence::DataKept,
            ];
        }
    }
    Ok(step)
}

/// A requested version must match the resolved bundled release: `install` may
/// target any bundled release of the package, while `update` targets the current
/// release. When a requested version is not bundled, the caller resolves `to` to
/// the current release and this check returns `release_not_bundled`.
fn check_requested_version(
    requested: Option<&Version>,
    to: &ReleaseFacts,
) -> Result<(), ErrorCode> {
    match requested {
        Some(version) if *version != to.version => Err(ErrorCode::ReleaseNotBundled),
        _ => Ok(()),
    }
}

/// An enable that adds `adding` rail panels next to `held` ones fits the rail
/// ([`extension_manifest::RAIL_PANEL_LIMIT`]). A profile already over the
/// limit keeps what it has; only new panels are refused, with
/// `registration_slot_taken`.
pub fn check_rail_room(held: u32, adding: u32) -> Result<(), ErrorCode> {
    let limit = u32::try_from(extension_manifest::RAIL_PANEL_LIMIT).unwrap_or(u32::MAX);
    if adding == 0 || held.saturating_add(adding) <= limit {
        Ok(())
    } else {
        Err(ErrorCode::RegistrationSlotTaken)
    }
}

/// A step that refused at plan time, kept so the plan lists every change.
pub fn blocked_step(change: &Change) -> PlannedStep {
    PlannedStep {
        kind: change.kind,
        package_id: change.package_id.clone(),
        from_version: None,
        to_version: None,
        changes_state: false,
        consequences: Vec::new(),
        restart: None,
    }
}
