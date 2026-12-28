use chrono::NaiveDate;
use daily_briefs_core::models::{DailyBriefSettings, DailyBriefState};
use daily_briefs_core::ports::DailyBriefsRepo;
use rox_db_migrator::ROX_DB_MIGRATIONS;
use rox_user_id::cowlike::CowLike;
use rox_user_id::user_id::RoxUserIdStr;
use sqlx::{Pool, Postgres};

use super::PgDailyBriefsRepo;

fn user(id: &str) -> RoxUserIdStr<'static> {
    RoxUserIdStr::parse_from_str(id)
        .expect("valid user id")
        .into_owned()
}

fn day(day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, day).expect("valid day")
}

fn evening_without_mail() -> DailyBriefSettings {
    DailyBriefSettings {
        enabled: true,
        show_at: 1080,
        hidden_sources: vec!["mail".to_string(), "crm".to_string()],
    }
}

#[sqlx::test(
    migrator = "ROX_DB_MIGRATIONS",
    fixtures(path = "../../fixtures", scripts("daily_brief_people"))
)]
async fn settings_and_days_belong_to_one_person(
    pool: Pool<Postgres>,
) -> Result<(), rootcause::Report> {
    let repo = PgDailyBriefsRepo::new(pool);
    let first = user("macro|first@test.com");
    let second = user("macro|second@test.com");
    assert_eq!(repo.state(&first).await?, None);

    repo.save(&first, &evening_without_mail()).await?;
    assert!(repo.claim_day(&first, day(28)).await?);

    assert_eq!(
        repo.state(&first).await?,
        Some(DailyBriefState {
            settings: evening_without_mail(),
            last_shown_on: Some(day(28)),
        })
    );
    // Neither the settings nor the shown day of the first person reach the
    // second one.
    assert_eq!(repo.state(&second).await?, None);
    assert!(repo.claim_day(&second, day(28)).await?);

    Ok(())
}

#[sqlx::test(
    migrator = "ROX_DB_MIGRATIONS",
    fixtures(path = "../../fixtures", scripts("daily_brief_people"))
)]
async fn a_day_is_claimed_once_and_never_goes_back(
    pool: Pool<Postgres>,
) -> Result<(), rootcause::Report> {
    let repo = PgDailyBriefsRepo::new(pool);
    let person = user("macro|first@test.com");

    let (one, other) = tokio::join!(
        repo.claim_day(&person, day(28)),
        repo.claim_day(&person, day(28)),
    );
    assert_eq!([one?, other?].iter().filter(|claimed| **claimed).count(), 1);
    assert!(!repo.claim_day(&person, day(27)).await?);
    assert!(repo.claim_day(&person, day(29)).await?);

    // A claim before any choice leaves the defaults, and a later choice keeps
    // the day.
    let state = repo.state(&person).await?.expect("a claimed day is stored");
    assert_eq!(state.settings, DailyBriefSettings::default());
    repo.save(&person, &evening_without_mail()).await?;
    let state = repo
        .state(&person)
        .await?
        .expect("saved settings are stored");
    assert_eq!(state.last_shown_on, Some(day(29)));

    Ok(())
}

#[sqlx::test(
    migrator = "ROX_DB_MIGRATIONS",
    fixtures(path = "../../fixtures", scripts("daily_brief_people"))
)]
async fn a_switched_off_brief_is_not_granted(
    pool: Pool<Postgres>,
) -> Result<(), rootcause::Report> {
    let repo = PgDailyBriefsRepo::new(pool);
    let person = user("macro|first@test.com");
    let switched_off = DailyBriefSettings {
        enabled: false,
        ..DailyBriefSettings::default()
    };
    repo.save(&person, &switched_off).await?;
    assert!(!repo.claim_day(&person, day(28)).await?);

    repo.save(&person, &DailyBriefSettings::default()).await?;
    assert!(repo.claim_day(&person, day(28)).await?);

    Ok(())
}
