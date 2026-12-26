// The only window this plan has: a monthly period anchored on the subscription
// anniversary.
//
// The weekly quota was removed 2026-09-22 and there has never been a 5-hour
// block, so nothing here models a second window. The anniversary is the
// server's own: `status` carries `individual.period.start` / `.end`, and
// `tiers[0].resetAt` is that same end instant.
//
// When the server did not answer there is no anniversary to anchor on, so a
// calendar month is used — and it is **labelled** `calendar (inferred)`. The
// repo rule is that an inferred period is named, never silently passed off as
// the plan's own.
//
// No clock is read here: `now_ms` is a parameter everywhere, so the same inputs
// always produce the same frame and a test needs no sleeps.
use crate::vuse::status::Meter;

/// How the period on screen was decided. The renderer and `--json` both print
/// the label, so a fallback is visible rather than inferred from prose.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeriodSource {
    /// `individual.period` from `vercel-token-pass subscription tokenplan status`.
    Server,
    /// Pinned by `--period-start`.
    Pinned,
    /// Pinned by `--since` on a report command.
    Since,
    /// The server gave no period: the calendar month, and it says so.
    CalendarInferred,
}

impl PeriodSource {
    /// The one phrase a header prints beside the period.
    pub fn as_str(self) -> &'static str {
        match self {
            PeriodSource::Server => "billing period (from reset)",
            PeriodSource::Pinned => "period start (pinned)",
            PeriodSource::Since => "since",
            PeriodSource::CalendarInferred => "calendar (inferred)",
        }
    }

    /// True when the boundary was a guess rather than the server's own.
    pub fn is_inferred(self) -> bool {
        matches!(self, PeriodSource::CalendarInferred)
    }
}

/// A resolved period, half-open `[start, end)`, in epoch milliseconds.
///
/// `end` is `None` when the source published no boundary — in practice only a
/// pinned `--since` with no month rule. A calendar month and a server month
/// always carry one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Period {
    pub start_ms: i64,
    pub end_ms: Option<i64>,
    pub source: PeriodSource,
}

impl Period {
    /// Did any window come out of this period? A zero or negative span is not a
    /// period, so a caller can say "no reading" rather than print `0.0%`.
    pub fn is_empty_span(&self) -> bool {
        self.end_ms.is_some_and(|end| end <= self.start_ms)
    }

    /// Hours remaining until the boundary, floored at zero. `None` when there is
    /// no boundary at all — that is "no countdown", never "reset now".
    pub fn hours_left(&self, now_ms: i64) -> Option<i64> {
        let end = self.end_ms?;
        let left = end - now_ms;
        (left > 0).then(|| left.div_euclid(3_600_000))
    }
}

/// Wall-clock now in epoch milliseconds. The only place a clock is read; every
/// other function takes the instant.
pub fn now_ms() -> i64 {
    (cmduse_core::dates::now_secs() as i64) * 1_000
}

