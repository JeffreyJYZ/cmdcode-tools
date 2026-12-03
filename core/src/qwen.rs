// Qwen Cloud Token Plan: the tier table, the model rates, and the credit math.
//
// The data is not code. `core/qwen.json` is the source of truth (tiers and
// monthly quotas from `qwencloud subscription tokenplan list` on 2026-12-02,
// model rates from the Singapore / International list price), and the statics
// below are that table written out in Rust. The duplication is forced: the API
// exposes `&'static str` ids, which a value parsed at runtime cannot give
// without leaking, and `cmduse-core` takes no `serde_json` *runtime*
// dependency (build.rs uses it at build time only). `core/tests/qwen.rs`
// parses the JSON and asserts every field of every row against these statics,
// so editing one side without the other fails the gate instead of drifting.
//
// Two facts drive the whole module:
//
//   1. Monthly is the only window. The weekly quota was removed 2026-09-22 and
//      there has never been a 5-hour window, so nothing here models one.
//   2. The provider publishes no cache rate for any of the three models, so a
//      cache read is priced at the model's input rate and the answer says so.
//      The measured implied rate on this account sat between a quarter and a
//      half of input, so input is an upper bound — the honest direction to be
//      wrong in. Inventing a cache rate would be a fabricated measurement.
//
// Credits are the plan's own unit: 1 credit = $0.0025 of list-price usage, so
// 400 credits per dollar. That ratio is derived rather than published (see
// `creditsPerUsdSource` in the JSON); `CREDITS_PER_USD` carries it and any
// display of it must say "derived".

/// Monthly credits per dollar of list-price usage. Derived, not published:
/// 45,000 credits on Essential against $112.50 of list-price usage.
pub const CREDITS_PER_USD: f64 = 400.0;

/// The catalogue file itself, baked in. `core/tests/qwen.rs` parses this to pin
/// the statics above; a consumer that needs the prose (the `source` string, the
/// derivation note) reads it here rather than duplicating it.
pub const QWEN_JSON: &str = include_str!("../qwen.json");

/// One subscription tier: its monthly credit quota and both prices.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tier {
    pub id: &'static str,
    pub name: &'static str,
    /// Monthly quota in credits.
    pub credits: u64,
    pub list_usd: f64,
    pub promo_usd: f64,
}

/// One model's published token rates, USD per 1M tokens.
///
/// `cache_usd_per_m: None` means the provider publishes no cache rate — never
/// "free". `off_peak_fraction` is the multiplier applied to both rates outside
/// the model's peak block (only `deepseek-v4.1-flash-1017` has one).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModelRate {
    pub id: &'static str,
    pub input_usd_per_m: f64,
    pub output_usd_per_m: f64,
    pub cache_usd_per_m: Option<f64>,
    pub off_peak_fraction: Option<f64>,
}

/// Tier table from `core/qwen.json`; `core/tests/qwen.rs` pins every field.
static TIERS: &[Tier] = &[
    Tier {
        id: "lite",
        name: "Lite",
        credits: 20_000,
        list_usd: 8.0,
        promo_usd: 3.0,
    },
    Tier {
        id: "essential",
        name: "Essential",
        credits: 45_000,
        list_usd: 16.0,
        promo_usd: 10.0,
    },
    Tier {
        id: "standard",
        name: "Standard",
        credits: 80_000,
        list_usd: 25.0,
        promo_usd: 18.0,
    },
    Tier {
        id: "pro",
        name: "Pro",
        credits: 200_000,
        list_usd: 51.0,
        promo_usd: 43.0,
    },
];

/// Model rate table from `core/qwen.json`.
static MODELS: &[ModelRate] = &[
    ModelRate {
        id: "deepseek-v4.1-flash-1017",
        input_usd_per_m: 0.30,
        output_usd_per_m: 1.20,
        cache_usd_per_m: None,
        // Peak is 08:00-22:00 UTC+8; off-peak halves both rates.
        off_peak_fraction: Some(0.5),
    },
    ModelRate {
        id: "qwen4-max",
        input_usd_per_m: 1.50,
        output_usd_per_m: 4.50,
        cache_usd_per_m: None,
        off_peak_fraction: None,
    },
    ModelRate {
        id: "glm-5.3",
        input_usd_per_m: 1.40,
        output_usd_per_m: 4.40,
        cache_usd_per_m: None,
        off_peak_fraction: None,
    },
];

