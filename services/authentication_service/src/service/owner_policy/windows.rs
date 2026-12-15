use super::*;
use chrono::{Datelike, Duration, NaiveDate, TimeZone};
use chrono_tz::Tz;

fn midnight(date: NaiveDate, zone: Tz) -> Stamp {
    let wall = date.and_hms_opt(0, 0, 0).unwrap();
    if let Some(local) = zone.from_local_datetime(&wall).earliest() {
        return local.to_utc();
    }
    // Some offsets jump at midnight. Find the first real instant on or after
    // the target date, including the case where an entire date was skipped.
    let mut low = wall.and_utc() - Duration::days(2);
    let mut high = wall.and_utc() + Duration::days(2);
    while (high - low).num_seconds() > 1 {
        let t = low + Duration::seconds((high - low).num_seconds() / 2);
        if t.with_timezone(&zone).date_naive() < date {
            low = t;
        } else {
            high = t;
        }
    }
    high
}

pub(super) fn next_boundary(period: Period, t: Stamp, zone: Tz) -> Stamp {
    let day = t.with_timezone(&zone).date_naive();
    match period {
        Period::Concurrent | Period::Day => midnight(day + Duration::days(1), zone),
        Period::Week => midnight(
            day + Duration::days(7 - i64::from(day.weekday().num_days_from_monday())),
            zone,
        ),
        Period::Month => midnight(day.with_day(1).unwrap() + chrono::Months::new(1), zone),
        Period::Minute => Utc
            .timestamp_opt((t.timestamp().div_euclid(60) + 1) * 60, 0)
            .unwrap(),
        Period::Package => t + Duration::hours(5),
    }
}

pub(super) fn edition_at(history: &[Edition], at: Stamp) -> usize {
    history.partition_point(|v| v.at <= at).saturating_sub(1)
}

// The second result marks the partial calendar window at a zone transition.
pub(super) fn selected(
    history: &[Edition],
    created_at: Stamp,
    period: Period,
    now: Stamp,
) -> (usize, bool) {
    debug_assert!(period != Period::Package);
    let initial = edition_at(history, created_at);
    // A new zone must not pull the old calendar's next boundary forward.
    // Coalesce all publications up to that boundary under the old calendar.
    let mut index = initial;
    let mut partial = false;
    while let Some(next) = history.get(index + 1) {
        let boundary = next_boundary(
            period,
            next.at - Duration::nanoseconds(1),
            history[index].policy.time_zone,
        );
        if boundary > now {
            break;
        }
        let applied = edition_at(history, boundary);
        let zone = history[applied].policy.time_zone;
        partial = period.calendar()
            && history[index].policy.time_zone != zone
            && next_boundary(period, boundary - Duration::nanoseconds(1), zone) != boundary
            && now < next_boundary(period, boundary, zone);
        index = applied;
    }
    (index, partial)
}
