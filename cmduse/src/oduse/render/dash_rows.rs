// The dashboard's window rows: each window's reading, already formatted for
// the frame.
//
// Split from `dash` so the frame assembly stays readable and both files stay
// under the repo's line cap. Nothing here decides layout.
use crate::oduse::od::Plan;
use crate::oduse::window::{self, Report, Span};
use cmduse_core::money;

/// One countdown to a reset instant: no instant, an implausible one, or one
/// already past reads as absent, never as a guessed next boundary.
fn countdown(at_ms: Option<i64>, now_ms: i64) -> Option<String> {
    let at = at_ms.filter(|ms| *ms as f64 >= cmduse_core::wire::MIN_PLAUSIBLE_EPOCH_MS)?;
    let secs = (at - now_ms).max(0) / 1000;
    (secs > 0).then(|| cmduse_core::duration(secs as u64))
}

/// A server instant as a countdown; an unstarted block has none, and says so
/// instead of counting down from nothing.
fn reset_of(window: Option<&crate::oduse::snapshot::Window>, now_ms: i64) -> Option<String> {
    let window = window?;
    if window.unstarted() {
        return Some("not started yet".into());
    }
    let at = window
        .resets_at
        .as_deref()
        .and_then(cmduse_core::dates::parse_iso_utc)? as i64;
    countdown(Some(at), now_ms)
}

/// A share at the one decimal the console shows: the endpoint serves credits,
/// not a percent, so the figure is divided here and rounded once.
fn share(used: f64, cap: f64) -> f64 {
    ((used / cap * 100.0) * 10.0).round() / 10.0
}

/// The one period the frame names: the month figure's own cut. The header
/// (label and end date) and the headline's reset both read it, so they cannot
/// name different periods, and `server` is the same condition that decides the
/// headline's source word.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct PeriodView {
    pub label: String,
    pub end_ms: Option<i64>,
    pub server: bool,
}

/// Resolve that period once. A started server month is the account's own
/// block, ended at its `resetsAt` (the billing summary's period end only when
/// the window carries no instant). Otherwise it is this store's cut: the
/// caller's period label and its resolved end.
pub(super) fn period_view(report: &Report) -> PeriodView {
    let server = report
        .snapshot
        .as_ref()
        .and_then(|snapshot| snapshot.month())
        .filter(|window| !window.unstarted());
    if let Some(window) = server {
        let end_ms = window
            .resets_at
            .as_deref()
            .and_then(cmduse_core::dates::parse_iso_utc)
            .map(|ms| ms as i64)
            .or_else(|| {
                report
                    .snapshot
                    .as_ref()
                    .and_then(|snapshot| snapshot.period_end.as_deref())
                    .and_then(cmduse_core::dates::parse_iso_utc)
                    .map(|ms| ms as i64)
            });
        return PeriodView {
            label: "billing month".into(),
            end_ms,
            server: true,
        };
    }
    PeriodView {
        label: report.period_label.clone(),
        end_ms: report.period_end_ms,
        server: false,
    }
}

/// Whether the month headline is the account's own window. Only the month can
/// fall back while the short windows are the server's: `vela` publishes 5-hour
/// and weekly blocks, and a billing month only when the plan has a monthly
/// policy.
pub(super) fn month_is_server(report: &Report) -> bool {
    period_view(report).server
}

/// The month: the headline. A server month is the console's own credits; with
/// none, this store's spend against the cap its models draw on, cut at the same
/// period end the header prints.
pub(super) fn month_row(report: &Report, plan: &Plan) -> crate::frame::WindowRow {
    use crate::frame::{PctSource, Unit, WindowRow};

    let view = period_view(report);
    let server = report
        .snapshot
        .as_ref()
        .and_then(|snapshot| snapshot.month())
        .filter(|window| !window.unstarted());
    let caps = window::window_caps(&report.models, plan, Span::Month);
    if let Some(window) = server {
        let used = window.used_usd();
        let cap = window.limit_usd();
        return WindowRow {
            label: "Monthly".into(),
            used,
            cap: (cap > 0.0).then_some(cap),
            unit: Unit::Dollars,
            pct: (cap > 0.0).then(|| share(used, cap)),
            // The endpoint serves credits, so the share is divided here; the
            // figure is still the server's own data, rounded to its display.
            pct_source: PctSource::Server,
            reset: reset_of(Some(window), report.now_ms),
            note: None,
            bar: true,
            ..WindowRow::default()
        };
    }
    let cap = caps.chosen.monthly_usd;
    let pct = (cap > 0.0 && report.month.requests > 0).then(|| share(report.month.credits, cap));
    WindowRow {
        label: "Monthly".into(),
        used: report.month.credits,
        cap: (cap > 0.0).then_some(cap),
        unit: Unit::Dollars,
        pct,
        pct_source: PctSource::Local,
        // The same instant the header's `ends` date is drawn from.
        reset: view
            .end_ms
            .and_then(|end| countdown(Some(end), report.now_ms)),
        note: (pct.is_none() && report.month.credits > 0.0)
            .then(|| format!("{} this month", money(report.month.credits)))
            .or_else(|| {
                (pct.is_none() && report.month.requests == 0).then(|| "no usage yet".into())
            }),
        bar: pct.is_some(),
        ..WindowRow::default()
    }
}

/// One short window, from the resolved meter (server when it answered, else
/// this store's cut). A window with no rows and no server answer prints a dash.
pub(super) fn short_row(
    label: &str,
    spent: f64,
    cap: Option<f64>,
    server: Option<&crate::oduse::snapshot::Window>,
    local_requests: u64,
    now_ms: i64,
) -> crate::frame::WindowRow {
    use crate::frame::{PctSource, Unit, WindowRow};

    let from_server = server.is_some();
    let cap = cap.filter(|cap| *cap > 0.0);
    let pct = cap
        .filter(|_| from_server || local_requests > 0)
        .map(|cap| share(spent, cap));
    WindowRow {
        label: label.into(),
        used: spent,
        cap,
        unit: Unit::Dollars,
        pct,
        pct_source: if from_server {
            PctSource::Server
        } else {
            PctSource::Local
        },
        reset: if from_server {
            reset_of(server, now_ms)
        } else {
            None
        },
        note: None,
        bar: false,
        ..WindowRow::default()
    }
}
