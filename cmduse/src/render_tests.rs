use super::render::*;
use crate::render::Snapshot;

// Plan-name/cap, money, compact, rel_time, and ISO cases are covered by the
// shared conformance vectors in core (conformance.json) — only presentation
// (bars, window lines, tables, templates) is asserted here.

#[test]
fn bar_boundaries() {
    // bar() embeds a colored % label; assert fill/empty chars
    let fill = |used: f64, cap: f64, w: usize| {
        let b = bar(used, cap, w);
        b.chars().filter(|c| *c == '━').count()
    };
    let empty = |used: f64, cap: f64, w: usize| {
        let b = bar(used, cap, w);
        b.chars().filter(|c| *c == '╱').count()
    };
    assert_eq!(fill(0.0, 10.0, 20), 0);
    assert_eq!(empty(0.0, 10.0, 20), 20);
    assert_eq!(fill(10.0, 10.0, 20), 20);
    assert_eq!(fill(0.0, 0.0, 20), 0); // no divide by zero
    assert_eq!(fill(50.0, 10.0, 20), 20); // clamp over-usage
    assert_eq!(fill(5.0, 10.0, 20), 10); // half fill rounds to 10
    assert_eq!(empty(5.0, 10.0, 20), 10);
    assert_eq!(fill(5.0, 10.0, 5), 3); // rounds to 3 of 5
    assert_eq!(empty(5.0, 10.0, 5), 2);
    assert!(bar(7.5, 10.0, 20).contains("75.0%"));
    assert!(bar(95.0, 10.0, 20).contains("100.0%")); // clamps at cap
}

#[test]
fn window_line_includes_elapsed_and_flag() {
    use crate::api::Window;
    // Plausible epoch seconds: a fixture in 1970 would itself be a sentinel.
    let now = 1_790_000_000u64;
    let w = Window {
        used: 5.0,
        cap: 10.0,
        exceeded: false,
        reset_at: Some((now as f64 + 2.5 * 3600.0) * 1000.0),
    };
    let line = window_line("5-hour", &w, now, 20, Some(5 * 3600), false);
    assert!(line.contains("50.0%"));
    assert!(line.contains("$5.00 / $10.00"));
    assert!(line.contains("resets in"));

    let w_exceeded = Window {
        used: 15.0,
        cap: 10.0,
        exceeded: true,
        reset_at: None,
    };
    let line = window_line("Weekly", &w_exceeded, now, 20, Some(7 * 86400), false);
    assert!(line.contains("LIMIT EXCEEDED"));

    // no duration → no elapsed suffix
    let line = window_line("Monthly", &w, now, 20, None, false);
    assert!(!line.contains("elapsed"));
}

#[test]
fn pace_warns_only_after_10pct_elapsed() {
    use crate::api::Window;
    // Plausible epoch seconds: a fixture in 1970 would itself be a sentinel.
    let now = 1_790_000_000u64;
    let d = 5 * 3600;

    // 5% elapsed, spend rate would hit cap → suppressed (too early).
    let start5 = now - d / 20;
    let w_early = Window {
        used: 5.0,
        cap: 10.0,
        exceeded: false,
        reset_at: Some((start5 + d) as f64 * 1000.0),
    };
    let line = window_line("5-hour", &w_early, now, 20, Some(d), false);
    assert!(
        !line.contains("on pace"),
        "must not warn at 5% elapsed: {line}"
    );

    // 10% elapsed, same spend rate → pace warning shown.
    let start10 = now - d / 10;
    let w_at = Window {
        used: 5.0,
        cap: 10.0,
        exceeded: false,
        reset_at: Some((start10 + d) as f64 * 1000.0),
    };
    let line = window_line("5-hour", &w_at, now, 20, Some(d), false);
    assert!(
        line.contains("on pace to hit cap in 30m"),
        "ETA must render the duration, not an absolute reset: {line}"
    );
    // importance order: pace before elapsed, so width-clipped watch frames
    // keep the warning and drop the informational elapsed share
    assert!(
        line.find("on pace").unwrap() < line.find("window 10.0%").unwrap(),
        "pace must precede elapsed: {line}"
    );
}

#[test]
fn plans_table_marks_current_by_exact_name() {
    let out = plans_table("individual-goat", false);
    assert!(out.contains("*GOAT"));
    assert!(
        !out.contains("*Go "),
        "substring 'go' must not mark Go: {out}"
    );
    assert!(
        !out.contains('\x1b'),
        "colors=false must emit no ANSI: {out:?}"
    );
    let out = plans_table("unknown-plan", false);
    assert!(!out.contains('*'), "no current plan → no mark: {out}");
    // colors=true bolds the current row
    let out = plans_table("individual-goat", true);
    assert!(out.contains("\x1b[1m*GOAT"));
}

