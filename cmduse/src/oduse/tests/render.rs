// Presentation: the colour contract and the wording the dashboard must not lose
// (estimate, absent cap, wallet reason).
use super::fixture::{live_report, plan, report, row, NOW_MS};
use crate::oduse::render::{self, DEFAULT_BAR_WIDTH};
use crate::oduse::wallet::Wallet;
use crate::report_render::Fmt;

#[test]
fn the_dashboard_carries_the_turn_it_was_given() {
    let text = render::render_text(
        &live_report(),
        &plan("go"),
        "/tmp/app.sqlite",
        10,
        false,
        DEFAULT_BAR_WIDTH,
    );
    assert!(text.contains("deepseek-v4.1-flash"), "{text}");
    assert!(text.contains("credits"), "{text}");
    // 30,892 in + 147 out: $0.0047 list, x0.5 = $0.0024 credits — under a cent,
    // so the fixture's own turn rounds to $0.00.
    assert!(text.contains("$0.00"), "cents round the tiny turn: {text}");
    assert!(
        text.contains("cache reads priced from Open Design's published model-prices list"),
        "the cache rate's real source: {text}"
    );
    assert!(
        !text.contains("these are estimates"),
        "published rows are not blanket estimates: {text}"
    );
    assert!(text.contains("/tmp/app.sqlite"), "{text}");
}

/// A plan without a 5-hour cap prints no 5-hour row: absent, never zero.
#[test]
fn a_cap_the_plan_does_not_publish_is_absent() {
    let go = render::render_text(&live_report(), &plan("go"), "/tmp/a.db", 10, false, 20);
    assert!(go.contains("5-hour"), "{go}");
    let pro = render::render_text(&live_report(), &plan("pro"), "/tmp/a.db", 10, false, 20);
    assert!(!pro.contains("5-hour"), "{pro}");
    // Pro's plan-model credits are published, with no local meter.
    assert!(pro.contains("plan-model credits $120.00"), "{pro}");
}

/// The two short windows are this machine's own cuts, so each row says what it
/// actually measured — the product anchors them somewhere it cannot know.
#[test]
fn the_rolling_windows_say_they_are_rolling() {
    let go = render::render_text(&live_report(), &plan("go"), "/tmp/a.db", 10, false, 20);
    assert!(go.contains("rolling 5h"), "{go}");
    assert!(go.contains("rolling 7d"), "{go}");
    let pro = render::render_text(&live_report(), &plan("pro"), "/tmp/a.db", 10, false, 20);
    assert!(!pro.contains("rolling 5h"), "{pro}");
    assert!(pro.contains("rolling 7d"), "{pro}");
}

/// A turn the catalogue cannot price counts as a request and no credits, so the
/// frame says how many such turns it summed rather than letting $0.00 read as
/// "this model spent nothing".
#[test]
fn an_unpriced_turn_is_named_not_rounded_to_zero() {
    let rows = vec![row(NOW_MS - 60_000, "some-new-model", 5_000, 100)];
    let report = super::fixture::report(&rows);
    let text = render::render_text(&report, &plan("go"), "/tmp/a.db", 10, false, 20);
    let line = text
        .lines()
        .find(|l| l.contains("some-new-model"))
        .expect("the model has a row");
    assert!(
        !line.contains("$0.00"),
        "no figure where the rate is unknown: {line}"
    );
    assert!(line.contains('—'), "every money column is absent: {line}");
    assert!(
        text.contains("1 of 1 turns have no catalogue rate"),
        "{text}"
    );
}

