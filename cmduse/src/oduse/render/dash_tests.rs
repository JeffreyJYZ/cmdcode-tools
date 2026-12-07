// The compact frame's own invariants: no figure is stated twice without a
// second measurement, and one fact gets one footnote line.
//
// Kept beside the dashboard rather than in oduse/tests so the test lives with
// the code it pins (status.rs makes the same choice). The shared fixture there
// is private to that module, so the few builders it needs are repeated here;
// the source-word half is `dash_words_tests.rs`.
use super::frame_of;
use crate::frame::{render, RenderOptions};
use crate::oduse::db::Row;
use crate::oduse::od;
use crate::oduse::snapshot::{Snapshot, Source, Window};
use crate::oduse::wallet::Wallet;
use crate::oduse::window::{self, Report};

/// 2027-01-15T08:00:00Z, the fixed instant the shared fixture uses.
const NOW_MS: i64 = 1_800_000_000_000;

pub(super) fn plan(id: &str) -> od::Plan {
    od::catalog().plan(id).expect("plan exists").clone()
}

fn report(rows: &[Row]) -> Report {
    let mut report = window::build(
        rows,
        &od::catalog(),
        od::DEFAULT_PLAN,
        NOW_MS,
        Some(window::calendar_month_start(NOW_MS)),
    );
    report.period_label = "calendar month".into();
    report.period_end_ms = Some(window::next_month(report.since_ms));
    report
}

fn window(kind: &str, remaining: f64, limit: f64) -> Window {
    Window {
        kind: kind.into(),
        remaining_credits: remaining,
        limit_credits: limit,
        window_start: Some("2027-01-14T08:00:00.000Z".into()),
        resets_at: Some("2027-01-15T14:21:22.000Z".into()),
    }
}

/// The live frame's shape: a store month with the account's 5-hour and weekly
/// blocks around it, the same credits in every local total, and optionally the
/// account's own month block.
pub(super) fn metered(with_month: bool) -> Report {
    let mut report = report(&[Row {
        at_ms: NOW_MS - 60_000,
        session: "conv_fixture".into(),
        project: "Greeting and Next Steps".into(),
        model: "deepseek-v4.1-flash".into(),
        input: 30_892,
        output: 147,
        ..Row::default()
    }]);
    report.month.credits = 12.10;
    report.month.requests = 11_100;
    if let Some(model) = report.models.first_mut() {
        model.month.credits = 12.10;
        model.month.requests = 11_100;
    }
    let mut windows = vec![
        window("5h", 50_000.0, 50_000.0),
        window("7d", 0.0, 150_000.0),
    ];
    if with_month {
        windows.push(window("month", 500_000.0, 500_000.0));
    }
    report.snapshot = Some(Snapshot {
        source: Source::Vela,
        windows,
        ..Default::default()
    });
    report
}

pub(super) fn frame(report: &Report) -> String {
    render(&frame_of(report, &plan("go"), 10), &RenderOptions::at(100))
}

pub(super) fn headline_word(text: &str) -> String {
    text.lines()
        .nth(1)
        .expect("the headline")
        .rsplit(" · ")
        .next()
        .unwrap_or_default()
        .to_string()
}

pub(super) fn source_note(text: &str) -> &str {
    text.lines()
        .find(|line| line.starts_with("windows: "))
        .expect("the source note")
}

pub(super) fn note_word(text: &str) -> String {
    let rest = source_note(text).trim_start_matches("windows: ");
    rest.split(" · ")
        .next()
        .unwrap_or_default()
        .split(" (")
        .next()
        .unwrap_or_default()
        .to_string()
}

/// Which route a word names, so `server` and `vela` compare as one family
/// rather than as two different claims.
pub(super) fn family(word: &str) -> &'static str {
    match word {
        "local" | "local estimate" => "local",
        "server" | "vela" | "vela stale" | "snapshot" | "snapshot stale" => "server",
        _ => "other",
    }
}

#[test]
fn a_restated_figure_is_dropped_and_a_second_measurement_is_labelled() {
    // The store month is the headline: the summary repeated its total, so only
    // the turn count stays. The table is per-model attribution, a different
    // measurement, so it keeps its figure.
    let text = frame(&metered(false));
    let summary = text
        .lines()
        .find(|line| line.contains("turns"))
        .expect("the summary");
    assert!(!summary.contains('$'), "the month is stated once: {text}");
    assert_eq!(
        text.matches("$12.10").count(),
        2,
        "headline + per-model: {text}"
    );

    // A server month leads: the store's own total is now a second measurement,
    // so it prints under a word that says which one it is.
    let text = frame(&metered(true));
    let summary = text
        .lines()
        .find(|line| line.contains("turns"))
        .expect("the summary");
    assert!(summary.contains("$12.10 local"), "{text}");
    assert!(text.contains("Model spend · local"), "{text}");
}

#[test]
fn the_caps_note_rides_the_source_line() {
    let text = frame(&metered(false));
    let notes: Vec<&str> = text
        .lines()
        .filter(|line| line.contains("Flash caps"))
        .collect();
    assert_eq!(notes.len(), 1, "one fact, one line: {text}");
    assert!(notes[0].starts_with("windows: "), "{text}");
    assert_eq!(
        notes[0].matches("vela").count(),
        1,
        "one source word: {text}"
    );
}

#[test]
fn the_wallet_is_its_own_line_when_it_answered() {
    let mut report = metered(false);
    report.wallet = Some(Wallet {
        balance_usd: 12.34,
        source: Some("vela".into()),
        profile: Some("pro".into()),
        user: Some("jyz".into()),
        ..Default::default()
    });
    report.wallet_source = Some(crate::oduse::meter::Source::Daemon);
    let text = frame(&report);
    let line = text
        .lines()
        .find(|line| line.starts_with("wallet: "))
        .expect("the wallet line");
    assert_eq!(line, "wallet: $12.34 · pro · jyz (daemon)");
    // A closed daemon is not news here: nothing prints and nothing is zeroed.
    let mut closed = metered(false);
    closed.wallet_error = Some("daemon not running at http://127.0.0.1:7456".into());
    assert!(!frame(&closed).contains("wallet"), "{}", frame(&closed));
}