#[test]
fn plans_json_marks_current() {
    let out = plans_json("individual-goat");
    assert!(out.starts_with('[') && out.ends_with(']'));
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    let arr = v.as_array().unwrap();
    let goat = arr.iter().find(|p| p["name"] == "GOAT").unwrap();
    assert_eq!(goat["price"], "$10");
    assert_eq!(goat["creditsMonthly"], "$70");
    assert_eq!(goat["fiveHour"], "$14");
    assert_eq!(goat["weekly"], "$35");
    assert_eq!(goat["current"], true);
    let go = arr.iter().find(|p| p["name"] == "Go").unwrap();
    assert_eq!(go["price"], "$1");
    assert_eq!(go["current"], false);
}

#[test]
fn render_json_is_valid_and_complete() {
    let s = snapshot_fixture();
    let out = render_json(&s);
    assert!(out.starts_with('{') && out.ends_with('}'));
    assert!(out.contains("\"plan\":\"GOAT\""));
    assert!(out.contains("\"fiveHour\":{"));
    assert!(out.contains("\"error\":null"));
    // parse round-trip
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["plan"], "GOAT");
    assert_eq!(v["monthlyCap"], 70.0);
}

#[test]
fn render_json_carries_the_period_bounds() {
    use cmduse_core::dates::parse_iso_utc;
    let s = snapshot_fixture();
    let v: serde_json::Value = serde_json::from_str(&render_json(&s)).unwrap();
    // The monthly window needs both ends: the date-only `periodEnd` cannot give
    // a resets countdown or an elapsed share.
    assert_eq!(
        v["periodStartAt"].as_f64(),
        parse_iso_utc("2026-08-27T12:23:00.000Z")
    );
    assert_eq!(
        v["periodEndAt"].as_f64(),
        parse_iso_utc("2026-09-27T12:23:00.000Z")
    );
    assert_eq!(v["periodEnd"], "2026-09-27");
    // The family names: `source` says where the figures came from, and
    // `periodStart` is the start instant under the name the other two binaries
    // use (they carry it beside `periodStartAt`).
    assert_eq!(v["source"], "api");
    assert_eq!(v["periodStart"], v["periodStartAt"]);
}

#[test]
fn plain_render_contains_sections() {
    let s = snapshot_fixture();
    let out = render_plain(&s);
    assert!(out.contains("Command Code Usage"));
    assert!(out.contains("GOAT"));
    assert!(out.contains("Credits:"));
    assert!(out.contains("5-hour:"));
    assert!(out.contains("Weekly:"));
    assert!(out.contains("Monthly:"));
    assert!(out.contains("Period:"));
    // parity with the colored dashboard: monthly quota, period end, and
    // elapsed share of each window
    assert!(out.contains("/ $70.00 monthly"));
    assert!(out.contains("Period ends "));
    assert!(out.contains("window ") && out.contains("% elapsed"));
}

#[test]
fn ansi_render_contains_sections_and_quota() {
    let s = snapshot_fixture();
    let out = render(&s, 20);
    assert!(out.contains("Command Code Usage"));
    assert!(out.contains("GOAT"));
    assert!(out.contains("$61.44 / $70.00 monthly"));
    assert!(out.contains("Usage windows"));
    assert!(out.contains("Monthly"));
    assert!(out.contains("This billing period"));
    assert!(out.contains("Requests"));
    // error rendering
    let mut err_s = snapshot_fixture();
    err_s.err = Some("boom".into());
    let out = render(&err_s, 20);
    assert!(out.contains("error:"));
    assert!(out.contains("boom"));
}

#[test]
fn render_free_plan_no_monthly_cap() {
    let mut s = snapshot_fixture();
    s.sub.plan_id = "free".into();
    let out = render(&s, 20);
    assert!(!out.contains("/ $70.00"));
    assert!(out.contains("$61.44 monthly")); // remaining shown, no quota
    let out_plain = render_plain(&s);
    assert!(out_plain.contains("$61.44 monthly"));
}

/// The period line carries the one period-wide share the dashboard has: this
/// period's cost against the plan's monthly credit pool. It is computed here,
/// so it keeps one decimal, and it is absent on a plan with no published cap.
#[test]
fn period_line_carries_the_share_of_monthly_credits() {
    let s = snapshot_fixture();
    let cap = plan_monthly_cap(&s.sub.plan_id).expect("GOAT publishes a monthly cap");
    let share = cmduse_core::pct(s.summary.total_cost.unwrap_or(0.0), cap);
    // Colour sits between the figure and its label on the coloured frame, so
    // the contiguous sentence is asserted on plain and the parts on both.
    let coloured = render(&s, 20);
    assert!(coloured.contains(&share), "{coloured}");
    assert!(coloured.contains("of credits"), "{coloured}");
    let plain = render_plain(&s);
    assert!(plain.contains(&format!("{share} of credits")), "{plain}");
    assert!(!plain.contains('\x1b'), "plain must carry no SGR: {plain}");

    let mut free = snapshot_fixture();
    free.sub.plan_id = "free".into();
    assert!(
        !render(&free, 20).contains("of credits"),
        "no cap, no share"
    );
    assert!(
        !render_plain(&free).contains("of credits"),
        "no cap, no share"
    );
}

