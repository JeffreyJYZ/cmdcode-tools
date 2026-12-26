// The shared report contract and the two pricing traps.
use super::*;
use crate::report_render::{
    Fmt, REPORT_DAILY_KEYS, REPORT_HOURLY_KEYS, REPORT_MODEL_KEYS, REPORT_SESSION_KEYS,
};
use crate::vuse::store::Tokens;

fn keys(body: String) -> Vec<String> {
    let v: serde_json::Value = serde_json::from_str(&body).expect("json");
    v.as_object().expect("object").keys().cloned().collect()
}

/// The shared contract: these four envelopes carry exactly the keys the other
/// three binaries emit. A dropped key fails here, not in a consumer.
#[test]
fn report_json_envelopes_are_the_shared_contract() {
    assert_eq!(
        keys(bucket_text(
            1_800_000_000_000,
            2 * DAY_MS,
            DAY_MS,
            0,
            "UTC",
            false,
            Fmt::Json,
            usize::MAX
        )),
        REPORT_DAILY_KEYS.to_vec()
    );
    assert_eq!(
        keys(bucket_text(
            1_800_000_000_000,
            2 * 3_600_000,
            3_600_000,
            0,
            "UTC",
            false,
            Fmt::Json,
            usize::MAX
        )),
        REPORT_HOURLY_KEYS.to_vec()
    );
    assert_eq!(
        keys(model_report(None, None, None, usize::MAX, false, Fmt::Json)),
        REPORT_MODEL_KEYS.to_vec()
    );
    assert_eq!(
        keys(session_text(None, usize::MAX, false, Fmt::Json)),
        REPORT_SESSION_KEYS.to_vec()
    );
}

/// An instant inside the published peak block (08:00–22:00 UTC+8).
fn peak_instant() -> i64 {
    // 2027-01-01T04:00:00Z = 12:00 UTC+8.
    1_798_776_000_000
}

fn turn(model: &str, at_ms: i64, output: u64, reasoning: u64) -> turn::Turn {
    turn::Turn::price(
        model,
        at_ms,
        Tokens {
            turns: 1,
            output,
            reasoning,
            ..Default::default()
        },
        "token-pass",
    )
}

/// `reasoning` is billed exactly once: `core::vuse::price` adds it to the output
/// bucket, and `Totals::add` must not add it a second time.
#[test]
fn count_reasoning_once() {
    // Peak, so deepseek's off-peak halving cannot mask a double count.
    let at = peak_instant();
    let mut answer_only = totals::Totals::default();
    answer_only.add(&turn("deepseek/deepseek-v4.1-flash", at, 100_000, 0));
    let mut with_reasoning = totals::Totals::default();
    with_reasoning.add(&turn("deepseek/deepseek-v4.1-flash", at, 100_000, 50_000));
    // 100k output at $0.60/M = $0.06; the extra 50k reasoning adds $0.03.
    assert!(
        (answer_only.usd - 0.006).abs() < 1e-9,
        "{}",
        answer_only.usd
    );
    assert!(
        (with_reasoning.usd - 0.009).abs() < 1e-9,
        "double-counted: {}",
        with_reasoning.usd
    );
    // The displayed total follows the store's rule: reasoning is carried for
    // display, never added on top of the output column.
    assert_eq!(with_reasoning.total_tokens(), 100_000);
    assert_eq!(with_reasoning.reasoning, 50_000);
}

/// The provider never reports a cache write, so the field is `null` — a `0`
/// would be a measurement that was never taken.
#[test]
fn an_unreported_cache_write_is_null_never_zero() {
    let mut totals = totals::Totals::default();
    totals.add(&turn("glm-5.3", peak_instant(), 10, 0));
    assert_eq!(totals.cache_write, None);
    let json = totals.json();
    assert!(json["cacheWrite"].is_null(), "{json}");
    // A row that *did* report one keeps it, and folding a `None` sibling never
    // erases it.
    let mut reported = totals::Totals::default();
    reported.add(&turn::Turn {
        priced: None,
        tokens: Tokens {
            turns: 1,
            cache_write: Some(40),
            ..Default::default()
        },
        ..turn("glm-5.3", peak_instant(), 0, 0)
    });
    reported.add(&turn("glm-5.3", peak_instant(), 10, 0));
    assert_eq!(reported.cache_write, Some(40), "a None must not erase it");
    assert_eq!(reported.json()["cacheWrite"], 40);
    // And the CSV field is empty, not zero.
    assert!(
        csv_row("glm-5.3", &totals).contains(",,"),
        "{}",
        csv_row("glm-5.3", &totals)
    );
}

