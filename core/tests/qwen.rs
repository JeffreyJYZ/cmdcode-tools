// Pins `core/qwen.json` against the Rust statics in `cmduse_core::qwen`.
//
// The statics exist because the public API exposes `&'static str`, which a
// runtime-parsed value cannot give without leaking, and `cmduse-core` takes no
// runtime serde_json dependency. That duplication is only safe while something
// proves the two agree, so this test parses the JSON and asserts every field of
// every row. Editing one side alone fails here instead of drifting silently.
use cmduse_core::qwen::{self, CREDITS_PER_USD};

fn doc() -> serde_json::Value {
    serde_json::from_str(cmduse_core::qwen::QWEN_JSON).expect("core/qwen.json parses")
}

#[test]
fn every_tier_in_the_json_matches_the_rust_table() {
    let v = doc();
    let json_tiers = v["tiers"].as_array().expect("tiers array");
    assert_eq!(
        json_tiers.len(),
        qwen::tiers().len(),
        "tier count differs between qwen.json and core::qwen"
    );

    for (row, tier) in json_tiers.iter().zip(qwen::tiers()) {
        assert_eq!(row["id"].as_str().unwrap(), tier.id);
        assert_eq!(row["name"].as_str().unwrap(), tier.name);
        assert_eq!(row["credits"].as_u64().unwrap(), tier.credits);
        assert_eq!(row["listUsd"].as_f64().unwrap(), tier.list_usd);
        assert_eq!(row["promoUsd"].as_f64().unwrap(), tier.promo_usd);
        assert_eq!(qwen::tier(tier.id), Some(tier));
    }
}

#[test]
fn every_model_in_the_json_matches_the_rust_table() {
    let v = doc();
    let json_models = v["models"].as_array().expect("models array");
    assert_eq!(
        json_models.len(),
        qwen::models().len(),
        "model count differs between qwen.json and core::qwen"
    );

    for (row, rate) in json_models.iter().zip(qwen::models()) {
        assert_eq!(row["id"].as_str().unwrap(), rate.id);
        assert_eq!(row["inputUSDPerM"].as_f64().unwrap(), rate.input_usd_per_m);
        assert_eq!(
            row["outputUSDPerM"].as_f64().unwrap(),
            rate.output_usd_per_m
        );
        assert_eq!(row["cacheUSDPerM"].as_f64(), rate.cache_usd_per_m);
        assert_eq!(
            row["offPeakFraction"].as_f64(),
            rate.off_peak_fraction,
            "model {} off-peak fraction",
            rate.id
        );
        assert_eq!(qwen::model(rate.id), Some(rate));
    }
}

#[test]
fn the_derived_ratio_is_marked_derived_in_the_json() {
    let v = doc();
    assert_eq!(v["creditsPerUsd"].as_f64().unwrap(), CREDITS_PER_USD);
    assert_eq!(
        v["creditsPerUsdDerived"].as_bool(),
        Some(true),
        "the ratio is derived; the JSON must say so"
    );
    let source = v["creditsPerUsdSource"]
        .as_str()
        .expect("a source string explains the derivation");
    assert!(
        source.to_lowercase().contains("derived"),
        "the source string must state that the ratio is derived: {source}"
    );
}

#[test]
fn no_cache_rate_is_published_for_any_model() {
    // If a future payload publishes one, this test is the place that notices —
    // the helper keeps pricing at input until the table says otherwise.
    for rate in qwen::models() {
        assert!(
            rate.cache_usd_per_m.is_none(),
            "model {} unexpectedly carries a cache rate",
            rate.id
        );
    }
}

#[test]
fn only_the_deepseek_model_halves_off_peak() {
    for rate in qwen::models() {
        let expected = if rate.id == "deepseek-v4.1-flash-1017" {
            Some(0.5)
        } else {
            None
        };
        assert_eq!(rate.off_peak_fraction, expected, "model {}", rate.id);
    }
}

#[test]
fn the_catalogue_models_no_other_window() {
    // Monthly is the only window; a weekly or 5-hour key here would be an
    // invented window the vendor does not meter.
    let raw = cmduse_core::qwen::QWEN_JSON;
    for banned in ["fiveHour", "weeklyShare", "weeklyUSD"] {
        assert!(
            !raw.contains(banned),
            "core/qwen.json must not model a {banned} window"
        );
    }
}
