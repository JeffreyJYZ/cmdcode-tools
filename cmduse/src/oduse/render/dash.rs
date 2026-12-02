// The dashboard: one frame of windows, the wallet, and the per-model table.
//
// The 5-hour and weekly figures are the account's own when either server route
// answered (`oduse::snapshot`: the bundled `vela` CLI first, then the console
// cookie), and only the month is always this machine's own cut. A local reading
// is a measurement — priced from the catalogue against the store's token counts
// — so it prints, labelled, rather than being dropped for want of a server.
//
// The caps are per model class, so each row asks `window_caps` which set its own
// models draw on and says so when that is not the plan's headline set.
use crate::oduse::od::Plan;
use crate::oduse::window::{self, Report, Span};
use cmduse_core::money;
use std::sync::atomic::{AtomicBool, Ordering};

use super::ink::Ink;
use super::verbose::render_verbose;

/// Whether the full legacy dashboard is in force. `--verbose` is shared by all
/// four binaries; each renderer keeps its own original layout for it.
static VERBOSE: AtomicBool = AtomicBool::new(cfg!(test));

/// Restore the full dashboard for this process (CLI `--verbose` only).
pub fn set_verbose(on: bool) {
    VERBOSE.store(on, Ordering::Relaxed);
}

/// `limit` rows to show; `usize::MAX` for all. The compact default is one line
/// per model; `--verbose` keeps the original frame.
pub fn render_text(
    report: &Report,
    plan: &Plan,
    db_path: &str,
    rows: usize,
    colour: bool,
    bar_width: usize,
) -> String {
    if VERBOSE.load(Ordering::Relaxed) {
        render_verbose(report, plan, db_path, rows, colour, bar_width)
    } else {
        render_dashboard(report, plan, rows, colour)
    }
}

/// A percentage exactly as the server's credits allow: whole when it lands on
/// one, one decimal otherwise, so `90` never becomes `90.0`.
fn pct_label(value: f64) -> String {
    if (value - value.round()).abs() < 1e-9 {
        format!("{}", value.round() as i64)
    } else {
        format!("{value:.1}")
    }
}