/// A report's money figure is labelled as an upper bound everywhere it appears,
/// and no machine key is named `cost`/`usd`.
///
/// The defect this pins: an unlabelled locally priced column reads as money
/// spent, and on this cache-heavy account it runs ~6× the server's own usage
/// value. The table says `≤$` plus a footnote; the JSON/CSV key is
/// `costUsd`/`listCostUsd`, never an upper-bound key.
#[test]
fn a_report_money_figure_is_labelled_and_never_named_cost() {
    let at = peak_instant();
    let mut loaded = turn::Loaded::default();
    loaded.push(turn("deepseek/deepseek-v4.1-flash", at, 100_000, 0));

    // Every table form: the header carries `≤$`, and a footnote says why.
    for text in [
        bucket_text(at, DAY_MS, DAY_MS, 0, "UTC", false, Fmt::Table, usize::MAX),
        model_report(None, None, None, usize::MAX, false, Fmt::Table),
        session_text(None, usize::MAX, false, Fmt::Table),
    ] {
        assert!(text.contains(MONEY_HEADER), "no upper-bound header: {text}");
        assert!(text.contains("local estimate"), "no footnote: {text}");
        assert!(!text.contains("Cost"), "bare Cost header: {text}");
    }

    // Every machine form: the keys are `costUsd`/`listCostUsd`.
    for body in [
        bucket_text(at, DAY_MS, DAY_MS, 0, "UTC", false, Fmt::Json, usize::MAX),
        model_report(None, None, None, usize::MAX, false, Fmt::Json),
        session_text(None, usize::MAX, false, Fmt::Json),
    ] {
        let value: serde_json::Value = serde_json::from_str(&body).expect("json");
        let names: Vec<String> = value.as_object().expect("object").keys().cloned().collect();
        for name in &names {
            let lower = name.to_ascii_lowercase();
            assert!(
                lower != "cost" && lower != "usd" && !lower.starts_with("cost"),
                "money key named {name}"
            );
        }
        // The row-level key is the honest one, wherever rows exist.
        let rows = value
            .get("days")
            .or_else(|| value.get("models"))
            .or_else(|| value.get("sessions"));
        if let Some(rows) = rows.and_then(|r| r.as_object()) {
            if let Some((_, first)) = rows.iter().next() {
                let obj = first.as_object().expect("row object");
                assert!(
                    obj.contains_key("costUsd"),
                    "row keys: {:?}",
                    obj.keys().collect::<Vec<_>>()
                );
                assert!(obj.contains_key("listCostUsd"), "row missing listCostUsd");
            }
        }
    }

    // CSV headers name the column the same way.
    for csv in [
        bucket_text(at, DAY_MS, DAY_MS, 0, "UTC", false, Fmt::Csv, usize::MAX),
        model_report(None, None, None, usize::MAX, false, Fmt::Csv),
        session_text(None, usize::MAX, false, Fmt::Csv),
    ] {
        let header = csv.lines().next().expect("header");
        assert!(header.contains("cost_usd"), "{header}");
        assert!(header.contains("list_cost_usd"), "{header}");
    }
}

/// A model the rate sheet does not carry gets no dollar figure anywhere.
#[test]
fn an_unpriced_model_prints_no_dollar_and_is_named() {
    let unpriced = turn::Turn::price(
        "not-in-the-catalogue",
        peak_instant(),
        Tokens {
            turns: 1,
            output: 1_000,
            ..Default::default()
        },
        "token-pass",
    );
    assert!(unpriced.priced.is_none(), "no rate must stay unpriced");
    let mut loaded = turn::Loaded::default();
    loaded.push(unpriced);
    assert!(loaded.is_unpriced("not-in-the-catalogue"));
    let note = loaded.unpriced_note();
    assert!(note.contains("not-in-the-catalogue"), "{note}");
    assert!(note.contains("no published rate"), "{note}");
    // A known model is priced and produces no note.
    let mut known = turn::Loaded::default();
    known.push(turn(
        "deepseek/deepseek-v4.1-flash",
        peak_instant(),
        1_000,
        0,
    ));
    assert!(known.unpriced_note().is_empty());
    assert!(!known.is_unpriced("deepseek/deepseek-v4.1-flash"));
}
