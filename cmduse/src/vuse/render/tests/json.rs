// The machine surfaces: the shared JSON contract, the null rules, the colour
// flag. The money derivation is asserted in `tests/money.rs`.
use super::fixtures::{meter, report, view};
use crate::vuse::render::*;
use crate::vuse::status::{Source, Unavailable};
use cmduse_core::vuse;

/// Rule 3: an unreported cache write produces no zero anywhere — not on the
/// frame, not in the JSON.
#[test]
fn an_unreported_cache_write_is_never_a_zero() {
    let source = Source::Cli(meter());
    let report = report();
    assert_eq!(report.total.cache_write, None, "the fixture's real shape");
    let frame = dashboard(&view(&source, &report));
    assert!(!frame.contains("cache write"), "{frame}");
    let json: serde_json::Value =
        serde_json::from_str(&dashboard_json(&view(&source, &report))).expect("valid json");
    assert_eq!(json["summary"]["cacheWrite"], serde_json::Value::Null);
    for model in json["models"].as_array().expect("models") {
        assert_eq!(model["cacheWrite"], serde_json::Value::Null, "{model}");
    }
}

/// Rule 5 (and the brief's JSON contract): the four short-window keys are null,
/// never `0` — this plan has no 5-hour and no weekly window.
#[test]
fn the_short_windows_are_null_never_zero() {
    let source = Source::Cli(meter());
    let report = report();
    let json: serde_json::Value =
        serde_json::from_str(&statusline_json(&view(&source, &report))).expect("valid json");
    for key in ["fiveHourSpent", "fiveHourCap", "weeklySpent", "weeklyCap"] {
        assert_eq!(json[key], serde_json::Value::Null, "{key} must be null");
        assert!(!json[key].is_number(), "{key} must not be a number");
    }
    for key in ["fiveHourUsed", "weeklyUsed"] {
        assert_eq!(json[key], serde_json::Value::Null, "{key} must be null");
    }
    assert_eq!(json["monthCap"], 45_000);
    assert!(json["monthSpent"].is_number(), "{}", json["monthSpent"]);
}

/// An unavailable meter is `null` in the JSON with the reason beside it — never
/// a `0%` a consumer would render as an empty quota.
#[test]
fn an_unavailable_meter_is_null_in_the_json() {
    let source = Source::Unavailable(Unavailable::Disabled);
    let report = report();
    let json: serde_json::Value =
        serde_json::from_str(&dashboard_json(&view(&source, &report))).expect("valid json");
    assert_eq!(json["meter"], serde_json::Value::Null);
    assert_eq!(json["meterSource"], serde_json::Value::Null);
    assert_eq!(json["credits"]["used"], serde_json::Value::Null);
    assert!(json["meterError"]
        .as_str()
        .is_some_and(|s| s.contains("--no-api")));
    // The statusline carries null too, not 0.
    let line: serde_json::Value =
        serde_json::from_str(&statusline_json(&view(&source, &report))).expect("valid json");
    assert_eq!(line["month_pct"], serde_json::Value::Null);
    assert_eq!(line["monthSpent"], serde_json::Value::Null);
}

/// Rule 7, the store lane's correction: `reasoning` is **not** inside `output` in
/// these rows, so billing adds both once at the output rate — never dropped,
/// never summed twice.
#[test]
fn reasoning_bills_once_at_the_output_rate() {
    let report = report();
    let source = Source::Cli(meter());
    let local = view(&source, &report).local();
    let kimi_rate = vuse::model("moonshotai/kimi-k3").expect("a rate");
    // deepseek: 1M input @0.30 + (100k output + 50k reasoning) @1.20
    //           + 4M cache @0.30 (the unpublished rate falls back to input)
    let expected_deepseek = 0.30 + 0.18 + 1.20;
    let expected_kimi =
        10_000.0 / 1e6 * kimi_rate.input_usd_per_m + 2_000.0 / 1e6 * kimi_rate.output_usd_per_m;
    let expected = expected_deepseek + expected_kimi;
    assert!(
        (local.usd - expected).abs() < 1e-9,
        "local {} vs expected {expected}",
        local.usd
    );
    // Counting reasoning twice would add another 50k * 1.20/1M = 0.06; dropping
    // it would lose the same.
    assert!(
        (local.usd - (expected + 0.06)).abs() > 1e-9,
        "reasoning counted twice"
    );
    assert!(
        (local.usd - (expected - 0.06)).abs() > 1e-9,
        "reasoning dropped"
    );
    assert_eq!(
        local.tokens,
        1_000_000 + 100_000 + 50_000 + 4_000_000 + 10_000 + 2_000
    );
}

/// Colour off produces no ANSI on any renderer; colour on does, so the flag is
/// live.
#[test]
fn every_renderer_respects_the_colour_flag() {
    let source = Source::Cli(meter());
    let report = report();
    let mut plain = view(&source, &report);
    plain.colour = false;
    let rendered = [
        dashboard(&plain),
        dashboard_json(&plain),
        statusline_json(&plain),
        statusline_template(
            &plain,
            "{plan} {month_pct} {local} {source}",
            false,
            false,
            20,
        ),
        plans_text("essential", false),
        plans_json("essential"),
        models_text(false),
        models_json(),
    ];
    for text in rendered {
        assert!(
            !text.contains('\x1b'),
            "colour off leaked an escape: {text}"
        );
    }
    // Colour on does emit it, so the flag is not dead.
    let mut coloured = view(&source, &report);
    coloured.colour = true;
    assert!(
        dashboard(&coloured).contains('\x1b'),
        "colour on must emit SGR"
    );
}

/// The shared statusline contract: every binary's `statusline --json` must carry
/// all fourteen shared keys and no undeclared one.
#[test]
fn statusline_json_satisfies_the_shared_contract() {
    let source = Source::Cli(meter());
    let report = report();
    let json: serde_json::Value =
        serde_json::from_str(&statusline_json(&view(&source, &report))).expect("valid json");
    crate::report_render::assert_statusline_keys(&json);
}

/// An unknown tier prints its id and no quota — a wrong quota would mis-state
/// every derived credit figure.
#[test]
fn an_unknown_tier_prints_no_quota() {
    let source = Source::Cli(meter());
    let report = report();
    let mut unknown = view(&source, &report);
    unknown.tier = "enterprise";
    let frame = dashboard(&unknown);
    assert!(frame.contains("Vercel Token Pass · enterprise"), "{frame}");
    assert!(!frame.contains("45,000"), "no invented quota: {frame}");
    let json: serde_json::Value =
        serde_json::from_str(&dashboard_json(&unknown)).expect("valid json");
    assert_eq!(json["credits"]["total"], serde_json::Value::Null);
    assert_eq!(json["usd"]["cap"], serde_json::Value::Null);
    assert_eq!(json["usd"]["used"], serde_json::Value::Null);
}
