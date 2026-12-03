// The report period: which span the figures cover, and where it ends.
//
// Same precedence as the other three binaries — an explicit `--since` instant,
// then `--period-start`, then `--window`, then the inferred anniversary — so one
// habit works everywhere. Only the source-forced difference remains: the 7-day
// window resets from a subscription start nothing local records, which is why the
// frame labels its rolling cut instead of printing a reset instant.
use crate::cli;
use crate::oduse::window;

/// `YYYY-MM-DD` -> epoch ms at 00:00 UTC.
pub fn parse_day(value: &str) -> Option<i64> {
    let mut parts = value.split('-');
    let y: i64 = parts.next()?.parse().ok()?;
    let m: i64 = parts.next()?.parse().ok()?;
    let d: i64 = parts.next()?.parse().ok()?;
    (1..=12).contains(&m).then_some(())?;
    (1..=31).contains(&d).then_some(())?;
    Some(window::days_from_civil(y, m, d) * 86_400_000)
}

#[derive(Debug, Clone)]
pub struct Period {
    /// `None` only for the inferred anniversary, which `window::build` resolves
    /// from the rows it reads.
    pub start: Option<i64>,
    pub label: String,
    pub inferred: bool,
    /// Whether this span is a boundary the **plan** actually uses (a pinned
    /// start, an explicit `--since`, the subscription anniversary) rather than
    /// one this machine assumed. Only an anchored span has an elapsed share
    /// worth printing: a calendar month is not the plan's cycle.
    pub anchored: bool,
    /// The `--window` mode that produced it ("month", "all", "<n>d"), so `end`
    /// can resolve from the report's own start.
    pub mode: String,
}

pub fn resolve(
    args: &cli::Args,
    now_ms: i64,
    since_override: Option<i64>,
) -> Result<Period, String> {
    let mode = args.window.clone().unwrap_or_else(|| "month".into());
    let label = |mode: &str| match mode {
        "all" => "all time".to_string(),
        "month" => "calendar month".to_string(),
        other => other.to_string(),
    };
    if let Some(ms) = since_override {
        return Ok(Period {
            start: Some(ms),
            label: format!("since {}", args.since.clone().unwrap_or_default()),
            inferred: false,
            anchored: true,
            mode,
        });
    }
    // `model [--days N | --since ISO]`: an explicit `--days` is a window of its
    // own, not only a read cutoff. Without this branch the period stayed on the
    // calendar month, so `--days 365` read a year of rows and then counted only
    // the current month (`n:0` where `--since` gave `n:1`). `--window`,
    // `--period-start` and `--infer-anniversary` still outrank it.
    if matches!(args.subcmd, Some(crate::cli::SubCmd::Model))
        && args.window.is_none()
        && args.period_start.is_none()
        && !args.infer_anniversary
    {
        if let Some(days) = args.last {
            let d = days as i64;
            return Ok(Period {
                start: Some(now_ms - d * 86_400_000),
                label: format!("last {d}d"),
                inferred: false,
                anchored: false,
                mode: format!("{d}d"),
            });
        }
    }
    if let Some(day) = args.period_start.as_deref() {
        let Some(ms) = parse_day(day) else {
            return Err(format!("--period-start needs YYYY-MM-DD (got '{day}')"));
        };
        return Ok(Period {
            start: Some(ms),
            label: "period start (pinned)".into(),
            inferred: false,
            anchored: true,
            mode,
        });
    }
    // Inference outranks the window mode: it pins the start itself.
    if args.infer_anniversary {
        return Ok(Period {
            start: None,
            label: "subscription anniversary (inferred)".into(),
            inferred: true,
            anchored: true,
            mode,
        });
    }
    if mode == "all" {
        return Ok(Period {
            start: Some(0),
            label: label("all"),
            inferred: false,
            anchored: false,
            mode,
        });
    }
    if mode == "month" {
        return Ok(Period {
            start: Some(window::calendar_month_start(now_ms)),
            label: label("month"),
            inferred: false,
            anchored: false,
            mode,
        });
    }
    if let Some(d) = mode.strip_suffix('d').and_then(|v| v.parse::<i64>().ok()) {
        return Ok(Period {
            start: Some(now_ms - d * 86_400_000),
            label: label(&mode),
            inferred: false,
            anchored: false,
            mode,
        });
    }
    Err(format!(
        "oduse: --window expects month, all, or <n>d (got {mode})"
    ))
}

/// The read cutoff a period actually needs.
///
/// The cutoff used to be a flat 120 days no matter what was on screen, so a
/// calendar-month dashboard deserialized three months of turns it then threw
/// away. On this machine `session_message` holds ~2.7 GB of assistant JSON in
/// that window, which made a one-shot spend 33 s inside the JSON reader.
///
/// What the report genuinely needs is the period's own start and the 7-day cut
/// (a rolling window that can begin after a month boundary, on the 1st/2nd). The
/// anniversary heuristic is the one path that reads further back, because it asks
/// for the oldest turn it was given — so only `--infer-anniversary` takes the
/// full lookback, and `--window all` takes everything.
///
/// An explicit `--days` is a truncation, not a hint: it stays exactly `now − N`
/// as it always was, because that flag's documented job is to cut the read off
/// there even when the period is a calendar month.
pub fn read_since(now_ms: i64, period: &Period, days: Option<i64>) -> i64 {
    if let Some(days) = days {
        return now_ms - days * 86_400_000;
    }
    let week = now_ms - window::WEEKLY_SECS * 1000;
    let lookback = now_ms - window::LOOKBACK_SECS * 1000;
    if period.inferred {
        return lookback;
    }
    match period.start {
        // `--window all`: every turn the store holds.
        Some(0) => 0,
        Some(start) => start.min(week),
        None => lookback,
    }
}

/// The period's end, resolved from the report's own start so an inferred
/// anniversary gets one too. `--window all` has no boundary (`None`).
pub fn end(since_ms: i64, mode: &str, inferred: bool) -> Option<i64> {
    if inferred {
        return Some(window::next_month(since_ms));
    }
    if mode == "all" {
        return None;
    }
    match mode.strip_suffix('d').and_then(|v| v.parse::<i64>().ok()) {
        Some(d) => Some(since_ms + d * 86_400_000),
        None => Some(window::next_month(since_ms)),
    }
}