#[test]
fn plain_window_line_has_elapsed_and_pace() {
    // 10% elapsed, spend rate on track to hit cap before reset — same shape
    // the colored window_line test pins, so the two renderers agree. Plausible
    // epoch seconds: a fixture in 1970 would itself be a sentinel.
    let now = 1_790_000_000u64;
    let w = crate::api::Window {
        used: 5.0,
        cap: 10.0,
        exceeded: false,
        reset_at: Some((now + 16_200) as f64 * 1000.0), // 10% of 5h elapsed
    };
    let line = crate::render::plain_window_line("5-hour", &w, now, Some(18_000), false);
    assert!(line.contains("window 10.0% elapsed"), "{line}");
    assert!(line.contains("on pace to hit cap in"), "{line}");
    // importance order: pace (actionable) before elapsed (informational), so a
    // width-clipped watch frame drops elapsed first
    assert!(
        line.find("on pace").unwrap() < line.find("window 10.0%").unwrap(),
        "{line}"
    );
    assert!(
        !line.contains("\x1b"),
        "plain output must carry no SGR: {line}"
    );
}

#[test]
fn plain_window_line_flags_exceeded() {
    let now = 1_790_000_000;
    let w = crate::api::Window {
        used: 15.0,
        cap: 10.0,
        exceeded: true,
        reset_at: Some((now + 16_200) as f64 * 1000.0), // 10% of 5h elapsed
    };
    let line = crate::render::plain_window_line("Weekly", &w, now, None, false);
    assert!(line.contains("LIMIT EXCEEDED"), "{line}");
    assert!(
        !line.contains("elapsed"),
        "no duration → no elapsed: {line}"
    );
}

#[test]
fn monthly_pro_rata_shows_by_now_and_others_do_not() {
    // 50% elapsed, cap $10 → $5 consumed by now. Monthly carries it; the
    // rolling windows' caps are throttles, so a pro-rata figure there would
    // read as a spend target. Plausible epoch seconds: a fixture in 1970 would
    // itself be a sentinel.
    let now = 1_790_000_000u64;
    let w = crate::api::Window {
        used: 2.0,
        cap: 10.0,
        exceeded: false,
        reset_at: Some((now + 16_200) as f64 * 1000.0), // 10% of 5h elapsed // 10% elapsed
    };
    let monthly = window_line("Monthly", &w, now, 20, Some(18_000), true);
    assert!(monthly.contains("$1.00 by now"), "{monthly}");
    let five_hour = window_line("5-hour", &w, now, 20, Some(18_000), false);
    assert!(!five_hour.contains("by now"), "{five_hour}");
    // no duration → no elapsed, so nothing to pro-rate
    let no_dur = window_line("Monthly", &w, now, 20, None, true);
    assert!(!no_dur.contains("by now"), "{no_dur}");
    let plain = crate::render::plain_window_line("Monthly", &w, now, Some(18_000), true);
    assert!(plain.contains("$1.00 by now"), "{plain}");
    assert!(!plain.contains('\x1b'), "{plain}");
}

fn snapshot_fixture() -> Snapshot {
    Snapshot {
        sub: crate::api::SubData {
            status: "active".into(),
            plan_id: "individual-goat".into(),
            current_period_start: Some("2026-08-27T12:23:00.000Z".into()),
            current_period_end: Some("2026-09-27T12:23:00.000Z".into()),
        },
        credits: crate::api::CreditsResp {
            credits: crate::api::Credits {
                monthly_credits: 61.44,
                purchased_credits: 0.0,
                free_credits: 0.0,
            },
            window_limits: crate::api::WindowLimits {
                five_hour: Some(crate::api::Window {
                    used: 2.79,
                    cap: 14.0,
                    exceeded: false,
                    reset_at: Some(1_789_368_000_000.0),
                }),
                weekly: Some(crate::api::Window {
                    used: 2.79,
                    cap: 35.0,
                    exceeded: false,
                    reset_at: Some(1_789_912_000_000.0),
                }),
            },
        },
        summary: crate::api::UsageSummary {
            total_count: Some(733),
            total_cost: Some(9.25),
            success_rate: Some(100.0),
            total_tokens_in: Some(64_096_255),
            total_tokens_out: Some(236_706),
        },
        now: 1_789_368_000_000 / 1000,
        err: None,
        models: None,
        model_rows: vec![],
    }
}

#[test]
fn per_model_panel_rides_both_dashboards() {
    // Parity with ocuse: its frame carries a per-model block, so cmduse's must too.
    // The panel is pre-rendered by the model table, and absence stays absence.
    let mut s = snapshot_fixture();
    assert!(!render(&s, 20).contains("By model"));
    assert!(!render_plain(&s).contains("By model"));
    s.models = Some("\nBy model\n Model   Reqs\n deepseek/x  3\n".to_string());
    assert!(render(&s, 20).contains("deepseek/x"));
    assert!(render_plain(&s).contains("deepseek/x"));
}

