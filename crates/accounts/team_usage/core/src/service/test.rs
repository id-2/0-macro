use std::sync::Mutex;

use chrono::TimeZone;
use entity_access_core::models::{
    Entity, EntityAccessAuth, EntityPermission, EntityType, TeamRole,
};
use rox_user_id::cowlike::CowLike;
use rox_user_id::user_id::RoxUserIdStr;

use super::*;
use crate::models::MemberUsage;

const TEAM: Uuid = Uuid::from_u128(7);

#[derive(Default)]
struct FakeRepo {
    asked: Mutex<Vec<(Uuid, UsageScope, DateTime<Utc>)>>,
}

impl TeamUsageRepo for FakeRepo {
    type Err = std::io::Error;

    async fn usage(
        &self,
        team_id: Uuid,
        scope: &UsageScope,
        since: DateTime<Utc>,
    ) -> Result<Vec<MemberUsage>, Self::Err> {
        self.asked
            .lock()
            .unwrap()
            .push((team_id, scope.clone(), since));
        Ok(Vec::new())
    }
}

fn user() -> RoxUserIdStr<'static> {
    RoxUserIdStr::parse_from_str("macro|first@example.com")
        .expect("valid user id")
        .into_owned()
}

fn receipt(role: TeamRole) -> EntityAccessReceipt<MemberTeamRole> {
    EntityAccessReceipt::try_new(
        EntityAccessAuth::Authenticated(user()),
        Entity {
            entity_id: TEAM.to_string(),
            entity_type: EntityType::Team,
        },
        EntityPermission::TeamRole { role },
    )
    .expect("every role is a member")
}

#[tokio::test]
async fn only_admins_and_the_owner_see_the_whole_team() {
    let now = Utc.with_ymd_and_hms(2026, 12, 28, 9, 0, 0).unwrap();
    let since = Utc.with_ymd_and_hms(2026, 11, 28, 9, 0, 0).unwrap();

    for (role, scope) in [
        (TeamRole::Member, UsageScope::Member(user())),
        (TeamRole::Admin, UsageScope::Team),
        (TeamRole::Owner, UsageScope::Team),
    ] {
        let whole_team = scope == UsageScope::Team;
        let service = TeamUsageServiceImpl::new(FakeRepo::default());
        let receipt = receipt(role);

        let usage = service.team_usage(receipt, now).await.expect("usage");

        assert_eq!((usage.since, usage.until), (since, now));
        assert_eq!(usage.whole_team, whole_team);
        assert_eq!(*service.repo.asked.lock().unwrap(), [(TEAM, scope, since)]);
    }
}

#[tokio::test]
async fn a_whole_team_is_read_once_while_it_is_fresh() {
    let start = Utc.with_ymd_and_hms(2026, 12, 28, 9, 0, 0).unwrap();
    let service = TeamUsageServiceImpl::new(FakeRepo::default());
    let ask = |role, now| service.team_usage(receipt(role), now);

    let (first, second) = tokio::join!(
        ask(TeamRole::Admin, start),
        ask(TeamRole::Owner, start + TimeDelta::minutes(4)),
    );
    assert_eq!(first.expect("usage").until, start);
    assert_eq!(second.expect("usage").until, start);
    assert_eq!(service.repo.asked.lock().unwrap().len(), 1);

    // A member never gets the team's copy.
    let own = ask(TeamRole::Member, start).await.expect("usage");
    assert!(!own.whole_team);
    assert_eq!(service.repo.asked.lock().unwrap().len(), 2);

    let later = start + TimeDelta::minutes(5);
    assert_eq!(
        ask(TeamRole::Admin, later).await.expect("usage").until,
        later
    );
    assert_eq!(service.repo.asked.lock().unwrap().len(), 3);
}