#[test]
fn the_wallet_prints_when_it_answered_and_explains_itself_when_it_did_not() {
    let mut answered = live_report();
    answered.wallet = Some(Wallet {
        balance_usd: 12.5,
        source: Some("vela".into()),
        profile: Some("pro".into()),
        user: Some("jyz".into()),
        stale: true,
        ..Default::default()
    });
    answered.wallet_source = Some(crate::oduse::meter::Source::Daemon);
    let text = render::render_text(&answered, &plan("go"), "/tmp/a.db", 10, false, 20);
    assert!(
        text.contains("wallet: $12.50 · pro · jyz · cached (daemon)"),
        "{text}"
    );
    // The API route says so and carries the expiry date beside the windows.
    let mut api = live_report();
    api.wallet = Some(Wallet {
        balance_usd: 1.0,
        expires_at: Some("2026-12-16T13:21:22.000Z".into()),
        ..Default::default()
    });
    api.wallet_source = Some(crate::oduse::meter::Source::Api);
    let text = render::render_text(&api, &plan("go"), "/tmp/a.db", 10, false, 20);
    assert!(
        text.contains("wallet: $1.00 (api) · expires 2026-12-16"),
        "{text}"
    );

    let mut silent = live_report();
    silent.wallet_error = Some("daemon not running at http://127.0.0.1:7456".into());
    let text = render::render_text(&silent, &plan("go"), "/tmp/a.db", 10, false, 20);
    assert!(text.contains("wallet: daemon not running"), "{text}");
    // A refusal the daemon reported itself: the renderer owns the `wallet: `
    // label, so the composed line must carry it exactly once.
    let mut refused = live_report();
    refused.wallet_error = Some("unauthorized (control key expired)".into());
    let text = render::render_text(&refused, &plan("go"), "/tmp/a.db", 10, false, 20);
    assert!(
        text.contains("wallet: unauthorized (control key expired)"),
        "{text}"
    );
    assert!(
        !text.contains("wallet: wallet:"),
        "one label, not two: {text}"
    );
    // A named reason is not a failure: the dashboard still rendered.
    assert!(text.contains("period:"), "{text}");
}

#[test]
fn every_renderer_respects_the_colour_flag() {
    let report = live_report();
    let ink_cases: Vec<(&str, String, String)> = vec![
        (
            "render_text",
            render::render_text(&report, &plan("go"), "/tmp/a.db", 10, false, 20),
            render::render_text(&report, &plan("go"), "/tmp/a.db", 10, true, 20),
        ),
        (
            "statusline_template",
            render::statusline_template(&report, &plan("go"), "{period} {month}", false, false, 20),
            render::statusline_template(&report, &plan("go"), "{period} {month}", true, false, 20),
        ),
        (
            "compact_line",
            render::compact_line(&report, &plan("go"), &[], false),
            render::compact_line(&report, &plan("go"), &[], true),
        ),
        (
            "plans_text",
            render::plans_text(false),
            render::plans_text(true),
        ),
        (
            "models_text",
            render::models_text("go", false),
            render::models_text("go", true),
        ),
        (
            "model_text",
            render::model_text(&report, "deepseek-v4.1-flash", false),
            render::model_text(&report, "deepseek-v4.1-flash", true),
        ),
    ];
    for (name, plain, coloured) in ink_cases {
        assert!(
            !plain.contains('\x1b'),
            "{name} leaked escapes when off: {plain}"
        );
        assert!(
            coloured.contains('\x1b'),
            "{name} rendered nothing coloured when on: {coloured}"
        );
    }
    // Machine formats ignore the colour flag entirely.
    let rows = vec![row(NOW_MS - 60_000, "glm-5.3-flash", 10, 20)];
    for fmt in [Fmt::Json, Fmt::Csv] {
        for colour in [false, true] {
            let out = render::bucket_text(
                &rows,
                &super::fixture::catalog(),
                NOW_MS,
                7 * 86_400_000,
                86_400_000,
                0,
                colour,
                fmt,
                usize::MAX,
            );
            assert!(!out.contains('\x1b'), "{fmt:?} must never be coloured");
        }
    }
}

// --- Dashboard UX: the compact default -------------------------------------

fn dashboard_report() -> crate::oduse::window::Report {
    let mut report = report(&[row(NOW_MS - 60_000, "deepseek-v4.1-flash", 30_892, 147)]);
    report.snapshot = Some(crate::oduse::snapshot::Snapshot {
        windows: vec![crate::oduse::snapshot::Window {
            kind: "5h".into(),
            remaining_credits: 41_850.0,
            limit_credits: 50_000.0,
            window_start: None,
            resets_at: Some("2027-01-15T14:21:22.000Z".into()),
        }],
        ..Default::default()
    });
    report
}