/// The tiers, cheapest first.
pub fn tiers() -> &'static [Tier] {
    TIERS
}

/// A tier by its `specCode` (`lite`, `essential`, `standard`, `pro`).
/// `None` for an unknown id — there is no default tier, because a wrong quota
/// silently mis-states every percentage derived from it.
pub fn tier(id: &str) -> Option<&'static Tier> {
    TIERS.iter().find(|t| t.id == id)
}

/// Every model with a published rate.
pub fn models() -> &'static [ModelRate] {
    MODELS
}

/// A model by its wire id, exactly as the store records it. `None` rather than
/// a fallback rate: a wrong rate is worse than an admitted gap, and the caller
/// prints the turn as unpriced.
pub fn model(id: &str) -> Option<&'static ModelRate> {
    MODELS.iter().find(|m| m.id == id)
}

/// One turn's token counts, as the local store reports them.
///
/// `reasoning` is separate here but billed at the output rate: CoT and the
/// answer are one output bucket on this provider, so a reasoning rate would
/// double-count. `cache_write` is `Option` because the provider never reports
/// it — `Some(0)` would be a fabricated measurement, not an observation.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tokens {
    pub input: u64,
    pub output: u64,
    pub reasoning: u64,
    pub cache_read: u64,
    pub cache_write: Option<u64>,
}

/// A priced turn or aggregate. `credits` is `usd * CREDITS_PER_USD`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Priced {
    pub usd: f64,
    pub credits: f64,
    /// True when a cache read was priced at the input rate because the model
    /// publishes no cache rate — i.e. the figure is an upper bound.
    pub conservative_cache: bool,
}

/// Price one turn (or an aggregate of turns) on a model's published sheet.
///
/// `peak` selects the full rate; when the model has an `off_peak_fraction` and
/// `peak` is false, both input and output rates are multiplied by it. A model
/// with no peak pricing ignores the flag — passing `peak: false` for it is not
/// an error, there is simply nothing to halve.
///
/// A cache read is priced at the model's input rate when `cache_usd_per_m` is
/// `None`, and `conservative_cache` is set so a caller can label the number.
pub fn price(tokens: &Tokens, rate: &ModelRate, peak: bool) -> Priced {
    let factor = if peak {
        1.0
    } else {
        rate.off_peak_fraction.unwrap_or(1.0)
    };
    let input_rate = rate.input_usd_per_m * factor;
    let output_rate = rate.output_usd_per_m * factor;

    let (cache_rate, conservative_cache) = match rate.cache_usd_per_m {
        Some(r) => (r, false),
        // Unpublished: input rate is the upper bound, and we say so.
        None => (input_rate, true),
    };

    let per_m = |tokens: u64, usd_per_m: f64| tokens as f64 / 1_000_000.0 * usd_per_m;

    // Reasoning joins the output bucket: one completion, one rate.
    let output_tokens = tokens.output + tokens.reasoning;
    let usd = per_m(tokens.input, input_rate)
        + per_m(output_tokens, output_rate)
        + per_m(tokens.cache_read, cache_rate)
        // A reported cache write, if a future payload ever carries one, is
        // priced at the input rate too: the provider publishes no write rate
        // either, so the same conservative direction applies.
        + per_m(tokens.cache_write.unwrap_or(0), input_rate);

    Priced {
        usd,
        credits: usd * CREDITS_PER_USD,
        conservative_cache,
    }
}

/// Credits consumed for a server-reported percentage of a tier's quota.
///
/// The server sends `usedPct` verbatim; this turns it into the credit figure
/// the plan's own meter is describing, for display beside the rate table.
pub fn monthly_credits_used(pct: f64, tier_credits: u64) -> f64 {
    tier_credits as f64 * pct / 100.0
}