/// The compact dashboard: the account's own window meter leads when either
/// server route answered; the 5-hour and weekly cells come from it. With no
/// server answer the 5-hour and weekly cells are this store's rolling cuts and
/// the month leads instead, with one `local estimate` marker for the line — a
/// local figure is a measurement, so it prints rather than being dropped. No
/// percentage is invented for a window with no reading. Only columns the source
/// can fill are printed: caps are per model class here, so there is no per-model
/// `LIMIT`/`LOCAL` to show and no footnote explaining their absence. Single
/// spaces let `wrap_text` wrap a long id.
pub fn render_dashboard(report: &Report, plan: &Plan, rows: usize, colour: bool) -> String {
    let ink = Ink::new(colour);
    let mut out = String::from("OpenDesign");
    // A server period is the plan's own billing month, so it replaces the
    // calendar cut this machine assumed — both the label and the end date.
    let server_period = report
        .snapshot
        .as_ref()
        .and_then(|s| s.period_end.as_deref())
        .and_then(cmduse_core::dates::parse_iso_utc)
        .map(|ms| ms as i64);
    if server_period.is_some() {
        out.push_str(" · billing month");
    } else if !report.period_label.is_empty() {
        out.push_str(&format!(" · {}", report.period_label));
    }
    let end = server_period.or(report.period_end_ms);
    if let Some(end) = end {
        out.push_str(&format!(", ends {}", super::date_of(end / 86_400_000)));
    }
    out.push('\n');

    // The headline names the period total, never a short window: `ocuse` and
    // `cmduse` lead with the same shape (`98% of limit used`, `$68.72 of $70.00
    // monthly credits used`), and a `7.6% of 5-hour` line sitting above a
    // `wk`/`mo` line it is not part of reads as a period total that is not one.
    // The 5-hour and weekly blocks belong on the windows line below, each
    // labelled with its own window, so no percentage is left unqualified.
    let month_caps = window::window_caps(&report.models, plan, Span::Month);
    let month_cap = month_caps.chosen.monthly_usd;
    let server_month = report.snapshot.as_ref().and_then(|s| s.month());
    let head = if let Some(window) = server_month.filter(|w| w.left_pct().is_some()) {
        // A plan that publishes a monthly policy has a real month meter.
        let used = 100.0 - window.left_pct().unwrap_or(0.0);
        let mut head = format!("{}% of monthly credits used", ink.cyan_on(pct_label(used)));
        if window.unstarted() {
            head.push_str(" · not started yet");
        } else if let Some(at) = window
            .resets_at
            .as_deref()
            .and_then(cmduse_core::dates::parse_iso_utc)
        {
            let secs = ((at as i64 - report.now_ms) / 1000).max(0) as u64;
            if secs > 0 {
                head.push_str(&format!(" · resets in {}", cmduse_core::duration(secs)));
            }
        }
        head
    } else if month_cap > 0.0 && report.month.requests > 0 {
        // Same shape as `cmduse`: the spend, the cap it is measured against and
        // the share, all naming the month so the figure is never a bare number.
        let used = report.month.credits / month_cap * 100.0;
        format!(
            "{} of {} monthly credits used · {}%",
            ink.cyan_on(money(report.month.credits)),
            money(month_cap),
            ink.cyan_on(pct_label(used))
        )
    } else {
        ink.cyan_on(format!(
            "{} credits this month",
            money(report.month.credits)
        ))
    };
    out.push_str(&head);
    out.push('\n');

    // Every window the source gave a reading appears here, each labelled with
    // its own window, so no percentage is left unqualified. A server window's
    // `leftPct` is a reading; a local cut's is one only when rows actually fell
    // inside it — no rows means no percentage, not `0%`. The month is on the
    // headline, so it prints here only when the plan publishes its own monthly
    // policy (a real server month the headline already used is not repeated).
    let snapshot_reset = |at: Option<&str>| {
        crate::render::reset_countdown(
            at.and_then(cmduse_core::dates::parse_iso_utc)
                .map(|ms| ms as i64),
            report.now_ms,
        )
    };
    // A server window's reset is an instant the plan itself anchors; an
    // unstarted block has none, so it says so instead of counting down from
    // nothing.
    let server_reset = |window: &crate::oduse::snapshot::Window| -> Option<String> {
        if window.unstarted() {
            Some("not started yet".to_string())
        } else {
            snapshot_reset(window.resets_at.as_deref())
        }
    };
    let pct_of = |used: f64, cap: f64| format!("{}%", pct_label(used / cap * 100.0));
    let mut parts: Vec<(&str, String, Option<String>)> = Vec::new();
    let five_cap = window::window_caps(&report.models, plan, Span::FiveHour)
        .chosen
        .five_hour_usd;
    if let Some(window) = report
        .snapshot
        .as_ref()
        .and_then(|s| s.five_hour())
        .filter(|w| w.left_pct().is_some())
    {
        let left = window.left_pct().unwrap_or(0.0);
        parts.push(("5h", pct_of(100.0 - left, 100.0), server_reset(window)));
    } else if let Some(cap) = five_cap.filter(|cap| *cap > 0.0) {
        if report.five_hour.requests > 0 {
            parts.push(("5h", pct_of(report.five_hour.credits, cap), None));
        }
    }
    let week_cap = window::window_caps(&report.models, plan, Span::Weekly)
        .chosen
        .weekly_usd;
    if let Some(window) = report
        .snapshot
        .as_ref()
        .and_then(|s| s.weekly())
        .filter(|w| w.left_pct().is_some())
    {
        let left = window.left_pct().unwrap_or(0.0);
        parts.push(("wk", pct_of(100.0 - left, 100.0), server_reset(window)));
    } else if let Some(cap) = week_cap.filter(|cap| *cap > 0.0) {
        if report.weekly.requests > 0 {
            parts.push(("wk", pct_of(report.weekly.credits, cap), None));
        }
    }
    // The month is the headline unless the plan publishes a monthly policy; only
    // then does it own a cell here, with the server's own reset.
    if let Some(window) = server_month.filter(|w| w.left_pct().is_some()) {
        let left = window.left_pct().unwrap_or(0.0);
        parts.push(("mo", pct_of(100.0 - left, 100.0), server_reset(window)));
    }
    if !parts.is_empty() {
        let mut line = crate::render::windows_line(&parts);
        // Exactly one qualifier after the cap class, and it is the source that
        // actually produced these numbers: the route's own name when a server
        // window gave them, `local estimate` only when this machine's cut did.
        // Never both — a line cannot be the meter and an estimate at once.
        let mut markers: Vec<String> = Vec::new();
        if month_caps.looser.is_some() {
            // Which limit the percentages are measured against. Not a source
            // word, so it survives whichever source won.
            markers.push(format!("{} caps", month_caps.chosen.label));
        }
        match report.snapshot.as_ref().map(|s| s.source) {
            Some(source) => {
                // A held reading keeps the route's name and adds `stale`, so the
                // number is never presented as just measured.
                if report.snapshot.as_ref().is_some_and(|s| s.stale.is_some()) {
                    markers.push(format!("{} stale", source.as_str()));
                } else {
                    markers.push(source.as_str().into());
                }
            }
            None => markers.push("local estimate".into()),
        }
        line.push_str(&format!(" ({})", markers.join(" · ")));
        out.push_str(&ink.dim_on(line));
        out.push('\n');
    }

    let models: Vec<&crate::oduse::window::ModelUsage> = report
        .models
        .iter()
        .filter(|model| model.month.credits > 0.0)
        .collect();
    let shown = models.len().min(rows);
    if !models.is_empty() {
        out.push('\n');
        out.push_str("MODEL SPEND\n");
        for model in models.iter().take(shown) {
            out.push_str(&format!(
                "{} {}\n",
                model.id,
                ink.cyan_on(money(model.month.credits))
            ));
        }
        if models.len() > shown {
            out.push_str(&ink.dim_on(format!("… {} more", models.len() - shown)));
            out.push('\n');
        }
    }
    if let Some(why) = &report.snapshot_error {
        out.push_str(&ink.dim_on(format!("usage API: {why}")));
        out.push('\n');
    }
    for note in &report.notes {
        out.push_str(&ink.dim_on(note.clone()));
        out.push('\n');
    }
    out
}