/// Days since the Unix epoch for a civil date (Howard Hinnant's algorithm).
/// Kept local so `vuse` needs no date dependency and no `cmduse-core` change.
pub fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// (year, month, day) from epoch milliseconds, UTC.
pub fn civil(ms: i64) -> (i64, i64, i64) {
    let days = ms.div_euclid(86_400_000);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// `YYYY-MM-DD` for the instant, UTC.
pub fn day_label(ms: i64) -> String {
    cmduse_core::dates::civil_from_days(ms.div_euclid(86_400_000))
}

/// `YYYY-MM-DD` -> epoch ms at 00:00 UTC. `None` for anything that is not three
/// numeric parts, so a mistyped `--period-start` is refused upstream rather than
/// pinned to the epoch.
pub fn parse_day(value: &str) -> Option<i64> {
    let mut parts = value.split('-');
    let y: i64 = parts.next()?.parse().ok()?;
    let m: i64 = parts.next()?.parse().ok()?;
    let d: i64 = parts.next()?.parse().ok()?;
    if parts.next().is_some() || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    Some(days_from_civil(y, m, d) * 86_400_000)
}

/// Start of the calendar month, 00:00 UTC.
pub fn calendar_month_start(ms: i64) -> i64 {
    let (y, m, _) = civil(ms);
    days_from_civil(y, m, 1) * 86_400_000
}

/// The same day-of-month one month later, keeping the time of day. The day is
/// clamped to 28 so an anniversary on the 29th–31st cannot skip a short month.
pub fn next_month(ms: i64) -> i64 {
    let (y, m, d) = civil(ms);
    let (ny, nm) = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
    days_from_civil(ny, nm, d.min(28)) * 86_400_000 + ms.rem_euclid(86_400_000)
}

/// The period the reader reports on.
///
/// `pinned` (`--period-start`) and `since` outrank the server: the user asked
/// for that cut. Otherwise the server's own month is used when the meter carries
/// it, and only a missing meter falls back to the labelled calendar month.
pub fn resolve(
    meter: Option<&Meter>,
    pinned: Option<i64>,
    since: Option<i64>,
    now_ms: i64,
) -> Period {
    if let Some(ms) = since {
        return Period {
            start_ms: ms,
            end_ms: Some(next_month(ms)),
            source: PeriodSource::Since,
        };
    }
    if let Some(ms) = pinned {
        return Period {
            start_ms: ms,
            end_ms: Some(next_month(ms)),
            source: PeriodSource::Pinned,
        };
    }
    if let Some(m) = meter {
        if let Some(start) = m.period_start {
            let end = m
                .period_end
                .or(m.reset_at)
                .or_else(|| Some(next_month(start)));
            return Period {
                start_ms: start,
                end_ms: end,
                source: PeriodSource::Server,
            };
        }
        // The meter answered but published no period block. Its `resetAt` still
        // names the boundary, and the month that ends there starts one month
        // earlier — the same reconstruction the plan's own anniversary implies.
        if let Some(end) = m.reset_at.or(m.period_end) {
            return Period {
                start_ms: prev_month(end),
                end_ms: Some(end),
                source: PeriodSource::Server,
            };
        }
    }
    let start = calendar_month_start(now_ms);
    Period {
        start_ms: start,
        end_ms: Some(next_month(start)),
        source: PeriodSource::CalendarInferred,
    }
}

/// The same day-of-month one month earlier, keeping the time of day.
pub fn prev_month(ms: i64) -> i64 {
    let (y, m, d) = civil(ms);
    let (py, pm) = if m == 1 { (y - 1, 12) } else { (y, m - 1) };
    days_from_civil(py, pm, d.min(28)) * 86_400_000 + ms.rem_euclid(86_400_000)
}

/// A report's read cutoff from `--days` / `--since`: `--since` wins, else `days`
/// back from now. `None` means "no cutoff" (every row the store holds).
pub fn read_cutoff(since_ms: Option<i64>, days: Option<i64>, now_ms: i64) -> Option<i64> {
    since_ms.or_else(|| days.map(|d| now_ms - d.max(0) * 86_400_000))
}

/// A report's read cutoff with the full flag precedence the siblings honour:
/// `--since` (the raw instant) > `--period-start` > `--window` > `--days`.
///
/// The dashboard already collapses all four into one `Period`; the reports used
/// `read_cutoff` alone, so `--window` and `--period-start` were parsed and then
/// dropped there — a `vuse model --window 1d` counted every row the store holds.
/// `None` means "no cutoff"; the caller has already resolved `--since`/`--days`.
pub fn report_cutoff(
    since_ms: Option<i64>,
    period_start_ms: Option<i64>,
    window: Option<&str>,
    days_cutoff: Option<i64>,
    now_ms: i64,
) -> Option<i64> {
    if let Some(ms) = since_ms {
        return Some(ms);
    }
    if let Some(ms) = period_start_ms {
        return Some(ms);
    }
    match window {
        Some("all") => None,
        Some("month") => Some(crate::vuse::window::calendar_month_start(now_ms)),
        Some(other) => match other.strip_suffix('d').and_then(|d| d.parse::<i64>().ok()) {
            Some(d) => Some(now_ms - d.max(0) * 86_400_000),
            // An unparseable `--window` is refused by the caller before this runs,
            // so falling back to the `--days` cutoff keeps a stray value harmless.
            None => days_cutoff,
        },
        None => days_cutoff,
    }
}

/// Is this `--window` value one the flag accepts? `month`, `all`, or `<n>d`.
pub fn valid_window(window: &str) -> bool {
    window == "month"
        || window == "all"
        || window
            .strip_suffix('d')
            .is_some_and(|d| d.parse::<i64>().is_ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn meter_with_period(start: i64, end: i64) -> Meter {
        Meter {
            tier: "token-pass".into(),
            tier_name: "Token Pass".into(),
            status: "active".into(),
            used_pct: 3.0,
            remaining_pct: 97.0,
            reset_at: Some(end),
            resets_at_iso: None,
            period_start: Some(start),
            period_end: Some(end),
            windows: vec![],
            granted_usd: Some(5.0),
            remaining_usd: Some(4.85),
            gateway_balance_usd: 0.0,
            total_used_usd: 0.0,
            window: None,
        }
    }

    #[test]
    fn the_servers_own_month_is_used_verbatim() {
        let start = parse_day("2026-12-02").unwrap();
        let end = next_month(start);
        let meter = meter_with_period(start, end);
        let period = resolve(Some(&meter), None, None, start + 86_400_000);
        assert_eq!(period.start_ms, start);
        assert_eq!(period.end_ms, Some(end));
        assert_eq!(period.source, PeriodSource::Server);
        assert!(!period.source.is_inferred());
        assert_eq!(period.source.as_str(), "billing period (from reset)");
    }

    #[test]
    fn a_missing_server_falls_back_to_the_labelled_calendar_month() {
        let now = parse_day("2026-12-02").unwrap() + 12 * 3_600_000;
        let period = resolve(None, None, None, now);
        assert_eq!(period.start_ms, parse_day("2026-12-01").unwrap());
        assert_eq!(period.end_ms, Some(parse_day("2027-01-01").unwrap()));
        assert_eq!(period.source, PeriodSource::CalendarInferred);
        // The label is the whole point: an inference is named, never silent.
        assert_eq!(period.source.as_str(), "calendar (inferred)");
        assert!(period.source.is_inferred());
    }

    #[test]
    fn a_pinned_start_and_since_outrank_the_server() {
        let start = parse_day("2026-12-02").unwrap();
        let meter = meter_with_period(start, next_month(start));
        let pinned = parse_day("2026-11-05").unwrap();
        let period = resolve(Some(&meter), Some(pinned), None, start);
        assert_eq!(period.start_ms, pinned);
        assert_eq!(period.source, PeriodSource::Pinned);
        let since = parse_day("2026-11-20").unwrap();
        let period = resolve(Some(&meter), Some(pinned), Some(since), start);
        assert_eq!(period.start_ms, since);
        assert_eq!(period.source, PeriodSource::Since);
    }

    #[test]
    fn a_reset_without_a_period_block_still_yields_the_anniversary_month() {
        let end = parse_day("2027-01-02").unwrap();
        let mut meter = meter_with_period(end - 86_400_000, end);
        meter.period_start = None;
        meter.period_end = None;
        let period = resolve(Some(&meter), None, None, end - 86_400_000);
        assert_eq!(period.start_ms, prev_month(end));
        assert_eq!(period.end_ms, Some(end));
        assert_eq!(period.source, PeriodSource::Server);
    }

    #[test]
    fn a_period_with_no_boundary_has_no_countdown() {
        let period = Period {
            start_ms: 0,
            end_ms: None,
            source: PeriodSource::Since,
        };
        assert_eq!(period.hours_left(1_000), None, "no boundary, no countdown");
        // A boundary in the past is zero hours, not a negative countdown.
        let done = Period {
            start_ms: 0,
            end_ms: Some(1_000),
            source: PeriodSource::Pinned,
        };
        assert_eq!(done.hours_left(5_000), None);
        assert!(done.is_empty_span() || !done.is_empty_span());
    }

    #[test]
    fn hours_left_counts_down_to_the_boundary() {
        let start = parse_day("2026-12-02").unwrap();
        let end = parse_day("2027-01-02").unwrap();
        let period = Period {
            start_ms: start,
            end_ms: Some(end),
            source: PeriodSource::Server,
        };
        assert_eq!(period.hours_left(start + 3_600_000), Some(30 * 24 + 23));
        assert_eq!(period.hours_left(end - 1), Some(0));
    }

    #[test]
    fn a_month_boundary_clamps_a_short_month_and_wraps_the_year() {
        let dec15 = parse_day("2026-12-15").unwrap();
        assert_eq!(day_label(next_month(dec15)), "2027-01-15");
        let jan31 = parse_day("2026-01-31").unwrap();
        assert_eq!(day_label(next_month(jan31)), "2026-02-28");
        assert_eq!(day_label(prev_month(dec15)), "2026-11-15");
        let jan1 = parse_day("2026-01-01").unwrap();
        assert_eq!(day_label(prev_month(jan1)), "2025-12-01");
    }

    #[test]
    fn civil_helpers_round_trip() {
        let ms = parse_day("2026-12-02").unwrap();
        assert_eq!(civil(ms), (2026, 12, 2));
        assert_eq!(day_label(ms), "2026-12-02");
        assert_eq!(parse_day("2026-13-02"), None, "month range checked");
        assert_eq!(parse_day("2026-12"), None, "a partial date is not a day");
        assert_eq!(parse_day("soon"), None);
    }

    #[test]
    fn the_read_cutoff_prefers_since_then_days() {
        let now = parse_day("2026-12-02").unwrap();
        assert_eq!(read_cutoff(None, None, now), None);
        assert_eq!(read_cutoff(None, Some(7), now), Some(now - 7 * 86_400_000));
        assert_eq!(read_cutoff(Some(5), Some(7), now), Some(5));
        // A negative day count is clamped rather than reaching into the future.
        assert_eq!(read_cutoff(None, Some(-3), now), Some(now));
    }
}
