use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use chrono::{NaiveDate, TimeZone};
use entity_access_core::models::{
    Entity, EntityAccessAuth, EntityPermission, EntityType, TeamRole,
};
use rox_user_id::{cowlike::CowLike, user_id::RoxUserIdStr};

use super::*;
use crate::report::ReportRows;

const TEAM: Uuid = Uuid::from_u128(7);

#[derive(Default)]
struct FakeRepo {
    asked: Mutex<Vec<(Uuid, ReportPeriod)>>,
    too_slow: bool,
    reading: AtomicUsize,
    most_at_once: AtomicUsize,
}

impl TeamConsumptionRepo for FakeRepo {
    type Err = std::io::Error;

    async fn consumption(
        &self,
        team_id: Uuid,
        period: ReportPeriod,
    ) -> Result<ReportRows, ReadReportError<Self::Err>> {
        self.asked.lock().unwrap().push((team_id, period));
        let at_once = self.reading.fetch_add(1, Ordering::SeqCst) + 1;
        self.most_at_once.fetch_max(at_once, Ordering::SeqCst);
        tokio::task::yield_now().await;
        self.reading.fetch_sub(1, Ordering::SeqCst);
        if self.too_slow {
            return Err(ReadReportError::TooSlow);
        }
        Ok(ReportRows::default())
    }
}

fn receipt(role: TeamRole) -> Option<EntityAccessReceipt<OwnerTeamRole>> {
    let user = RoxUserIdStr::parse_from_str("macro|first@example.com")
        .expect("valid user id")
        .into_owned();
    EntityAccessReceipt::try_new(
        EntityAccessAuth::Authenticated(user),
        Entity {
            entity_id: TEAM.to_string(),
            entity_type: EntityType::Team,
        },
        EntityPermission::TeamRole { role },
    )
    .ok()
}

#[tokio::test]
async fn only_the_owner_gets_a_report_and_only_of_their_own_team() {
    assert!(receipt(TeamRole::Member).is_none());
    assert!(receipt(TeamRole::Admin).is_none());

    let now = Utc.with_ymd_and_hms(2026, 12, 28, 9, 0, 0).unwrap();
    let from = NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();
    let period = ReportPeriod::new(from, now.date_naive(), now).expect("a period");
    let owner = receipt(TeamRole::Owner).expect("the owner");
    let service = TeamConsumptionServiceImpl::new(FakeRepo::default());

    let report = service
        .team_consumption(owner, period, now)
        .await
        .expect("a report");

    assert_eq!((report.from, report.to), (from, now.date_naive()));
    assert_eq!(report.read_at, now);
    assert_eq!(*service.repo.asked.lock().unwrap(), [(TEAM, period)]);
}

#[tokio::test]
async fn a_slow_read_is_told_apart_from_a_failure() {
    let now = Utc.with_ymd_and_hms(2026, 12, 28, 9, 0, 0).unwrap();
    let today = now.date_naive();
    let period = ReportPeriod::new(today, today, now).expect("a period");
    let service = TeamConsumptionServiceImpl::new(FakeRepo {
        too_slow: true,
        ..FakeRepo::default()
    });

    let error = service
        .team_consumption(receipt(TeamRole::Owner).expect("the owner"), period, now)
        .await
        .expect_err("too slow");

    assert!(matches!(error, TeamConsumptionError::TooSlow));
}

#[tokio::test]
async fn a_teams_reports_are_read_one_at_a_time() {
    let now = Utc.with_ymd_and_hms(2026, 12, 28, 9, 0, 0).unwrap();
    let today = now.date_naive();
    let period = ReportPeriod::new(today, today, now).expect("a period");
    let service = TeamConsumptionServiceImpl::new(FakeRepo::default());
    let ask =
        || service.team_consumption(receipt(TeamRole::Owner).expect("the owner"), period, now);

    let (first, second, third) = tokio::join!(ask(), ask(), ask());

    assert!(first.is_ok() && second.is_ok() && third.is_ok());
    assert_eq!(service.repo.asked.lock().unwrap().len(), 3);
    assert_eq!(service.repo.most_at_once.load(Ordering::SeqCst), 1);
}
