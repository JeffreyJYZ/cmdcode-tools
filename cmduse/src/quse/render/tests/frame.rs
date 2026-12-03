// The frame's rules: the eight non-negotiables that are visible to a human.
// The three money rules live in `tests/money.rs`; this file keeps the structure.
use super::fixtures::{meter, report, view, RESET_MS, START_MS};
use crate::quse::render::*;
use crate::quse::status::{Source, Unavailable};

/// Rule 1: the headline is the server's own number, verbatim — and every money
/// figure on it derives from that percentage, not from this store's tokens.
#[test]
fn the_headline_is_the_servers_own_percentage() {
    let source = Source::Cli(meter());
    let report = report();
    let frame = dashboard(&view(&source, &report));
    let headline = frame.lines().nth(1).expect("a meter line");
    assert!(
        headline.contains("3.0% of 45,000 credits used"),
        "{headline}"
    );
    assert!(headline.contains("server"), "{headline}");
    // It is the server's figure, not a token-derived one: 3.0 is the server's
    // 3.0218 rounded to one decimal, and no other percentage appears on the line.
    assert_eq!(headline.matches('%').count(), 1, "{headline}");
}

/// An unavailable meter renders the reason and **no percentage at all**.
#[test]
fn an_unavailable_meter_prints_the_reason_and_no_percentage() {
    let source = Source::Unavailable(Unavailable::NotLoggedIn(
        "Not authenticated. Run: qwencloud login".into(),
    ));
    let report = report();
    let frame = dashboard(&view(&source, &report));
    assert!(frame.contains("not logged in"), "{frame}");
    // The fix, printed rather than described.
    assert!(frame.contains("qwencloud auth login"), "{frame}");
    // No share anywhere: an absent meter has no percentage to show.
    let meter_section: String = frame.lines().take(3).collect::<Vec<_>>().join("\n");
    assert!(
        !meter_section.contains('%'),
        "no meter percentage: {meter_section}"
    );
}

/// Rule 6: a missing reset instant means no countdown, not `reset now`.
#[test]
fn a_missing_reset_instant_means_no_countdown() {
    let mut without = meter();
    without.reset_at = None;
    without.period_end = None;
    without.windows[0].reset_at = None;
    let source = Source::Cli(without);
    let report = report();
    let mut plain = view(&source, &report);
    // The period had no boundary either — the caller resolves it separately, and
    // a `None` there is "no countdown", never a guessed month end.
    plain.period_end_ms = None;
    let frame = dashboard(&plain);
    assert!(!frame.contains("resets in"), "{frame}");
    assert!(!frame.contains("reset now"), "{frame}");
}

/// The frame's shape, pinned: header, meter, attribution, table — and the exact
/// register a human reads. A change here is a change to what the dashboard says.
#[test]
fn the_frame_reads_header_meter_attribution_table() {
    let source = Source::Cli(meter());
    let report = report();
    let frame = dashboard(&view(&source, &report));
    let lines: Vec<&str> = frame.lines().collect();
    assert_eq!(lines[0], "QwenCloud · Essential · month ends 2027-01-01");
    // The headline now carries the server's credits and its usage value too; the
    // pinned prefix is the share, the quota and the credit count derived from it.
    assert!(
        lines[1].starts_with("3.0% of 45,000 credits used (1,360) · $3.40 of $112.50 used"),
        "{}",
        lines[1]
    );
    assert!(
        lines[1].ends_with("· server"),
        "source word last: {}",
        lines[1]
    );
    assert!(lines[2].contains("turns"), "{}", lines[2]);
    assert!(lines[2].contains("tokens · local"), "{}", lines[2]);
    assert!(
        !lines[2].contains('$'),
        "the local line has no dollars: {}",
        lines[2]
    );
    assert!(lines[2].ends_with("· local"), "{}", lines[2]);
    // The table's heaviest model leads, and its header is the literal one.
    let table = lines
        .iter()
        .position(|l| *l == "MODEL TOKENS")
        .expect("a table");
    assert!(lines[table + 1].starts_with("MODEL"));
    assert!(lines[table + 2].starts_with("deepseek-v4.1-flash-1017"));
    // The period the server gave is not labelled as an inference.
    assert!(!frame.contains("calendar (inferred)"), "{frame}");
}

/// An inferred period is named on the header, never passed off as the plan's own.
#[test]
fn an_inferred_period_is_labelled() {
    let source = Source::Unavailable(Unavailable::Disabled);
    let report = report();
    let mut inferred = view(&source, &report);
    inferred.period_label = "calendar (inferred)";
    inferred.period_inferred = true;
    inferred.period_end_ms = None;
    inferred.period_start_ms = START_MS;
    let frame = dashboard(&inferred);
    assert!(frame
        .lines()
        .next()
        .unwrap()
        .contains("calendar (inferred)"));
}

/// Rule 2 again, on the store's empty side: no rows is not a zero spend.
#[test]
fn an_empty_store_says_so_instead_of_printing_zero() {
    let source = Source::Cli(meter());
    let empty = crate::quse::store::Report::default();
    let frame = dashboard(&view(&source, &empty));
    assert!(frame.contains("no local usage recorded"), "{frame}");
    assert!(!frame.contains("$0.00"), "no fabricated zero: {frame}");
    assert!(!frame.contains("MODEL TOKENS"), "no empty table: {frame}");
}

/// A model with no published rate is counted, never priced at a default.
#[test]
fn an_unpriced_model_is_named_not_priced() {
    let mut report = report();
    report.by_model.push(crate::quse::store::Row {
        id: "qwen-unknown".into(),
        tokens: super::fixtures::turn(1_000, 100, 0, 0),
        last_seen_ms: Some(RESET_MS),
    });
    let source = Source::Cli(meter());
    let frame = dashboard(&view(&source, &report));
    assert!(frame.contains("unpriced model: qwen-unknown"), "{frame}");
    // The table row exists but its spend cell is blank, never `$0.00`.
    let row = frame
        .lines()
        .find(|l| l.starts_with("qwen-unknown"))
        .expect("the row");
    assert!(
        !row.contains('$'),
        "an unpriced row carries no dollars: {row}"
    );
}
