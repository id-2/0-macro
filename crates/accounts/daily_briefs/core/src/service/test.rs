use std::sync::Mutex;

use chrono::Days;
use rox_user_id::cowlike::CowLike;

use super::*;

#[derive(Default)]
struct FakeRepo {
    saved: Mutex<Vec<DailyBriefSettings>>,
    claimed: Mutex<Vec<NaiveDate>>,
}

impl DailyBriefsRepo for FakeRepo {
    type Err = std::io::Error;

    async fn state(
        &self,
        _user_id: &RoxUserIdStr<'_>,
    ) -> Result<Option<DailyBriefState>, Self::Err> {
        Ok(None)
    }

    async fn save(
        &self,
        _user_id: &RoxUserIdStr<'_>,
        settings: &DailyBriefSettings,
    ) -> Result<(), Self::Err> {
        self.saved.lock().unwrap().push(settings.clone());
        Ok(())
    }

    async fn claim_day(
        &self,
        _user_id: &RoxUserIdStr<'_>,
        day: NaiveDate,
    ) -> Result<bool, Self::Err> {
        self.claimed.lock().unwrap().push(day);
        Ok(true)
    }
}

fn user() -> RoxUserIdStr<'static> {
    RoxUserIdStr::parse_from_str("macro|first@test.com")
        .expect("valid user id")
        .into_owned()
}

#[tokio::test]
async fn a_person_who_chose_nothing_gets_the_brief_at_nine_with_every_source() {
    let service = DailyBriefsServiceImpl::new(FakeRepo::default());

    let state = service.state(&user()).await.unwrap();

    assert_eq!(
        state,
        DailyBriefState {
            settings: DailyBriefSettings {
                enabled: true,
                show_at: 540,
                hidden_sources: vec![],
            },
            last_shown_on: None,
        }
    );
}

#[tokio::test]
async fn invalid_settings_are_never_stored() {
    let service = DailyBriefsServiceImpl::new(FakeRepo::default());

    let refused = service
        .save(
            &user(),
            DailyBriefSettings {
                show_at: 1440,
                ..DailyBriefSettings::default()
            },
        )
        .await;

    assert!(matches!(refused, Err(DailyBriefError::Invalid(_))));
    assert!(service.repo.saved.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_day_from_a_wrong_clock_is_never_stored() {
    let service = DailyBriefsServiceImpl::new(FakeRepo::default());
    let today = Utc::now().date_naive();

    for day in [today + Days::new(30), today - Days::new(30)] {
        let refused = service.claim_day(&user(), day).await;
        assert!(matches!(refused, Err(DailyBriefError::Invalid(_))), "{day}");
    }

    assert!(service.repo.claimed.lock().unwrap().is_empty());
    assert!(service.claim_day(&user(), today).await.unwrap());
}
