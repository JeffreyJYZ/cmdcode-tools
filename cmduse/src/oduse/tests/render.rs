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
fn the_headline_names_the_period_the_windows_line_names_each_window() {
    let text = render::render_dashboard(&dashboard_report(), &plan("go"), 10, false);
    let lines: Vec<&str> = text.lines().collect();
    assert!(lines[0].starts_with("OpenDesign · "), "{text}");
    // The headline is the period total, in the shape `cmduse` uses: the spend,
    // the cap and the share, all saying "monthly". It is never a short window.
    assert!(lines[1].contains("monthly credits used"), "{text}");
    assert!(
        !lines[1].contains("5-hour"),
        "headline is not the 5h window: {text}"
    );
    // Every percentage on the windows line names its own window.
    let windows = lines[2];
    assert!(windows.contains("5h "), "{windows}");
    assert!(windows.contains("wk "), "{windows}");
    assert_eq!(text.matches("credits used").count(), 1, "{text}");
}

#[test]
fn a_local_fallback_headline_carries_no_server_denominator() {
    // With no snapshot the spend is still real and the cap is published, so the
    // month is measured locally — and the source word says so.
    let local = render::render_dashboard(&live_report(), &plan("go"), 10, false);
    let head = local.lines().nth(1).unwrap();
    assert!(head.contains("monthly credits used"), "{local}");
    assert!(local.contains("local estimate"), "{local}");
    assert!(!local.contains("vela"), "{local}");
}

#[test]
fn the_default_dashboard_shows_its_published_windows() {
    let text = render::render_dashboard(&dashboard_report(), &plan("go"), 10, false);
    // A snapshot 5-hour window is a reading, so it appears on the windows line
    // with its own label and the server's reset; the month is the headline and
    // so does not repeat below it.
    let windows = text
        .lines()
        .find(|line| line.starts_with("5h ") && line.contains(" · wk "))
        .expect("one compact windows line");
    assert_eq!(windows.matches("(reset").count(), 1, "{windows}");
    assert!(!windows.contains("mo "), "month repeated: {windows}");
    assert!(!text.contains("LIMIT"), "{text}");
    assert!(!text.contains("LOCAL"), "{text}");
}

#[test]
fn the_month_appears_once_and_never_as_a_second_percentage() {
    // The month is the headline on both routes: the dollars there, and no `mo`
    // cell below it. A server monthly policy is the one exception, and then the
    // headline is that policy's own percentage.
    let text = render::render_dashboard(&live_report(), &plan("go"), 10, false);
    let month = text.lines().nth(1).expect("the month headline").to_string();
    assert!(month.contains("monthly credits used"), "{month}");
    assert_eq!(text.matches("mo ").count(), 0, "month once: {text}");
    let metered = render::render_dashboard(&dashboard_report(), &plan("go"), 10, false);
    assert!(
        metered
            .lines()
            .nth(1)
            .unwrap()
            .contains("monthly credits used"),
        "{metered}"
    );
}

#[test]
fn a_window_without_a_reading_prints_nothing() {
    // Rows older than five hours and seven days but inside the month: the two
    // short windows have no reading, so no `0%` stands in for a measurement.
    // The month has one, and keeps it.
    let mut report = report(&[row(
        NOW_MS - 10 * 86_400_000,
        "deepseek-v4.1-flash",
        30_892,
        147,
    )]);
    report.snapshot = None;
    let text = render::render_dashboard(&report, &plan("go"), 10, false);
    assert!(text.contains("monthly credits used"), "{text}");
    for gone in ["5h ", "wk ", "(reset"] {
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
        windows.matches("local estimate").count(),
        1,
        "one marker for the line: {windows}"
    );
    assert!(!windows.contains("(reset"), "no invented reset: {windows}");
}

