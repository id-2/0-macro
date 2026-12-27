use super::*;

const DOLLAR: i64 = 1_000_000;
const BOT: Uuid = Uuid::from_u128(1);
const OTHER: Uuid = Uuid::from_u128(2);

/// A day under the default limit on which `BOT` spent `spent`.
fn day(spent: i64, caps: BotCaps) -> LimitDay {
    LimitDay {
        day: NaiveDate::from_ymd_opt(2026, 12, 31).unwrap(),
        limit: LimitSizes::default().resolve(),
        spent_micros: spent,
        bots: vec![
            BotToday {
                bot_id: BOT,
                spent_micros: spent,
                caps,
            },
            BotToday {
                bot_id: OTHER,
                spent_micros: 0,
                caps: BotCaps::default(),
            },
        ],
    }
}

fn allot(day: &LimitDay, stops_at: StopsAt, reserved: i64) -> Result<i64, BotLimitReached> {
    let reserved = Reserved {
        all_micros: reserved,
        bot_micros: reserved,
    };
    day.allot(day.bot(BOT).unwrap(), stops_at, reserved)
}

#[test]
fn the_most_specific_size_holds() {
    let mut sizes = LimitSizes::default();
    assert_eq!(sizes.resolve().micros, 50 * DOLLAR);
    assert_eq!(sizes.resolve().source, LimitSource::Default);

    sizes.platform = Some(40 * DOLLAR);
    assert_eq!(sizes.resolve().source, LimitSource::Platform);
    sizes.team = Some(60 * DOLLAR);
    assert_eq!(sizes.resolve().source, LimitSource::Team);
    // Nothing at all is a size too.
    sizes.user = Some(0);
    let limit = sizes.resolve();
    assert_eq!((limit.micros, limit.source), (0, LimitSource::User));
}

#[test]
fn a_teams_admins_only_lower_what_the_platform_allows() {
    let sizes = |platform, by_team_admins| LimitSizes {
        platform,
        by_team_admins,
        ..LimitSizes::default()
    };
    let lower = sizes(None, Some(10 * DOLLAR)).resolve();
    assert_eq!(
        (lower.micros, lower.source),
        (10 * DOLLAR, LimitSource::Team)
    );
    let higher = sizes(Some(5 * DOLLAR), Some(10 * DOLLAR)).resolve();
    assert_eq!(
        (higher.micros, higher.source),
        (5 * DOLLAR, LimitSource::Platform)
    );
}

#[test]
fn levels_change_exactly_at_their_share() {
    for (spent, level) in [
        (0, LimitLevel::Open),
        (40 * DOLLAR - 1, LimitLevel::Open),
        (40 * DOLLAR, LimitLevel::Warned),
        (50 * DOLLAR - 1, LimitLevel::Warned),
        (50 * DOLLAR, LimitLevel::Spent),
        (51 * DOLLAR, LimitLevel::Spent),
    ] {
        assert_eq!(day(spent, BotCaps::default()).level(), level, "{spent}");
    }

    let mut nothing = day(0, BotCaps::default());
    nothing.limit.micros = 0;
    assert_eq!(nothing.level(), LimitLevel::Spent);
    let over = day(51 * DOLLAR, BotCaps::default());
    assert_eq!(over.remaining_micros(), 0);
    assert_eq!(over.resets_at().to_rfc3339(), "2027-01-01T00:00:00+00:00");
}

#[test]
fn ordinary_work_stops_at_the_warning_and_important_work_at_the_limit() {
    let warned = day(40 * DOLLAR, BotCaps::default());
    assert_eq!(
        allot(&warned, StopsAt::Warning, 0),
        Err(BotLimitReached::DailyLimit)
    );
    assert_eq!(allot(&warned, StopsAt::Limit, 0), Ok(5 * DOLLAR));

    let spent = day(50 * DOLLAR, BotCaps::default());
    assert_eq!(
        allot(&spent, StopsAt::Limit, 0),
        Err(BotLimitReached::DailyLimit)
    );
}

#[test]
fn a_run_gets_no_more_than_what_others_may_leave() {
    let today = day(30 * DOLLAR, BotCaps::default());
    assert_eq!(allot(&today, StopsAt::Limit, 15 * DOLLAR), Ok(5 * DOLLAR));
    assert_eq!(allot(&today, StopsAt::Limit, 17 * DOLLAR), Ok(3 * DOLLAR));
    assert_eq!(
        allot(&today, StopsAt::Limit, 20 * DOLLAR),
        Err(BotLimitReached::Reserved)
    );
}

#[test]
fn a_bots_own_cap_stops_only_that_bot() {
    let caps = BotCaps {
        daily_micros: Some(10 * DOLLAR),
        run_micros: Some(4 * DOLLAR),
    };
    let below = day(3 * DOLLAR, caps);
    assert_eq!(allot(&below, StopsAt::Limit, 0), Ok(4 * DOLLAR));
    assert_eq!(allot(&below, StopsAt::Limit, 5 * DOLLAR), Ok(2 * DOLLAR));

    let reached = day(10 * DOLLAR, caps);
    assert_eq!(
        allot(&reached, StopsAt::Limit, 0),
        Err(BotLimitReached::BotCap)
    );
    let other = reached.bot(OTHER).unwrap();
    assert_eq!(
        reached.allot(other, StopsAt::Limit, Reserved::default()),
        Ok(5 * DOLLAR)
    );
}

#[test]
fn a_change_tells_removing_a_cap_from_leaving_it() {
    let change: BotCapsChange = serde_json::from_str(r#"{"dailyCapMicros":null}"#).unwrap();
    assert_eq!(change.daily_cap_micros, Some(None));
    assert_eq!(change.run_cap_micros, None);

    for (body, fits) in [
        (r#"{"dailyCapMicros":0,"runCapMicros":1}"#, true),
        (r#"{"dailyCapMicros":-1}"#, false),
        (r#"{"runCapMicros":0}"#, false),
        (r#"{"runCapMicros":1000000000001}"#, false),
    ] {
        let change: BotCapsChange = serde_json::from_str(body).unwrap();
        assert_eq!(change.check().is_ok(), fits, "{body}");
    }
}

#[test]
fn run_costs_are_the_middle_and_the_ends() {
    assert_eq!(RunCosts::of(Vec::new()), None);
    let odd = RunCosts::of(vec![9, 1, 4]).unwrap();
    assert_eq!((odd.samples, odd.median_micros), (3, 4));
    assert_eq!((odd.lowest_micros, odd.highest_micros), (1, 9));
    let even = RunCosts::of(vec![8, 2, 4, 1]).unwrap();
    assert_eq!((even.samples, even.median_micros), (4, 3));
}
