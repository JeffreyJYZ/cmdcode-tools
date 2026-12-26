use super::ink::Ink;
use cmduse_core::vuse;

pub fn plans_text(tier_id: &str, colour: bool) -> String {
    let ink = Ink::new(colour);
    let mut out = String::new();
    out.push_str(&format!("Plans (current: {tier_id})\n"));
    for p in vuse::plans() {
        let mark = if p.id == tier_id { "*" } else { " " };
        let name = if p.id == tier_id {
            ink.bold_on(p.name.to_string())
        } else {
            p.name.to_string()
        };
        let fh = p
            .five_hour_fraction
            .map(|f| format!("{:.0}%", f * 100.0))
            .unwrap_or_else(|| "none".into());
        out.push_str(&format!(
            "{mark} {:<18} price=${:<5} granted=${:<5} 5h={}\n",
            name, p.price_usd, p.granted_usd, fh
        ));
    }
    out.push_str("\nModels (USD per 1M tokens, multiplier):\n");
    for m in vuse::models() {
        out.push_str(&format!(
            "  {:<32} in={:<6} out={:<6} cache={:<6} mult={}/{}\n",
            m.id,
            m.input_usd_per_m,
            m.output_usd_per_m,
            m.cache_read_usd_per_m,
            m.multiplier_token_pass,
            m.multiplier_token_pass_plus
        ));
    }
    out
}

pub fn plans_json(tier_id: &str) -> String {
    serde_json::to_string_pretty(&serde_json::json!({
        "source": vuse::SOURCE,
        "current": tier_id,
        "tiers": vuse::plans().iter().map(|p| serde_json::json!({
            "id": p.id,
            "name": p.name,
            "priceUsd": p.price_usd,
            "grantedUsd": p.granted_usd,
            "fiveHourFraction": p.five_hour_fraction,
            "fiveHourLimitUsd": p.five_hour_fraction.map(|f| f * p.granted_usd),
            "current": p.id == tier_id,
        })).collect::<Vec<_>>(),
        "models": vuse::models().iter().map(|m| serde_json::json!({
            "id": m.id,
            "name": m.name,
            "inputUsdPerM": m.input_usd_per_m,
            "cacheReadUsdPerM": m.cache_read_usd_per_m,
            "outputUsdPerM": m.output_usd_per_m,
            "multiplier": vuse::multiplier(m, "token-pass"),
            "multiplierPlus": vuse::multiplier(m, "token-pass-plus"),
        })).collect::<Vec<_>>(),
    }))
    .expect("json")
}

pub fn models_text(colour: bool) -> String {
    let _ = colour;
    let mut out = String::new();
    out.push_str("MODEL INPUT OUTPUT CACHE (USD per 1M)\n");
    for m in vuse::models() {
        out.push_str(&format!(
            "{} {} {} {}\n",
            m.id, m.input_usd_per_m, m.output_usd_per_m, m.cache_read_usd_per_m
        ));
    }
    out
}

pub fn models_json() -> String {
    serde_json::to_string_pretty(&serde_json::json!({
        "source": vuse::SOURCE,
        "unit": "USD per 1M tokens",
        "models": vuse::models().iter().map(|m| serde_json::json!({
            "id": m.id,
            "name": m.name,
            "inputUsdPerM": m.input_usd_per_m,
            "cacheReadUsdPerM": m.cache_read_usd_per_m,
            "outputUsdPerM": m.output_usd_per_m,
            "multiplier": vuse::multiplier(m, "token-pass"),
            "multiplierPlus": vuse::multiplier(m, "token-pass-plus"),
            "cacheWritePricedAt": "input",
        })).collect::<Vec<_>>(),
    }))
    .expect("json")
}