/// Dollars of list-price usage still available for `credits_left`.
pub fn usd_left(credits_left: f64) -> f64 {
    credits_left / CREDITS_PER_USD
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tier_is_lookupable() {
        for t in tiers() {
            let found = tier(t.id).expect("tier lookup");
            assert_eq!(found, t, "tier {} must round-trip", t.id);
        }
        assert_eq!(tiers().len(), 4, "the catalogue has four tiers");
    }

    #[test]
    fn unknown_tier_is_none() {
        assert!(tier("enterprise").is_none());
        assert!(tier("").is_none());
    }

    #[test]
    fn unknown_model_is_none() {
        assert!(model("qwen-unknown").is_none());
        // A near-miss must not fall back to a sibling's rate.
        assert!(model("glm-5").is_none());
    }

    #[test]
    fn every_model_is_lookupable() {
        for m in models() {
            assert_eq!(model(m.id), Some(m));
        }
    }

    #[test]
    fn reasoning_bills_at_the_output_rate() {
        let rate = model("qwen4-max").unwrap();
        let answer_only = Tokens {
            output: 1_000_000,
            ..Default::default()
        };
        let with_reasoning = Tokens {
            output: 1_000_000,
            reasoning: 1_000_000,
            ..Default::default()
        };
        let plain = price(&answer_only, rate, true);
        let reasoned = price(&with_reasoning, rate, true);
        assert!(
            (plain.usd - 4.50).abs() < 1e-9,
            "1M output is $4.50, got {}",
            plain.usd
        );
        assert!(
            (reasoned.usd - 9.00).abs() < 1e-9,
            "reasoning adds a second output bucket, got {}",
            reasoned.usd
        );
    }

    #[test]
    fn unpublished_cache_is_priced_at_input_and_flagged() {
        let rate = model("glm-5.3").unwrap();
        assert!(rate.cache_usd_per_m.is_none(), "no published cache rate");
        let t = Tokens {
            cache_read: 1_000_000,
            ..Default::default()
        };
        let p = price(&t, rate, true);
        assert!(p.conservative_cache, "must be flagged conservative");
        assert!(
            (p.usd - rate.input_usd_per_m).abs() < 1e-9,
            "1M cache read at input rate 1.40, got {}",
            p.usd
        );
    }

    #[test]
    fn off_peak_halves_both_rates() {
        let rate = model("deepseek-v4.1-flash-1017").unwrap();
        let t = Tokens {
            input: 1_000_000,
            output: 1_000_000,
            ..Default::default()
        };
        let peak = price(&t, rate, true);
        let off = price(&t, rate, false);
        assert!((peak.usd - (0.30 + 1.20)).abs() < 1e-9, "peak {}", peak.usd);
        assert!(
            (off.usd - peak.usd / 2.0).abs() < 1e-9,
            "off-peak {}",
            off.usd
        );
    }

    #[test]
    fn a_model_without_peak_pricing_ignores_the_flag() {
        let rate = model("qwen4-max").unwrap();
        let t = Tokens {
            input: 1_000_000,
            ..Default::default()
        };
        assert_eq!(price(&t, rate, true), price(&t, rate, false));
    }

    #[test]
    fn unknown_cache_write_contributes_nothing() {
        let rate = model("qwen4-max").unwrap();
        let none = Tokens {
            input: 1_000_000,
            ..Default::default()
        };
        let zero = Tokens {
            cache_write: Some(0),
            ..none
        };
        assert_eq!(price(&none, rate, true).usd, price(&zero, rate, true).usd);
    }

    #[test]
    fn credits_follow_the_derived_ratio() {
        let rate = model("qwen4-max").unwrap();
        let t = Tokens {
            input: 1_000_000,
            ..Default::default()
        };
        let p = price(&t, rate, true);
        assert!((p.credits - p.usd * CREDITS_PER_USD).abs() < 1e-9);
        // $1 of list usage is 400 credits.
        assert!((CREDITS_PER_USD - 400.0).abs() < f64::EPSILON);
    }

    #[test]
    fn credits_used_and_usd_left_are_inverse() {
        let used = monthly_credits_used(25.0, 45_000);
        assert!((used - 11_250.0).abs() < 1e-9);
        assert!((usd_left(used) - 28.125).abs() < 1e-9);
    }

    #[test]
    fn zero_tokens_price_to_zero() {
        let rate = model("glm-5.3").unwrap();
        let p = price(&Tokens::default(), rate, true);
        assert_eq!(p.usd, 0.0);
        assert_eq!(p.credits, 0.0);
    }
}
