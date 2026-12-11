//! Profile access decision. Deny by default; every denial is indistinguishable from absence.
use super::ports::{
    Caller, ErrorCode, ExtensionAuthority, ExtensionLifecycle, PortError, ProfileOwner, TeamRole,
};
use uuid::Uuid;

/// What a route needs on a profile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Need {
    /// Read installs, grants and health: personal owner or any team member.
    Read,
    /// Plan, consent, apply, revoke and audit: personal owner or team `Admin`/`Owner`.
    Manage,
}

/// Pure rule over the two port answers. `None` owner means the profile does not exist.
pub(super) fn allowed(
    caller: &Caller,
    owner: Option<&ProfileOwner>,
    role: Option<TeamRole>,
    need: Need,
) -> bool {
    match owner {
        None => false,
        Some(ProfileOwner::User(user)) => *user == caller.user_id,
        Some(ProfileOwner::Team(_)) => match (need, role) {
            (_, None) => false,
            (Need::Read, Some(_)) => true,
            (Need::Manage, Some(role)) => matches!(role, TeamRole::Admin | TeamRole::Owner),
        },
    }
}

/// Resolve and check the caller's right on `profile`. A missing profile, a foreign profile and a
/// team member without the needed role all give `not_found`.
pub(super) async fn require(
    lifecycle: &dyn ExtensionLifecycle,
    authority: &dyn ExtensionAuthority,
    caller: &Caller,
    profile: Uuid,
    need: Need,
) -> Result<(), PortError> {
    let owner = lifecycle.profile_owner(profile).await?;
    let role = match &owner {
        Some(ProfileOwner::Team(team)) => authority.team_role(caller, *team).await?,
        _ => None,
    };
    if allowed(caller, owner.as_ref(), role, need) {
        Ok(())
    } else {
        Err(ErrorCode::NotFound.into())
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use macro_user_id::{cowlike::CowLike, user_id::MacroUserIdStr};

    fn user(id: &str) -> MacroUserIdStr<'static> {
        MacroUserIdStr::parse_from_str(id).unwrap().into_owned()
    }

    #[test]
    fn personal_profile_admits_only_its_owner() {
        let caller = Caller {
            user_id: user("macro|owner@example.test"),
        };
        let mine = ProfileOwner::User(user("macro|owner@example.test"));
        let theirs = ProfileOwner::User(user("macro|other@example.test"));
        for need in [Need::Read, Need::Manage] {
            assert!(allowed(&caller, Some(&mine), None, need));
            assert!(!allowed(&caller, Some(&theirs), None, need));
            assert!(!allowed(&caller, None, None, need));
        }
    }

    #[test]
    fn team_profile_reads_for_members_and_changes_for_admins() {
        let caller = Caller {
            user_id: user("macro|member@example.test"),
        };
        let team = ProfileOwner::Team(Uuid::from_u128(7));
        let cases = [
            (None, false, false),
            (Some(TeamRole::Member), true, false),
            (Some(TeamRole::Admin), true, true),
            (Some(TeamRole::Owner), true, true),
        ];
        for (role, read, manage) in cases {
            assert_eq!(allowed(&caller, Some(&team), role, Need::Read), read);
            assert_eq!(allowed(&caller, Some(&team), role, Need::Manage), manage);
        }
    }
}