#[test]
fn statusline_json_uses_the_family_window_names() {
    // The pool is exhausted (nothing left), so the whole cap counts as spent —
    // the same arithmetic the dashboard prints as `$70.00 / $70.00`.
    let v = crate::statusline_json(
        "GOAT",
        Some(70.0),
        0.0,
        (1.0, Some(14.0)),
        (2.0, Some(35.0)),
        None,
    );
    assert_eq!(v["monthSpent"], 70.0);
    assert_eq!(v["monthCap"], 70.0);
    assert_eq!(v["fiveHourSpent"], 1.0);
    assert_eq!(v["weeklyCap"], 35.0);
    // A partly used pool reports the difference, and never a negative spend.
    let no_windows =
        |rem: f64| crate::statusline_json("GOAT", Some(70.0), rem, (0.0, None), (0.0, None), None);
    assert_eq!(no_windows(30.0)["monthSpent"], 40.0);
    assert_eq!(no_windows(90.0)["monthSpent"], 0.0);
    // A cap the source does not publish is null, never zero — including the
    // month, whose spent figure is derived from it, and both rolling windows.
    let uncapped = crate::statusline_json("GOAT", None, 30.0, (0.0, None), (0.0, None), None);
    assert_eq!(uncapped["monthCap"], serde_json::Value::Null);
    assert_eq!(uncapped["monthSpent"], serde_json::Value::Null);
    assert_eq!(uncapped["fiveHourCap"], serde_json::Value::Null);
    assert_eq!(uncapped["weeklyCap"], serde_json::Value::Null);
    // The older names keep their old values, as aliases.
    let v = crate::statusline_json(
        "GOAT",
        Some(70.0),
        30.0,
        (1.0, Some(14.0)),
        (2.0, Some(35.0)),
        None,
    );
    assert_eq!(v["monthlyRemaining"], 30.0);
    assert_eq!(v["fiveHourUsed"], 1.0);
    assert_eq!(v["weeklyUsed"], 2.0);
    // `monthlyCap` was drift, not an alias: the six-key meter set already has
    // `monthCap`, and the `-1 --json` dashboard keeps its own `monthlyCap`.
    assert!(v.get("monthlyCap").is_none());
}

#[test]
fn cmduse_statusline_json_carries_the_shared_keys() {
    let v = crate::statusline_json(
        "GOAT",
        Some(70.0),
        30.0,
        (1.0, Some(14.0)),
        (2.0, Some(35.0)),
        Some(1_796_447_625_000.0),
    );
    crate::report_render::assert_statusline_keys(&v);
    assert_eq!(v["source"], "api");
    assert_eq!(v["period"], "billing month");
    assert_eq!(v["periodEnd"], 1_796_447_625_000.0);
    assert_eq!(v["model"], serde_json::Value::Null);
}

#[test]
fn statusline_meter_keys_are_oduse_extras_not_shared() {
    // meterSource/snapshotError name a server meter only OpenDesign has. They
    // belong in EXTRA, so cmduse/ocuse/arkuse are not forced to emit concepts
    // their sources cannot produce; the shared key assertion stays honest.
    assert!(!crate::report_render::STATUSLINE_KEYS.contains(&"meterSource"));
    assert!(!crate::report_render::STATUSLINE_KEYS.contains(&"snapshotError"));
    assert!(crate::report_render::STATUSLINE_EXTRA_KEYS.contains(&"meterSource"));
    assert!(crate::report_render::STATUSLINE_EXTRA_KEYS.contains(&"snapshotError"));
}