#[test]
fn the_account_meter_leads_and_is_the_only_headline_percentage() {
    let text = render::render_dashboard(&dashboard_report(), &plan("go"), 10, false);
    let lines: Vec<&str> = text.lines().collect();
    assert!(lines[0].starts_with("OpenDesign · "), "{text}");
    assert!(
        lines[1].starts_with("16.3% of 5-hour credits used"),
        "{text}"
    );
    assert!(lines[1].contains("resets in"), "{text}");
    assert_eq!(text.matches("credits used").count(), 1, "{text}");
    // With no snapshot there is no meter, so dollars are printed instead of a
    // percentage that has no denominator.
    let local = render::render_dashboard(&live_report(), &plan("go"), 10, false);
    assert!(
        local
            .lines()
            .nth(1)
            .unwrap()
            .contains("credits this month (local estimate)"),
        "{local}"
    );
}

#[test]
fn the_default_dashboard_shows_its_published_windows() {
    let text = render::render_dashboard(&dashboard_report(), &plan("go"), 10, false);
    // The snapshot's 5-hour meter owns the headline, so only the local 7-day
    // cut and the month remain below it. The month carries the period end; the
    // rolling 7-day cut carries no reset to invent.
    let windows = text
        .lines()
        .find(|line| line.starts_with("wk ") && line.contains(" · mo "))
        .expect("one compact windows line");
    assert_eq!(windows.matches("(reset").count(), 1, "{windows}");
    assert!(!windows.contains("5h "), "headline repeated: {windows}");
    assert!(!text.contains("LIMIT"), "{text}");
    assert!(!text.contains("LOCAL"), "{text}");
}

#[test]
fn the_month_is_rendered_once_with_its_reset() {
    // With no meter the month is the headline, with its own reset, and never a
    // second cell on the windows line.
    let text = render::render_dashboard(&live_report(), &plan("go"), 10, false);
    let month = text.lines().nth(1).expect("the month headline").to_string();
    assert!(
        month.contains("credits this month (local estimate)"),
        "{month}"
    );
    assert_eq!(
        text.matches(" · mo ").count(),
        0,
        "month printed twice: {text}"
    );
    let metered = render::render_dashboard(&dashboard_report(), &plan("go"), 10, false);
    let lines: Vec<&str> = metered.lines().collect();
    assert!(lines[1].contains("5-hour credits used"), "{metered}");
    assert!(lines[1].contains("resets in"), "{metered}");
}

#[test]
fn a_window_without_a_reading_prints_nothing() {
    // Rows older than five hours and seven days but inside the month: the two
    // short windows have no reading, so no `0%` stands in for a measurement.
    let mut report = report(&[row(
        NOW_MS - 10 * 86_400_000,
        "deepseek-v4.1-flash",
        30_892,
        147,
    )]);
    report.snapshot = None;
    let text = render::render_dashboard(&report, &plan("go"), 10, false);
    assert!(
        text.contains("credits this month (local estimate)"),
        "{text}"
    );
    for gone in ["5h ", "wk ", "mo ", "0%", "(reset"] {
        assert!(!text.contains(gone), "unfounded {gone}: {text}");
    }
}

#[test]
fn a_local_window_says_it_is_local_once() {
    let text = render::render_dashboard(&live_report(), &plan("go"), 10, false);
    let windows = text
        .lines()
        .find(|line| line.starts_with("5h ") && line.contains(" · wk "))
        .expect("the local windows line");
    assert_eq!(
        windows.matches("(local estimate)").count(),
        1,
        "one marker for the line: {windows}"
    );
    assert!(!windows.contains("(reset"), "no invented reset: {windows}");
}

