// The two catalogues: the plan tiers and the published model rates.
//
// Both print an unpublished figure as `—`, never `$0.00`: no rate published is
// not a free one, and this provider publishes no cache rate for any model.
use super::ink::Ink;
use super::view::credits;
use cmduse_core::qwen;

/// `quse plans`: the tier catalogue, with the live one marked.
pub fn plans_text(tier_id: &str, colour: bool) -> String {
    let ink = Ink::new(colour);
    let name_w = qwen::tiers()
        .iter()
        .map(|t| t.name.chars().count())
        .max()
        .unwrap_or(0)
        .max("TIER".len());
    let mut out = format!(
        "  {:<name_w$} {:>9} {:>9} {:>9}\n",
        "TIER", "CREDITS", "LIST", "PROMO"
    );
    for tier in qwen::tiers() {
        let mark = if tier.id == tier_id { "*" } else { " " };
        let name = if tier.id == tier_id {
            ink.bold_on(tier.name.to_string())
        } else {
            tier.name.to_string()
        };
        out.push_str(&format!(
            "{mark} {:<name_w$} {:>9} {:>9} {:>9}\n",
            name,
            credits(tier.credits),
            cmduse_core::money(tier.list_usd),
            cmduse_core::money(tier.promo_usd),
        ));
    }
    out.push_str(&ink.dim_on(format!(
        "credits are the plan's own unit; {} credits = $1 of list-price usage (derived, not published)",
        qwen::CREDITS_PER_USD,
    )));
    out.push('\n');
    out
}

/// `quse plans --json`: the same catalogue, for a consumer.
pub fn plans_json(tier_id: &str) -> String {
    serde_json::to_string_pretty(&serde_json::json!({
        "creditsPerUsd": qwen::CREDITS_PER_USD,
        "creditsPerUsdDerived": true,
        "current": tier_id,
        "tiers": qwen::tiers().iter().map(|t| serde_json::json!({
            "id": t.id,
            "name": t.name,
            "credits": t.credits,
            "listUsd": t.list_usd,
            "promoUsd": t.promo_usd,
            "current": t.id == tier_id,
        })).collect::<Vec<_>>(),
    }))
    .expect("json")
}

/// `quse models`: the published rates, in the unit a human reads.
pub fn models_text(colour: bool) -> String {
    let ink = Ink::new(colour);
    let name_w = qwen::models()
        .iter()
        .map(|m| m.id.chars().count())
        .max()
        .unwrap_or(0)
        .max("MODEL".len());
    let mut out = format!(
        "{:<name_w$} {:>9} {:>9} {:>11} {:>9}\n",
        "MODEL", "INPUT", "OUTPUT", "CACHE", "OFF-PEAK"
    );
    for rate in qwen::models() {
        // `—` for an unpublished cache rate, never `$0.00`: no rate published is
        // not a free one, and this provider publishes none of the three.
        let cache = rate
            .cache_usd_per_m
            .map(cmduse_core::money)
            .unwrap_or_else(|| "—".into());
        let peak = rate
            .off_peak_fraction
            .map(|f| format!("×{f}"))
            .unwrap_or_else(|| "—".into());
        out.push_str(&format!(
            "{:<name_w$} {} {:>9} {:>11} {:>9}\n",
            rate.id,
            ink.cyan_on(format!("{:>9}", cmduse_core::money(rate.input_usd_per_m))),
            cmduse_core::money(rate.output_usd_per_m),
            cache,
            peak,
        ));
    }
    out.push_str(&ink.dim_on(
        "USD per 1M tokens. No model publishes a cache rate, so a cache read is billed at the input rate (an upper bound)."
            .into(),
    ));
    out.push('\n');
    out
}

/// `quse models --json`: the same table, with the derivation made explicit.
pub fn models_json() -> String {
    serde_json::to_string_pretty(&serde_json::json!({
        "unit": "USD per 1M tokens",
        "creditsPerUsd": qwen::CREDITS_PER_USD,
        "models": qwen::models().iter().map(|m| serde_json::json!({
            "id": m.id,
            "inputUsdPerM": m.input_usd_per_m,
            "outputUsdPerM": m.output_usd_per_m,
            // null, never 0: the provider publishes no cache rate.
            "cacheUsdPerM": m.cache_usd_per_m,
            "offPeakFraction": m.off_peak_fraction,
            // What a cache read costs while the provider publishes nothing.
            "cachePricedAt": if m.cache_usd_per_m.is_some() { "published" } else { "input" },
            "creditsPer1MInput": m.input_usd_per_m * qwen::CREDITS_PER_USD,
            "creditsPer1MOutput": m.output_usd_per_m * qwen::CREDITS_PER_USD,
        })).collect::<Vec<_>>(),
    }))
    .expect("json")
}
