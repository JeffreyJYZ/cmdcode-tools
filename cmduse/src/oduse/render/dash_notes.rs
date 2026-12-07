// The dashboard's footnotes: where the windows came from, and what the figures
// under them still owe a reader.
//
// Split from `dash` so the frame assembly stays readable and every file stays
// under the repo's line cap. One fact per line, and one source word per fact.
use crate::oduse::od::Plan;
use crate::oduse::snapshot::Source;
use crate::oduse::window::{self, Report, Span};

use super::dash_rows::{month_is_server, period_view};

/// The source word the footnote prints: the JSON's `meterSource` in the
/// reader's words, plus `stale` when the reading was held. `local` reads
/// `local estimate`, the word every other oduse surface uses for it.
fn source_word(report: &Report, source: Source) -> String {
    let stale = report
        .snapshot
        .as_ref()
        .is_some_and(|snapshot| snapshot.stale.is_some());
    match (source, stale) {
        (Source::Local, _) => Source::Local.label().to_string(),
        (source, false) => source.as_str().to_string(),
        (source, true) => format!("{} stale", source.as_str()),
    }
}

/// The windows the footnote's source word actually covers, when that is not
/// every row. The month is the headline and can be this store's own cut while
/// the 5-hour and weekly cells came from the account, so the word names its
/// figures instead of reading as a claim about the whole frame.
fn window_scope(report: &Report) -> Option<String> {
    if month_is_server(report) {
        return None;
    }
    let snapshot = report.snapshot.as_ref()?;
    let mut labels = Vec::new();
    if snapshot.five_hour().is_some() {
        labels.push("5h");
    }
    if snapshot.weekly().is_some() {
        labels.push("wk");
    }
    // An unstarted month has no figure, so it never reached the headline.
    if snapshot.month().is_some() {
        labels.push("month");
    }
    (!labels.is_empty()).then(|| labels.join("/"))
}

/// The account's billing period when it falls on a different day than the cut
/// the month figure was taken on. The header and the headline both name the
/// figure's own period, so this is the one place the other period is stated:
/// once, beside the source word, never swapped into one of them.
fn period_note(report: &Report) -> Option<String> {
    let view = period_view(report);
    if view.server {
        return None;
    }
    let server_end = report
        .snapshot
        .as_ref()?
        .period_end
        .as_deref()
        .and_then(cmduse_core::dates::parse_iso_utc)? as i64;
    let same_day = view
        .end_ms
        .is_some_and(|local| local.div_euclid(86_400_000) == server_end.div_euclid(86_400_000));
    if same_day {
        return None;
    }
    Some(format!(
        "account billing month ends {} · month figure: {}",
        super::date_of(server_end.div_euclid(86_400_000)),
        view.label
    ))
}

/// Every footnote the frame carries, in order: where the windows came from
/// (with the cap class, one fact per line), the account's period when it is not
/// the figure's, the wallet when it answered, the unpriced turns, the store
/// notes, and the reason no server meter answered.
pub(super) fn dashboard_notes(report: &Report, plan: &Plan) -> Vec<String> {
    let mut out = Vec::new();
    let meter = super::json::window_meter(report, plan);
    // One line for the windows' provenance and the cap class: two lines said
    // the same thing about the same figures. The source word is the JSON's
    // `meterSource` in the reader's words, scoped to the windows it describes
    // whenever the month headline came from somewhere else.
    let mut line = format!("windows: {}", source_word(report, meter.source));
    if let Some(scope) = window_scope(report) {
        line.push_str(&format!(" ({scope})"));
    }
    let month_caps = window::window_caps(&report.models, plan, Span::Month);
    if month_caps.looser.is_some() {
        line.push_str(&format!(" · {} caps", month_caps.chosen.label));
    }
    out.push(line);
    if let Some(period) = period_note(report) {
        out.push(period);
    }
    // A closed daemon is not news on the compact frame: only a balance that
    // answered prints, and its reason stays in `--verbose` and JSON.
    if report.wallet.is_some() {
        if let Some(wallet) = super::wallet::wallet_note(report) {
            out.push(wallet);
        }
    }
    // An unpriced turn counts as a request and contributes no credits, so the
    // total is short by its spend: say how many rather than let $0.00 read as
    // the whole truth.
    if report.month.unpriced > 0 {
        out.push(format!(
            "{} of {} turns have no catalogue rate, so their credits are absent",
            report.month.unpriced, report.month.requests
        ));
    }
    out.extend(report.notes.iter().cloned());
    if let Some(why) = &report.snapshot_error {
        out.push(format!("usage API: {why}"));
    }
    out
}