#[test]
fn statusline_templates() {
    use crate::report_render::{render_statusline, StatusData};
    let h5 = Some((2.79, 14.0));
    let wk = Some((3.61, 35.0));
    let d = |tpl_colors: bool, ascii: bool| StatusData {
        plan: "GOAT",
        monthly_remaining: 59.3,
        monthly_cap: 70.0,
        five_hour: &h5,
        weekly: &wk,
        five_hour_eta: None,
        weekly_eta: None,
        bar_width: 10,
        colors: tpl_colors,
        ascii,
    };

    // full template
    let d0 = d(true, false);
    let out = render_statusline("{plan} {credits}/{cap} · 5h {5h_bar} · wk {wk_bar}", &d0);
    assert!(out.contains("\x1b["));
    let plain = d(false, false);
    let out = render_statusline("{plan} {credits}/{cap} · 5h {5h_bar} · wk {wk_bar}", &plain);
    assert!(out.contains("GOAT"));
    assert!(out.contains("$59.30/$70.00"));
    assert!(out.contains("5h"));
    assert!(out.contains("wk"));
    assert!(!out.contains('\x1b'));

    // minimal: plan only
    let out = render_statusline("{plan}", &d0);
    assert_eq!(out, "GOAT");

    // pct placeholders
    let out = render_statusline("{5h_pct}|{wk_pct}", &d0);
    assert_eq!(out, "19.9%|10.3%");

    // used/cap
    let out = render_statusline("{5h_used} of {5h_cap}", &d0);
    assert_eq!(out, "$2.79 of $14.00");

    // credits_bar shows used % of monthly cap
    let out = render_statusline("{credits_bar}", &d0);
    assert!(out.contains("15.3%"));

    // unknown placeholders dropped
    let out = render_statusline("{plan} {bogus} end", &d0);
    assert_eq!(out, "GOAT  end");

    // unclosed brace passes through verbatim
    let out = render_statusline("{plan} {oops", &d0);
    assert_eq!(out, "GOAT {oops");

    // ascii bars
    let d1 = d(false, true);
    let out = render_statusline("{5h_bar}", &d1);
    assert!(out.contains('#'));
    assert!(out.contains('-'));
    assert!(!out.contains('━'));

    // colors stripped when colors=false
    let d2 = d(false, false);
    let out = render_statusline("{credits}", &d2);
    assert!(!out.contains('\x1b'));
    assert_eq!(out, "$59.30");

    // multi-line templates allowed
    let out = render_statusline("{plan}\n{credits_bar}", &d0);
    assert!(out.contains('\n'));

    // eta placeholders render when set, empty otherwise
    assert_eq!(render_statusline("{5h_eta}", &d0), "");
    let deta = StatusData {
        plan: "GOAT",
        monthly_remaining: 1.0,
        monthly_cap: 70.0,
        five_hour: &h5,
        weekly: &wk,
        five_hour_eta: Some("on pace to hit cap in 1h 2m".into()),
        weekly_eta: None,
        bar_width: 10,
        colors: false,
        ascii: false,
    };
    assert_eq!(
        render_statusline("{5h_eta}|{wk_eta}", &deta),
        "on pace to hit cap in 1h 2m|"
    );

    // zero-cap plan: bars show 0%, no divide-by-zero
    let h5z: Option<(f64, f64)> = None;
    let dz = StatusData {
        plan: "Free",
        monthly_remaining: 0.0,
        monthly_cap: 0.0,
        five_hour: &h5z,
        weekly: &h5z,
        five_hour_eta: None,
        weekly_eta: None,
        bar_width: 10,
        colors: true,
        ascii: false,
    };
    let out = render_statusline("{plan} {5h_pct} {wk_pct} {credits_bar}", &dz);
    assert!(out.contains("0%"));
}

#[test]
fn sparkline_small_deltas_visible() {
    // tiny recent delta next to a big old spike must not render as zero bar
    let out = sparkline(&[0.5, 0.0, 0.02]);
    assert_ne!(out.chars().last(), Some('▁'));
    // zero deltas still render as zero bar
    let out = sparkline(&[0.5, 0.0, 0.0]);
    assert_eq!(out.chars().last(), Some('▁'));
}

#[test]
fn sparkline_shapes() {
    // flat → all lowest bar
    assert_eq!(sparkline(&[1.0, 1.0, 1.0]), "███"); // flat values scale to full-height max
                                                    // rising trend
    assert_eq!(sparkline(&[0.0, 5.0, 10.0]), "▁▅█"); // 0/10→▁, 5/10→mid, 10/10→full
                                                     // fewer than 2 points → empty
    assert_eq!(sparkline(&[]), "");
    assert_eq!(sparkline(&[5.0]), "");
    // all zeros → all low bars, no NaN panic
    assert_eq!(sparkline(&[0.0, 0.0]), "▁▁");
}

#[test]
fn update_box_borders_align_and_wraps() {
    let b = crate::render::update_box("update available 0.6.7 → 0.6.8", None, false);
    let lines: Vec<&str> = b.lines().collect();
    assert_eq!(lines.len(), 3);
    let w = lines[0].chars().count();
    assert!(lines.iter().all(|l| l.chars().count() == w), "{b}");
    assert!(b.contains("update available"), "{b}");
    assert!(b.starts_with('╭') && b.trim_end().ends_with('╯'), "{b}");

    // narrow terminal wraps the body inside the box
    let narrow = crate::render::update_box("aaa bbb ccc ddd eee fff", Some(16), false);
    assert!(narrow.lines().count() > 3, "{narrow}");
    let nw = narrow.lines().next().unwrap().chars().count();
    assert!(narrow.lines().all(|l| l.chars().count() == nw), "{narrow}");

    // ANSI colouring keeps the same number of lines/borders
    let colored = crate::render::update_box("update available", None, true);
    assert_eq!(colored.lines().count(), 3, "{colored}");
    assert!(colored.contains("\x1b[33m") && colored.contains("update available"));
}

