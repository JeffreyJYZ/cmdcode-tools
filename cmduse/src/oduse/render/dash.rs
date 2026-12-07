// The dashboard: one frame of windows, the wallet, and the per-model table.
//
// The 5-hour and weekly figures are the account's own when either server route
// answered (`oduse::snapshot`: the bundled `vela` CLI first, then the console
// cookie), and only the month is always this machine's own cut. A local reading
// is a measurement - priced from the catalogue against the store's token counts
// - so it prints, labelled, rather than being dropped for want of a server.
//
// The caps are per model class, so each row asks `window_caps` which set its own
// models draw on and says so when that is not the plan's headline set.
use crate::oduse::od::Plan;
use crate::oduse::window::Report;
use cmduse_core::money;
use std::sync::atomic::{AtomicBool, Ordering};

use super::dash_notes::dashboard_notes;
use super::dash_rows::{month_is_server, month_row, period_view, short_row};
use super::verbose::render_verbose;

/// Whether the full legacy dashboard is in force. `--verbose` is shared by all
/// four binaries; each renderer keeps its own original layout for it.
static VERBOSE: AtomicBool = AtomicBool::new(cfg!(test));

/// Restore the full dashboard for this process (CLI `--verbose` only).
pub fn set_verbose(on: bool) {
    VERBOSE.store(on, Ordering::Relaxed);
}

/// `limit` rows to show; `usize::MAX` for all. The default is the framed
/// dashboard; `--verbose` keeps the original frame.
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
        dashboard_frame(report, plan, rows, colour, bar_width)
    }
}

/// The one frame, drawn by the shared renderer.
pub fn render_dashboard(report: &Report, plan: &Plan, rows: usize, colour: bool) -> String {
    dashboard_frame(report, plan, rows, colour, super::DEFAULT_BAR_WIDTH)
}

fn dashboard_frame(
    report: &Report,
    plan: &Plan,
    rows: usize,
    colour: bool,
    bar_width: usize,
) -> String {
    crate::frame::render(
        &frame_of(report, plan, rows),
        &crate::frame::RenderOptions {
            width: crate::ocuse::render::resolved_width(),
            colour,
            ascii: false,
            bar_width,
        },
    )
}

fn frame_of(report: &Report, plan: &Plan, rows: usize) -> crate::frame::Frame {
    use crate::frame::{Frame, ModelTable};

    // One period for the header and the headline's reset, resolved once.
    let period = period_view(report);
    let mut context = vec![plan.label.clone()];
    if !period.label.is_empty() {
        context.push(period.label.clone());
    }
    let mut frame = Frame {
        title: "OpenDesign".into(),
        plan: Some(context.join(" · ")),
        period_end: period
            .end_ms
            .map(|ms| super::date_of(ms.div_euclid(86_400_000))),
        ..Frame::default()
    };

    let snapshot = report.snapshot.as_ref();
    let meter = super::json::window_meter(report, plan);
    frame.windows.push(month_row(report, plan));
    let five = snapshot.and_then(|snapshot| snapshot.five_hour());
    // A window the plan does not publish gets no cell at all: an absent cap is
    // not a zero, and a `5h —` on Plus would read as one that exists but failed.
    if meter.five_hour_cap.is_some() || five.is_some() {
        frame.windows.push(short_row(
            "5h",
            meter.five_hour_spent,
            meter.five_hour_cap,
            five,
            report.five_hour.requests,
            report.now_ms,
        ));
    }
    let week = snapshot.and_then(|snapshot| snapshot.weekly());
    if meter.weekly_cap.is_some() || week.is_some() {
        frame.windows.push(short_row(
            "wk",
            meter.weekly_spent,
            meter.weekly_cap,
            week,
            report.weekly.requests,
            report.now_ms,
        ));
    }

    frame.summary = Some(summary_line(report));

    let models: Vec<&crate::oduse::window::ModelUsage> = report
        .models
        .iter()
        .filter(|model| model.month.requests > 0)
        .collect();
    let shown = models.len().min(rows);
    if !models.is_empty() {
        let mut table_rows: Vec<crate::frame::ModelRow> = models
            .iter()
            .take(shown)
            .map(|model| crate::frame::ModelRow {
                name: model.id.clone(),
                // An unpriced model has no figure at all: `$0.00` would claim it
                // spent nothing rather than that its rate is unknown.
                cells: vec![if model.priced {
                    money(model.month.credits)
                } else {
                    "—".into()
                }],
            })
            .collect();
        if models.len() > shown {
            table_rows.push(crate::frame::ModelRow {
                name: format!("… {} more", models.len() - shown),
                cells: Vec::new(),
            });
        }
        frame.table = Some(ModelTable {
            // The table is always this store's attribution. When a server
            // month leads the frame, that is a second measurement and the
            // title says which one; otherwise the headline already is it.
            title: if month_is_server(report) {
                "Model spend · local".into()
            } else {
                "Model spend".into()
            },
            columns: ["MODEL", "SPEND"].map(str::to_string).to_vec(),
            rows: table_rows,
        });
    }
    frame.footnotes = dashboard_notes(report, plan);
    frame
}

/// The period aggregate under the windows. The turn count is this store's own
/// and has no server twin, so it always prints. The money prints only when the
/// month headline is a server figure: then it is a different measurement (this
/// store's attributed spend) and carries the word that says so; when the
/// headline is already this store's number, it is the same figure twice.
fn summary_line(report: &Report) -> String {
    let mut line = format!("{} turns", cmduse_core::compact(report.month.requests));
    if month_is_server(report) {
        line.push_str(&format!(" · {} local", money(report.month.credits)));
    }
    line
}

#[cfg(test)]
#[path = "dash_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "dash_words_tests.rs"]
mod word_tests;

#[cfg(test)]
#[path = "dash_period_tests.rs"]
mod period_tests;