#[test]
fn no_window_is_shown_that_the_source_does_not_publish() {
    // Plus publishes a 7-day cap and no 5-hour one; a plan that does not
    // throttle on a 5-hour basis must not get a 5-hour cell or a footnote.
    let mut report = live_report();
    report.snapshot = Some(crate::oduse::snapshot::Snapshot {
        windows: vec![crate::oduse::snapshot::Window {
            kind: "7d".into(),
            remaining_credits: 40_000.0,
            limit_credits: 50_000.0,
            window_start: None,
            resets_at: Some("2027-01-22T08:00:00.000Z".into()),
        }],
        ..Default::default()
    });
    let text = render::render_dashboard(&report, &plan("plus"), 10, false);
    for gone in ["5h ", "five-hour", "no 5-hour"] {
        assert!(!text.contains(gone), "{gone} printed for Plus: {text}");
    }
    // The snapshot's 7-day meter owns the headline; only the month is left on
    // the windows line, with the period end.
    assert!(
        text.lines().nth(1).unwrap().contains("weekly credits used"),
        "{text}"
    );
    let windows = text.lines().nth(2).expect("the windows line");
    assert!(windows.starts_with("mo "), "{windows}");
}

#[test]
fn local_rows_sit_under_a_column_that_names_them() {
    let text = render::render_dashboard(&dashboard_report(), &plan("go"), 10, false);
    assert!(text.contains("MODEL SPEND\n"), "{text}");
    let row = text.lines().find(|l| l.starts_with("deepseek")).unwrap();
    assert!(row.starts_with("deepseek-v4.1-flash $"), "{row}");
    assert!(!text.contains("LIMIT"), "{text}");
    assert!(!text.contains("LOCAL"), "{text}");
}

#[test]
fn no_explanatory_footnote_in_the_default_dashboard() {
    let text = render::render_dashboard(&dashboard_report(), &plan("go"), 10, false);
    for gone in [
        "caps are per model class",
        "LIMIT and LOCAL",
        "usage outside this store",
        "limit change",
        "allowance changed",
        "credits = list-price",
        "cache reads priced",
    ] {
        assert!(!text.contains(gone), "footnote: {gone} in {text}");
    }
}

#[test]
fn a_long_model_id_is_not_clipped() {
    let mut report = dashboard_report();
    let id = format!("{}-flash", "x".repeat(90));
    report.models[0].id = id.clone();
    let text = render::render_dashboard(&report, &plan("go"), 10, false);
    let wrapped = crate::wrap_text(&text, Some(30));
    assert!(wrapped.replace('\n', "").contains(&id), "{wrapped}");
}

#[test]
fn verbose_renders_yesterday_output_byte_for_byte() {
    let full = render::render_verbose(
        &live_report(),
        &plan("go"),
        "/tmp/a.db",
        10,
        false,
        DEFAULT_BAR_WIDTH,
    );
    // The catalogue's origin depends on this machine's cache; normalise that
    // one environment line before pinning the layout.
    let normalised: String = full
        .lines()
        .map(|line| {
            if line.starts_with("catalogue: ") {
                "catalogue: <provenance>"
            } else {
                line
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    assert_eq!(normalised, GOLDEN_VERBOSE, "the full layout moved");
}

const GOLDEN_VERBOSE: &str = r#"OpenDesign usage — credits, from /tmp/a.db
period: calendar month · ends 2027-02-01 · 1 requests · $0.00 credits · 30.9K in / 147 out tokens
catalogue: <provenance>

DESIGN Go $220.00/month · $55.00/week · $18.00/5h · 10 concurrent (per model: Flash $120.00/mo; Eco $220.00/mo)
  windows: local estimate — no session cookie
  5-hour   $0.00 · 0.0% of $10.00 (Flash caps; Eco would be $18.00) · rolling 5h
  Weekly   $0.00 · 0.0% of $30.00 (Flash caps; Eco would be $55.00) · rolling 7d
  Monthly  $0.00 · 0.0% of $120.00 (Flash caps; Eco would be $220.00) · ends 2027-02-01 · no period anchor

MODEL                        MULT    CREDITS   SHARE       5H       WK     REQ
deepseek-v4.1-flash          x0.5      $0.00  100.0%    $0.00    $0.00       1

credits = list-price $ x the model's multiplier; cache reads priced from Open Design's published model-prices list. Only a rate with no published source is an estimate, and any turn priced that way is counted below."#;