#[test]
fn report_json_envelopes_are_the_shared_contract() {
    // Parity is enforced, not eyeballed: the four binaries emit one envelope per
    // report, and each asserts its own emitter against the core constants.
    use crate::report_render::{hourly_table, model_table, project_table, table, Fmt};
    use crate::report_render::{
        REPORT_DAILY_KEYS, REPORT_HOURLY_KEYS, REPORT_MODEL_KEYS, REPORT_SESSION_KEYS,
    };
    use crate::reports::{ByDay, ByModel, ByProject, Totals};

    let keys = |body: String| -> Vec<String> {
        let v: serde_json::Value = serde_json::from_str(&body).unwrap();
        v.as_object().unwrap().keys().cloned().collect()
    };

    let empty_day = ByDay::new();
    let empty_model = ByModel::new();
    let empty_project = ByProject::new();
    let total = Totals::default();

    assert_eq!(
        keys(table(
            "local",
            "",
            &empty_day,
            &total,
            None,
            usize::MAX,
            Fmt::Json,
            false
        )),
        REPORT_DAILY_KEYS.to_vec()
    );
    assert_eq!(
        keys(hourly_table(&[], Fmt::Json, "local", false, usize::MAX)),
        REPORT_HOURLY_KEYS.to_vec()
    );
    assert_eq!(
        keys(model_table(
            &empty_model,
            Fmt::Json,
            false,
            None,
            usize::MAX
        )),
        REPORT_MODEL_KEYS.to_vec()
    );
    assert_eq!(
        keys(project_table(&empty_project, Fmt::Json, false, usize::MAX)),
        REPORT_SESSION_KEYS.to_vec()
    );
}

// --- Dashboard UX: the compact default ------------------------------------

fn dashboard_fixture() -> Snapshot {
    let mut s = snapshot_fixture();
    s.model_rows = vec![
        ModelRow {
            id: "deepseek-v4.1-flash".into(),
            requests: 120,
            tokens: 3_200_000,
            spend: 81.22,
        },
        ModelRow {
            id: "glm-5.3".into(),
            requests: 3,
            tokens: 36_000,
            spend: 0.36,
        },
    ];
    s
}

#[test]
fn the_account_total_leads_and_is_the_only_headline_figure() {
    let text = render_dashboard(&dashboard_fixture(), false, 20);
    let lines: Vec<&str> = text.lines().collect();
    assert!(lines[0].starts_with("Command Code · "), "{text}");
    // The month is the headline: its share, cap, used dollars and reset, then
    // the source word.
    assert!(
        lines[1].starts_with("12.2% of $70.00 used · $8.56"),
        "{text}"
    );
    assert!(lines[1].contains("resets in"), "{text}");
    assert!(lines[1].ends_with("· server"), "{text}");
    assert_eq!(
        text.matches("monthly credits used").count(),
        0,
        "one figure, one name: {text}"
    );
    assert_eq!(text.matches("$8.56").count(), 1, "the month once: {text}");
    for gone in ["of limit (", "console", "TOP 3", "on pace"] {
        assert!(!text.contains(gone), "{gone} in {text}");
    }
}

/// The headline's source word is the account API's, not `local`: the credits it
/// divides come from that API, and the footnote names the same source. The word
/// is derived from the row's `PctSource`, so the two cannot disagree.
#[test]
fn the_headline_source_word_names_the_account_api() {
    use crate::frame::PctSource;
    let s = dashboard_fixture();
    let frame = dashboard_frame(&s, Some(80), false);
    let monthly = &frame.windows[0];
    assert_eq!(monthly.pct_source, PctSource::Server);
    let text = render_dashboard_at(&s, false, Some(80), 20);
    let headline = text.lines().nth(1).expect("the headline");
    assert!(
        headline.ends_with(&format!("· {}", monthly.pct_source.word())),
        "{headline}"
    );
    // The figure prints at the one decimal the adapter rounded it to, never the
    // raw quotient (12.228571428571428).
    assert!(headline.contains("12.2% of $70.00 used"), "{headline}");
    assert!(!headline.contains("12.228"), "{headline}");
    // The footnote that names the API and the headline's word agree.
    assert!(
        text.contains("credit figures from the Command Code account API"),
        "{text}"
    );
}

/// A summary cell is a whole phrase: at a narrow width an optional cell is
/// dropped instead of being wrapped mid-phrase by the frame.
#[test]
fn the_summary_drops_whole_cells_at_a_narrow_width() {
    let s = dashboard_fixture();
    let wide = render_dashboard_at(&s, false, Some(120), 20);
    let row = wide
        .lines()
        .find(|l| l.contains("requests"))
        .expect("a summary row");
    // One separator between cells and one around the slash: no glued
    // `in/236.7K`, no doubled space anywhere in the row.
    assert_eq!(
        row, "733 requests · 64.1M in / 236.7K out tokens · 100% success",
        "{wide}"
    );
    assert!(!row.contains("  "), "{row}");
    let narrow = render_dashboard_at(&s, false, Some(40), 20);
    assert!(narrow.contains("733 requests · 100% success"), "{narrow}");
    assert!(!narrow.contains("out tokens"), "{narrow}");
}

#[test]
fn local_model_rows_sit_under_a_column_that_names_them() {
    let text = render_dashboard(&dashboard_fixture(), false, 20);
    assert!(text.contains("By model (local sessions)"), "{text}");
    let row = text
        .lines()
        .find(|l| l.trim_start().starts_with("deepseek"))
        .unwrap();
    let cells: Vec<&str> = row.split_whitespace().collect();
    assert_eq!(
        cells,
        ["deepseek-v4.1-flash", "120", "3.2M", "$81.22"],
        "{row}"
    );
    // The panel's own total, over every row.
    let total = text.lines().find(|l| l.contains("TOTAL")).expect("a total");
    let cells: Vec<&str> = total.split_whitespace().collect();
    assert_eq!(cells, ["TOTAL", "123", "3.2M", "$81.58"], "{total}");
}