#[test]
fn the_source_word_can_only_be_the_one_that_produced_the_number() {
    // A server figure and a local cut are exclusive: the line names the route
    // that actually answered, never both, and never the wrong one.
    let mut metered_report = dashboard_report();
    if let Some(snapshot) = metered_report.snapshot.as_mut() {
        snapshot.source = crate::oduse::snapshot::Source::Vela;
    }
    let metered = render::render_dashboard(&metered_report, &plan("go"), 10, false);
    assert!(metered.contains("vela"), "{metered}");
    assert!(
        !metered.contains("local estimate"),
        "a vela-sourced render must not say local estimate: {metered}"
    );
    assert!(
        !metered.contains("account snapshot"),
        "one qualifier only: {metered}"
    );
    // The fallback says exactly the opposite, and never claims the server.
    let local = render::render_dashboard(&live_report(), &plan("go"), 10, false);
    assert!(local.contains("local estimate"), "{local}");
    assert!(
        !local.contains("vela"),
        "a fallback render must not say vela: {local}"
    );
    // The cap class is not a source word, so it survives on either line.
    assert!(metered.contains("Flash caps"), "{metered}");
    assert!(local.contains("Flash caps"), "{local}");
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
    // The month is the headline; a snapshot weekly is a reading, so it prints
    // on the windows line with its own label.
    assert!(
        text.lines()
            .nth(1)
            .unwrap()
            .contains("monthly credits used"),
        "{text}"
    );
    let windows = text.lines().nth(2).expect("the windows line");
    assert!(windows.starts_with("wk "), "{windows}");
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
fn the_compact_default_shows_every_published_window() {
    // Go publishes three windows: the month on the headline, the 5-hour and the
    // weekly on the windows line. Each percentage names its own window, and no
    // server meter is needed for any of them.
    let text = render::render_dashboard(&live_report(), &plan("go"), 10, false);
    let head = text.lines().nth(1).expect("the month headline");
    assert!(head.contains("monthly credits used"), "{text}");
    let windows = text
        .lines()
        .find(|line| line.starts_with("5h "))
        .expect("the windows line");
    for label in ["5h ", "wk "] {
        assert!(windows.contains(label), "{label} missing: {windows}");
    }
    // One percentage per window, none shared.
    assert_eq!(windows.matches('%').count(), 2, "{windows}");
}

#[test]
fn a_local_estimate_is_declared_once_per_line() {
    let text = render::render_dashboard(&live_report(), &plan("go"), 10, false);
    let windows = text
        .lines()
        .find(|line| line.starts_with("5h "))
        .expect("the windows line");
    assert_eq!(
        windows.matches("local estimate").count(),
        1,
        "one marker for the line: {windows}"
    );
    assert!(!windows.contains("no session cookie"), "{windows}");
}

#[test]
fn the_window_line_uses_the_cap_class_of_the_models_used() {
    // `deepseek-v4.1-flash` draws on the Flash set ($10/5h, $30/wk, $120/mo),
    // not the plan's Eco set, so each percentage divides by the Flash figure.
    let report = live_report();
    let pick = crate::oduse::window::window_caps(
        &report.models,
        &plan("go"),
        crate::oduse::window::Span::FiveHour,
    );
    assert_eq!(pick.chosen.label, "Flash", "fixture draws on the Flash set");
    let five = pick.chosen.five_hour_usd.expect("a 5-hour cap");
    let share = report.five_hour.credits / five * 100.0;
    let expected = format!(
        "5h {}%",
        if (share - share.round()).abs() < 1e-9 {
            format!("{}", share.round() as i64)
        } else {
            format!("{share:.1}")
        }
    );
    let text = render::render_dashboard(&report, &plan("go"), 10, false);
    let windows = text.lines().find(|l| l.starts_with("5h ")).unwrap();
    assert!(windows.contains(&expected), "{expected} in {windows}");
    // The line names the set it used, once, so the divisor is never ambiguous.
    assert_eq!(windows.matches("Flash caps").count(), 1, "{windows}");
    // A model on the plan's own set needs no marker: there is nothing to
    // disambiguate when every row divides by the published cap.
    let eco = super::fixture::report(&[row(NOW_MS - 60_000, "glm-5.3-flash", 30_892, 147)]);
    let text = render::render_dashboard(&eco, &plan("go"), 10, false);
    if let Some(windows) = text.lines().find(|l| l.starts_with("5h ")) {
        assert!(!windows.contains("caps"), "single set: {windows}");
    }
}

#[test]
fn no_reset_is_invented_for_a_rolling_window() {
    // The 5-hour and 7-day cuts roll from this machine's observation window,
    // and the calendar month is not the plan's cycle, so no countdown appears.
    let text = render::render_dashboard(&live_report(), &plan("go"), 10, false);
    let windows = text.lines().find(|l| l.starts_with("5h ")).unwrap();
    assert!(!windows.contains("(reset"), "{windows}");
    assert!(!windows.contains("resets in"), "{windows}");
}

#[test]
fn verbose_is_unchanged() {
    // The compact default changed; the full dashboard did not, so it still
    // carries the rolling vocabulary and the looser set's comparison.
    let full = render::render_verbose(
        &live_report(),
        &plan("go"),
        "/tmp/a.db",
        10,
        false,
        DEFAULT_BAR_WIDTH,
    );
    for expected in [
        "rolling 5h",
        "rolling 7d",
        "Flash caps; Eco would be $18.00",
        "Flash caps; Eco would be $55.00",
        "Flash caps; Eco would be $220.00",
    ] {
        assert!(full.contains(expected), "{expected} missing: {full}");
    }
}

#[test]
fn a_plan_without_a_five_hour_cap_prints_no_five_hour_cell() {
    // Plus/Pro/Max publish a monthly and a 7-day cap and no 5-hour one, so the
    // line carries exactly those two — not a `—`, not a footnote. The month is
    // the headline, so the windows line holds the weekly alone.
    for id in ["plus", "pro", "max"] {
        let text = render::render_dashboard(&live_report(), &plan(id), 10, false);
        assert!(
            text.lines()
                .nth(1)
                .unwrap()
                .contains("monthly credits used"),
            "{id}: {text}"
        );
        let windows = text
            .lines()
            .find(|line| line.contains("wk "))
            .unwrap_or_else(|| panic!("{id} must show its weekly window: {text}"));
        assert!(!windows.contains("5h "), "{id} has no 5h cap: {windows}");
        assert!(
            !windows.contains("mo "),
            "{id} month is the headline: {windows}"
        );
        assert_eq!(windows.matches('%').count(), 1, "{id}: {windows}");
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
