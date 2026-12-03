// The money rules: which figure is the server's and which is this machine's.
//
// These are the three defects found in an earlier frame, each pinned so a
// regression fails rather than looking plausible.
use super::fixtures::{meter, report, view, USED_PCT};
use crate::quse::render::*;
use crate::quse::status::Source;

/// The headline's used-USD comes from the **server's percentage**, never from
/// this store's tokens. Priced locally the same account reads ~5× the server's
/// figure, so a test that passes only on one derivation cannot catch the swap.
#[test]
fn the_headline_used_usd_comes_from_the_server_percentage() {
    let source = Source::Cli(meter());
    let report = report();
    let frame = dashboard(&view(&source, &report));
    let headline = frame.lines().nth(1).expect("a meter line");
    // 3.0218% of 45,000 = 1,359.8 credits = $3.40 — the server's own arithmetic.
    let expected_credits = 45_000.0 * USED_PCT / 100.0;
    let expected_usd = expected_credits / 400.0;
    assert!(
        headline.contains(&cmduse_core::money(expected_usd)),
        "expected {} in {headline}",
        cmduse_core::money(expected_usd)
    );
    // And the denominator is usage value (credits / 400), never a price field.
    assert!(
        headline.contains(&cmduse_core::money(45_000.0 / 400.0)),
        "expected $112.50 in {headline}"
    );
    // The local token price is nowhere on this line — it is a different, larger
    // number and would read as the same measurement.
    let local = view(&source, &report).local();
    assert!(
        !headline.contains(&cmduse_core::money(local.usd))
            || (local.usd - expected_usd).abs() < 0.005,
        "the local price must not appear as the headline: {headline}"
    );
}

/// The denominator is `credits / CREDITS_PER_USD`, never `list_usd`/`promo_usd`.
#[test]
fn the_cap_is_credits_over_the_credit_rate_not_a_price_field() {
    let source = Source::Cli(meter());
    let report = report();
    let view = view(&source, &report);
    let tier = view.catalog_tier().expect("a known tier");
    let cap = view.usd_cap().expect("a cap");
    assert!(
        (cap - tier.credits as f64 / cmduse_core::qwen::CREDITS_PER_USD).abs() < 1e-9,
        "cap {cap} must be credits / CREDITS_PER_USD"
    );
    // And it is explicitly not the price paid: on this tier the two differ, so a
    // regression to `list_usd` cannot pass.
    assert!(
        (cap - tier.list_usd).abs() > 1.0,
        "cap {cap} must not equal the list price {}",
        tier.list_usd
    );
    assert!(
        (cap - tier.promo_usd).abs() > 1.0,
        "cap {cap} must not equal the promo price {}",
        tier.promo_usd
    );
    assert!(
        (cap - 112.50).abs() < 1e-9,
        "Essential is $112.50 of usage, got {cap}"
    );
}

/// No local dollar figure appears on the frame at all — the server's usage value
/// is the only money a human sees, so a ~5× local price can never be read as the
/// same measurement.
#[test]
fn the_frame_prints_only_the_servers_money() {
    let source = Source::Cli(meter());
    let report = report();
    let frame = dashboard(&view(&source, &report));
    // Every `$` word in the frame, in order.
    let dollars: Vec<&str> = frame
        .lines()
        .flat_map(|line| line.split(' '))
        .filter(|word| word.starts_with('$'))
        .collect();
    assert_eq!(
        dollars,
        vec!["$3.40", "$112.50"],
        "the only money on the frame is the server's pair"
    );
    // And neither is the local estimate.
    let local = view(&source, &report).local().usd;
    assert!(
        !frame.contains(&cmduse_core::money(local)),
        "the local price must not reach the frame"
    );
}

/// Rule 2: the local line carries turns and tokens only — **no dollar amount**,
/// because cache price is unpublished and the only alternative is a fabrication.
#[test]
fn the_local_line_carries_no_dollar_amount() {
    let source = Source::Cli(meter());
    let report = report();
    let frame = dashboard(&view(&source, &report));
    let local = frame
        .lines()
        .find(|line| line.contains("tokens · local"))
        .expect("an attribution line");
    assert!(!local.contains('$'), "no local dollars: {local}");
    assert!(!local.contains('%'), "no local percentage: {local}");
    assert!(local.contains("turns"), "{local}");
    // And it is on its own line, never appended to the meter's.
    let headline = frame.lines().nth(1).expect("a meter line");
    assert!(!headline.contains("tokens · local"), "{headline}");
}

/// The dashboard JSON's money keys carry the same rule: `usd` is the server's
/// percentage read as usage value, the estimate is `usdUpperBound` (labelled),
/// and `planCost` is what the subscription costs. Also pins the shared period
/// keys, which every binary carries.
#[test]
fn the_dashboard_json_keeps_the_three_different_dollars_apart() {
    let source = Source::Cli(meter());
    let report = report();
    let view = view(&source, &report);
    let json: serde_json::Value = serde_json::from_str(&dashboard_json(&view)).expect("valid json");
    assert_eq!(json["source"], "qwencloud");
    assert_eq!(json["periodStartAt"], super::fixtures::START_MS);
    assert_eq!(json["periodEndAt"], super::fixtures::RESET_MS);
    assert_eq!(json["periodEnd"], "2027-01-01");
    assert_eq!(json["periodInferred"], false);
    assert_eq!(json["credits"]["perUsd"], 400.0);
    assert_eq!(json["credits"]["total"], 45_000);
    // `usd` is server-derived: credits from the server's percentage, over 400.
    let tier = view.catalog_tier().expect("a known tier");
    let used = json["usd"]["used"].as_f64().expect("a number");
    let cap = json["usd"]["cap"].as_f64().expect("a number");
    assert!(
        (cap - tier.credits as f64 / 400.0).abs() < 1e-9,
        "cap {cap}"
    );
    assert!(
        (cap - 112.5).abs() < 1e-9,
        "Essential is $112.50, got {cap}"
    );
    let expected = tier.credits as f64 * USED_PCT / 100.0 / 400.0;
    assert!((used - expected).abs() < 1e-9, "used {used} vs {expected}");
    assert_eq!(json["usd"]["source"], "server");
    // The two derivations must differ here, or the assertions above prove nothing.
    let local = view.local().usd;
    assert!(
        (used - local).abs() > 1.0,
        "the server and local figures must differ on this fixture"
    );
    // The local price is a separately named, labelled upper bound.
    assert!((json["usdUpperBound"]["used"].as_f64().unwrap() - local).abs() < 1e-9);
    assert_eq!(
        json["usdUpperBound"]["label"],
        "upper bound (cache at input rate)"
    );
    assert_eq!(json["usdUpperBound"]["source"], "local estimate");
    // And the price paid is a third dollar, on its own key.
    assert_eq!(json["planCost"]["usageValue"], 112.5);
    assert_eq!(json["planCost"]["listUsd"], 16.0);
    // The summary carries counts only — no money a consumer could read as the
    // plan's meter.
    assert!(json["summary"].get("usd").is_none(), "{}", json["summary"]);
    assert_eq!(json["summary"]["source"], "local");
    // The providers and sources the store reported, so a new id is visible.
    assert_eq!(json["providers"][0], "qwencloud-token-plan-tmp");
    assert_eq!(json["sources"][0], "opencode");
}