#[test]
fn no_explanatory_footnote_in_the_default_dashboard() {
    let text = render_dashboard(&dashboard_fixture(), false, 20);
    for gone in [
        "per-model rows are local sessions",
        "no per-model dimension",
        "no local model spend",
        "5H/WK columns",
        "ZEN is",
    ] {
        assert!(!text.contains(gone), "footnote: {gone} in {text}");
    }
}

#[test]
fn no_local_rows_print_no_table_and_no_footnote() {
    let mut s = dashboard_fixture();
    // A cent-rounded row is not data; a $0.00 row beside the account total
    // would read as money vanishing.
    s.model_rows = vec![ModelRow {
        id: "glm-5.3".into(),
        requests: 1,
        tokens: 400,
        spend: 0.004,
    }];
    let text = render_dashboard(&s, false, 20);
    assert!(!text.contains("By model"), "{text}");
    assert!(!text.contains("glm-5.3"), "{text}");
}

#[test]
fn the_default_dashboard_shows_five_hour_weekly_and_monthly_windows() {
    let text = render_dashboard(&dashboard_fixture(), false, 20);
    let windows = text
        .lines()
        .find(|line| line.starts_with("5h ") && line.contains(" · wk "))
        .expect("one compact windows line");
    for label in ["5h ", " · wk "] {
        assert!(windows.contains(label), "{label} missing from {windows}");
    }
    assert_eq!(windows.matches("(reset").count(), 2, "{windows}");
    assert!(windows.contains("5h 19.9%"), "{windows}");
    assert!(windows.contains("wk 8%"), "{windows}");
    // The 5-hour window already hit its reset; the weekly has its own boundary
    // from the account API. The month is the headline, not a third cell.
    assert!(windows.contains("5h 19.9% (reset now)"), "{windows}");
    assert!(windows.contains("wk 8% (reset 6d 7h)"), "{windows}");
    assert!(!windows.contains("mo "), "month repeated: {windows}");
}

#[test]
fn the_month_is_rendered_once_with_its_reset() {
    let text = render_dashboard(&dashboard_fixture(), false, 20);
    let month = text
        .lines()
        .find(|line| line.starts_with("12.2% of $70.00"))
        .expect("the month headline");
    assert!(month.contains("resets in 13d 5h"), "{month}");
    assert_eq!(text.matches("12.2%").count(), 1, "one month share: {text}");
    assert_eq!(text.matches("13d 5h").count(), 1, "one month reset: {text}");
    assert_eq!(
        text.lines().filter(|l| l.contains("mo ")).count(),
        0,
        "{text}"
    );
}

#[test]
fn no_legend_or_footnote_prints_without_a_warning() {
    let mut s = dashboard_fixture();
    s.summary.total_cost = Some(s.model_rows.iter().map(|r| r.spend).sum());
    let text = render_dashboard(&s, false, 20);
    for gone in [
        "Usage windows",
        "TOP 3",
        "5H/WK",
        "by now",
        "per-model rows are local sessions",
    ] {
        assert!(!text.contains(gone), "{gone} printed: {text}");
    }
}

#[test]
fn the_local_panel_never_sits_beside_the_account_figures() {
    // The panel is a local subset: the account's own total is not repeated next
    // to it, and no gap is framed as a second reading of the same money.
    let text = render_dashboard(&dashboard_fixture(), false, 20);
    assert!(text.contains("By model (local sessions)"), "{text}");
    assert!(
        text.contains("model rows are this machine's session logs"),
        "{text}"
    );
    for gone in [
        "outside this store",
        "above the account total",
        "$9.25",
        "allowance changed",
        "limit changed mid-period",
    ] {
        assert!(!text.contains(gone), "{gone} in {text}");
    }
}

#[test]
fn a_long_model_id_is_kept_whole_without_a_width_and_ellipsised_with_one() {
    let mut s = dashboard_fixture();
    let id = format!("{}-flash", "x".repeat(90));
    s.model_rows[0].id = id.clone();
    // No width known: the table never cuts a row.
    let text = render_dashboard_at(&s, false, None, 20);
    assert!(text.contains(&id), "{text}");
    // A narrow frame shrinks the name column (ellipsis) before any figure.
    let narrow = render_dashboard_at(&s, false, Some(30), 20);
    assert!(narrow.contains("$81.22"), "the figure survives: {narrow}");
    assert!(!narrow.contains(&id), "the name is ellipsised: {narrow}");
    assert!(narrow.contains('…'), "{narrow}");
}

