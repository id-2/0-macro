use chrono::TimeZone;
use entity_access_core::models::{
    Entity, EntityAccessAuth, EntityPermission, EntityType, TeamRole,
};
use rox_user_id::cowlike::CowLike;
use std::collections::HashMap;

use super::*;

const TEAM: Uuid = Uuid::from_u128(7);

fn now() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 28, 9, 0, 0).unwrap()
}

fn user(name: &str) -> RoxUserIdStr<'static> {
    RoxUserIdStr::parse_from_str(&format!("macro|{name}@test.com"))
        .expect("valid user id")
        .into_owned()
}

struct Clock;

impl SystemTime for Clock {
    fn now(&self) -> DateTime<Utc> {
        now()
    }
}

struct Live(HashMap<String, DateTime<Utc>>);

impl LastOnlineRepo for Live {
    async fn set_last_online(&self, _: RoxUserIdStr<'_>, _: DateTime<Utc>) -> Result<(), Report> {
        unreachable!("reading presence writes nothing")
    }

    async fn get_last_online(&self, _: RoxUserIdStr<'_>) -> Result<Option<DateTime<Utc>>, Report> {
        unreachable!("a team is read at once")
    }

    async fn get_last_online_many(
        &self,
        users: &[RoxUserIdStr<'static>],
    ) -> Result<Vec<Option<DateTime<Utc>>>, Report> {
        Ok(users
            .iter()
            .map(|user| self.0.get(user.as_ref()).copied())
            .collect())
    }
}

struct People(Vec<SeenTeamMember>);

impl TeamSeenRepo for People {
    type Err = std::convert::Infallible;

    async fn team_people(&self, team_id: Uuid) -> Result<Vec<SeenTeamMember>, Self::Err> {
        assert_eq!(team_id, TEAM);
        Ok(self.0.clone())
    }
}

#[tokio::test]
async fn tells_online_from_seen_and_keeps_the_later_record() {
    let hour_ago = now() - TimeDelta::hours(1);
    let long_ago = now() - TimeDelta::days(90);
    let person = |name: &str, seen_at| SeenTeamMember {
        user_id: user(name),
        seen_at,
    };
    let service = TeamPresenceServiceImpl::new(
        Clock,
        Live(HashMap::from([
            (user("here").to_string(), now() - TimeDelta::seconds(149)),
            (user("left").to_string(), now() - TimeDelta::seconds(150)),
        ])),
        People(vec![
            person("here", Some(hour_ago)),
            person("left", Some(hour_ago)),
            person("away", Some(long_ago)),
            person("never", None),
        ]),
    );
    let receipt = EntityAccessReceipt::try_new(
        EntityAccessAuth::Authenticated(user("here")),
        Entity {
            entity_id: TEAM.to_string(),
            entity_type: EntityType::Team,
        },
        EntityPermission::TeamRole {
            role: TeamRole::Member,
        },
    )
    .expect("a member may read presence");

    let presence = service.team_presence(receipt).await.expect("presence");

    assert_eq!(presence.checked_at, now());
    let rows: Vec<_> = presence
        .members
        .iter()
        .map(|member| (member.online, member.last_seen_at))
        .collect();
    assert_eq!(
        rows,
        [
            (true, Some(now() - TimeDelta::seconds(149))),
            (false, Some(now() - TimeDelta::seconds(150))),
            (false, Some(long_ago)),
            (false, None),
        ]
    );
}
