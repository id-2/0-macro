//! Report period math, ported from `src/periods.ts` of `@deepseek-ai/dsh-timeline`
//! (MIT). Levels are the configured intervals in ascending order; level 0 is
//! the shortest.

/// Minutes in 7 days, the longest allowed interval.
pub const MAX_INTERVAL_MINUTES: u64 = 7 * 24 * 60;
/// Shortest allowed interval: the scheduler runs every 15 minutes.
pub const MIN_INTERVAL_MINUTES: u64 = 15;

/// True when `minutes` has 1 to 5 strictly ascending values within bounds.
pub fn valid_intervals(minutes: &[u64]) -> bool {
    !minutes.is_empty()
        && minutes.len() <= 5
        && minutes
            .iter()
            .all(|m| (MIN_INTERVAL_MINUTES..=MAX_INTERVAL_MINUTES).contains(m))
        && minutes.windows(2).all(|w| w[0] < w[1])
}

/// The highest level whose period elapsed since its last report and whose
/// tree changed in that time. Returns `(level, start_ms, end_ms)`.
///
/// `report_ends[level]` is the end of the last report of that level; a missing
/// entry counts from `started_at`. One run writes at most one report per
/// session, so a session costs at most one model call per run.
pub fn due_level(
    minutes: &[u64],
    report_ends: &[i64],
    started_at: i64,
    changed_at: i64,
    now: i64,
) -> Option<(usize, i64, i64)> {
    (0..minutes.len()).rev().find_map(|level| {
        let last = report_ends
            .get(level)
            .copied()
            .filter(|end| *end > started_at);
        let start = last.unwrap_or(started_at);
        let period = i64::try_from(minutes[level] * 60_000).ok()?;
        // Before the first report, a change at `started_at` itself counts.
        let changed = if last.is_some() {
            changed_at > start
        } else {
            changed_at >= start
        };
        (now - start >= period && changed).then_some((level, start, now))
    })
}
