use chrono::TimeZone;
use rox_user_id::cowlike::CowLike;

use super::*;

fn day(month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, month, day).expect("a real day")
}

fn person(id: &str) -> RoxUserIdStr<'static> {
    RoxUserIdStr::parse_from_str(id)
        .expect("valid user id")
        .into_owned()
}

fn spent(calls: u64, cost_nano_usd: u64) -> Consumption {
    Consumption {
        calls,
        cost_nano_usd,
        ..Consumption::default()
    }
}

#[test]
fn a_period_is_whole_utc_days_with_both_ends() {
    let now = Utc.with_ymd_and_hms(2026, 12, 28, 9, 0, 0).unwrap();
    let period = ReportPeriod::new(day(12, 1), day(12, 31), now).expect("a period");
    assert_eq!(
        (period.start(), period.end()),
        (
            Utc.with_ymd_and_hms(2026, 12, 1, 0, 0, 0).unwrap(),
            Utc.with_ymd_and_hms(2027, 1, 1, 0, 0, 0).unwrap(),
        )
    );

    let one_day = ReportPeriod::new(day(12, 28), day(12, 28), now).expect("today");
    assert_eq!((one_day.end() - one_day.start()).num_hours(), 24);

    let last_year = |days| day(12, 28) - Days::new(days);
    assert!(ReportPeriod::new(last_year(365), day(12, 28), now).is_ok());
    for (from, to, why) in [
        (day(12, 2), day(12, 1), InvalidPeriod::Backwards),
        (last_year(366), day(12, 28), InvalidPeriod::TooLong),
        (day(12, 29), day(12, 31), InvalidPeriod::InFuture),
    ] {
        assert_eq!(ReportPeriod::new(from, to, now), Err(why));
    }
}

#[test]
fn days_resources_and_members_all_add_up_to_the_team() {
    let now = Utc.with_ymd_and_hms(2026, 12, 28, 9, 0, 0).unwrap();
    let period = ReportPeriod::new(day(12, 1), day(12, 31), now).expect("a period");
    let (a, b, stranger) = (
        person("macro|a@example.com"),
        person("macro|b@example.com"),
        person("macro|c@example.com"),
    );
    let on = |who: &RoxUserIdStr<'static>, date, used| ReportAmount {
        user_id: who.clone(),
        slice: Slice::Day(date),
        used,
    };
    let of = |who: &RoxUserIdStr<'static>, model: &str, used| ReportAmount {
        user_id: who.clone(),
        slice: Slice::Resource(ConsumedResource {
            feature: "chat".to_owned(),
            model: model.to_owned(),
        }),
        used,
    };
    let listed = |user_id: &RoxUserIdStr<'static>, seat| ReportPerson {
        user_id: user_id.clone(),
        seat,
        agent: false,
        recorded_since: None,
        disk: None,
    };

    let report = TeamConsumption::new(
        period,
        now,
        ReportRows {
            recorded_since: None,
            people: vec![
                listed(&a, MemberSeat::Current),
                listed(&b, MemberSeat::Former),
            ],
            amounts: vec![
                on(&a, day(12, 2), spent(1, 10)),
                on(&b, day(12, 2), spent(2, 200)),
                on(&b, day(12, 1), spent(1, 5)),
                on(&stranger, day(12, 1), spent(9, 9_000)),
                of(&a, "cheap", spent(1, 10)),
                of(&b, "cheap", spent(1, 5)),
                of(&b, "dear", spent(2, 200)),
                of(&stranger, "dear", spent(9, 9_000)),
            ],
        },
    );

    assert_eq!(report.team.total, spent(4, 215));
    assert_eq!(
        report
            .team
            .days
            .iter()
            .map(|it| (it.day, it.used))
            .collect::<Vec<_>>(),
        [(day(12, 1), spent(1, 5)), (day(12, 2), spent(3, 210))]
    );
    assert_eq!(
        report
            .team
            .resources
            .iter()
            .map(|it| (it.resource.model.as_str(), it.used))
            .collect::<Vec<_>>(),
        [("dear", spent(2, 200)), ("cheap", spent(2, 15))]
    );
    assert_eq!(
        report
            .members
            .iter()
            .map(|it| (it.user_id.clone(), it.used.total))
            .collect::<Vec<_>>(),
        [(b, spent(3, 205)), (a, spent(1, 10))]
    );
}