#[test]
fn reset_countdown_refuses_a_sentinel() {
    let now = 1_796_385_000_000i64;
    // `resetAt: 0` is the billing API's "no instant reported", not the epoch.
    assert_eq!(reset_countdown(Some(0), now), None);
    assert_eq!(reset_countdown(Some(-1), now), None);
    assert_eq!(reset_countdown(Some(1_000), now), None);
    // A real future instant counts down; a passed one reads `now` (a true
    // reading), and a sub-minute one keeps the duration form.
    assert_eq!(
        reset_countdown(Some(now + 2 * 3600 * 1000), now).as_deref(),
        Some("2h 0m")
    );
    assert_eq!(
        reset_countdown(Some(now + 30_000), now).as_deref(),
        Some("<1m")
    );
    assert_eq!(reset_countdown(Some(now), now).as_deref(), Some("now"));
    // Absence is absence.
    assert_eq!(reset_countdown(None, now), None);
}

#[test]
fn a_sentinel_window_prints_no_countdown_on_the_frame() {
    let mut s = dashboard_fixture();
    let h5 = s.credits.window_limits.five_hour.as_mut().unwrap();
    h5.reset_at = Some(0.0);
    let text = render_dashboard(&s, false, 20);
    let windows = text
        .lines()
        .find(|line| line.starts_with("5h "))
        .expect("the windows line");
    assert!(windows.contains("5h 19.9%"), "{windows}");
    assert!(
        !windows.contains("5h 19.9% (reset"),
        "a reported-zero sentinel must not claim a reset: {windows}"
    );
    // The weekly still carries its own real countdown, so exactly one parenthetical.
    assert_eq!(windows.matches("(reset").count(), 1, "{windows}");
    assert!(windows.contains("wk 8% (reset 6d 7h)"), "{windows}");
}

#[test]
fn a_null_reset_window_prints_no_countdown_on_the_frame() {
    let mut s = dashboard_fixture();
    s.credits.window_limits.five_hour.as_mut().unwrap().reset_at = None;
    let text = render_dashboard(&s, false, 20);
    let windows = text.lines().find(|line| line.starts_with("5h ")).unwrap();
    assert!(windows.contains("5h 19.9%"), "{windows}");
    assert_eq!(windows.matches("(reset").count(), 1, "{windows}");
}

#[test]
fn the_json_carries_null_not_zero_for_an_unreported_reset() {
    let mut s = dashboard_fixture();
    s.credits.window_limits.five_hour.as_mut().unwrap().reset_at = Some(0.0);
    let v: serde_json::Value = serde_json::from_str(&render_json(&s)).expect("json parses");
    assert_eq!(v["fiveHour"]["resetAt"], serde_json::Value::Null);
    // A real instant is unchanged, in the same units as before.
    assert_eq!(v["weekly"]["resetAt"], 1_789_912_000_000.0);
}

#[test]
fn a_window_with_no_instant_derives_no_elapsed_share_or_pace() {
    // No reported reset means the window cannot say how far through it is, so
    // neither an elapsed share nor a pace ETA may be invented from nothing.
    let now = 1_790_000_000u64;
    let w = crate::api::Window {
        used: 5.0,
        cap: 10.0,
        exceeded: false,
        reset_at: None,
    };
    let coloured = window_line("5-hour", &w, now, 20, Some(18_000), false);
    for gone in ["resets in", "elapsed", "on pace", "by now"] {
        assert!(!coloured.contains(gone), "{gone} in {coloured}");
    }
    let plain = crate::render::plain_window_line("5-hour", &w, now, Some(18_000), true);
    for gone in ["resets in", "elapsed", "on pace", "by now"] {
        assert!(!plain.contains(gone), "{gone} in {plain}");
    }
    // The same window with the sentinel behaves identically.
    let sentinel = crate::api::Window {
        reset_at: Some(0.0),
        ..w
    };
    let coloured = window_line("5-hour", &sentinel, now, 20, Some(18_000), false);
    for gone in ["resets in", "elapsed", "on pace", "by now"] {
        assert!(!coloured.contains(gone), "{gone} in {coloured}");
    }
}

#[test]
fn verbose_renders_yesterday_output_byte_for_byte() {
    let mut s = snapshot_fixture();
    s.models = Some("\nBy model\n Model   Reqs\n deepseek/x  3\n".to_string());
    let full = render_plain_verbose(&s);
    assert_eq!(full, GOLDEN_VERBOSE, "the plain legacy layout moved");
}

// The full plain dashboard pinned exactly, down to the blank `By model` lead
// and the window lines' order. Only the fixture's deterministic values appear.
const GOLDEN_VERBOSE: &str = r#"Command Code Usage · GOAT · active
Period ends 2026-09-27
Credits: $61.44 / $70.00 monthly, $0.00 purchased, $0.00 free
Monthly: 12.2% ($8.56 / $70.00) · resets in 13d 5h · window 57.3% elapsed · $40.11 by now
5-hour: 19.9% ($2.79 / $14.00) · resets in resetting… · window 100.0% elapsed
Weekly: 8.0% ($2.79 / $35.00) · resets in 6d 7h · window 10.1% elapsed
Period: 733 requests, $9.25, 64.1M in/236.7K out tokens · 13.2% of credits

By model
 Model   Reqs
 deepseek/x  3
"#;
