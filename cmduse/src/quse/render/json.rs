// `--json`: the machine projection, on the shared contract.
//
// The four short-window keys are **null, never `0`**: this plan has no 5-hour and
// no weekly window, so a consumer must read absence rather than an empty meter it
// would render as `0%` (rule 5). `usedPct` is the server's verbatim figure; every
// local number sits under one object and is labelled an estimate there.
use super::date_of;
use super::view::{token_total, wire, View};
use crate::quse::status::Unavailable;
use crate::quse::store::Row;
use cmduse_core::qwen;

pub fn dashboard_json(view: &View) -> String {
    let local = view.local();
    let meter = view.meter();
    let tier = view.catalog_tier();
    // The credits the server's own percentage implies. Derived from the server's
    // figure, never recomputed from this store's tokens (rule 1).
    let used_credits = meter
        .zip(tier)
        .map(|(m, t)| qwen::monthly_credits_used(m.used_pct, t.credits));
    serde_json::to_string_pretty(&serde_json::json!({
        "source": "qwencloud",
        "generatedAt": view.now_ms,
        "plan": view.tier,
        "planName": tier.map(|t| t.name),
        "periodStart": view.period_start_ms,
        "periodStartAt": view.period_start_ms,
        "periodEndAt": view.period_end_ms,
        "periodEnd": view.period_end_ms.map(|ms| date_of(ms.div_euclid(86_400_000))),
        // A guessed boundary is named, never passed off as the plan's own.
        "periodInferred": view.period_inferred,
        "periodLabel": view.period_label,
        // The plan's own unit, beside the dollars it is derived against. `total`
        // is null when no tier is known, never a guessed quota.
        "credits": {
            "used": used_credits,
            "total": tier.map(|t| t.credits),
            // Derived, not published: 45,000 credits against $112.50 of list
            // usage. Named here so a consumer never reads it as a vendor figure.
            "perUsd": qwen::CREDITS_PER_USD,
        },
        "usd": {
            // Both halves arrive from the server's own percentage, so `used / cap`
            // is a real share of the month. A locally priced figure never lands
            // here — see `usdUpperBound`, which says what it is.
            "used": view.server_usd_used(),
            "cap": view.usd_cap(),
            "source": "server",
        },
        // This machine's tokens priced on the published sheet. Kept under its own
        // name and labelled an upper bound: the provider publishes no cache rate,
        // so pricing cache reads at input overstated a cache-heavy account ~5× —
        // a number that must never sit beside the server's as if it were the same
        // measurement.
        "usdUpperBound": {
            "used": local.usd,
            "credits": local.credits,
            "label": "upper bound (cache at input rate)",
            "conservative": local.conservative,
            "source": "local estimate",
        },
        // The price paid for the subscription, a different dollar from either
        // figure above.
        "planCost": tier.map(|t| serde_json::json!({
            "listUsd": t.list_usd,
            "promoUsd": t.promo_usd,
            "usageValue": t.credits as f64 / qwen::CREDITS_PER_USD,
        })),
        // The server's meter, verbatim. Null when the CLI did not answer, with
        // the reason in `meterError` so a consumer can tell "no meter" from
        // "empty meter".
        "meter": meter.map(|m| serde_json::json!({
            "usedPct": m.used_pct,
            "remainingPct": m.remaining_pct,
            "status": m.status,
            "resetAt": m.reset_at,
            "periodStart": m.period_start,
            "periodEnd": m.period_end,
            "tier": m.tier,
            "tierName": m.tier_name,
        })),
        "meterError": view.error().map(Unavailable::reason),
        // Which figure the frame printed: the server's meter, or nothing.
        "meterSource": meter.is_some().then_some("server"),
        // This machine's attribution. Counts are what the store recorded; the
        // money lives in `usdUpperBound`, never here, so a consumer reading
        // `summary` cannot mistake a local estimate for the plan's meter.
        "summary": {
            "turns": local.turns,
            "tokens": local.tokens,
            "input": view.report.total.input,
            "output": view.report.total.output,
            "reasoning": view.report.total.reasoning,
            "cacheRead": view.report.total.cache_read,
            // null, never 0: the provider never reports a cache write.
            "cacheWrite": view.report.total.cache_write,
            "source": "local",
        },
        "unpriced": local.unpriced,
        "providers": view.report.providers,
        "sources": view.report.sources,
        "models": view.report.by_model.iter().map(model_json).collect::<Vec<_>>(),
    }))
    .expect("json")
}

/// One model row. `usdUpperBound` is null when no rate is published — a missing
/// rate is not `$0.00`, and a consumer must be able to tell the two apart. The
/// name says what the figure is: a local price with cache at input, never a
/// measurement.
fn model_json(row: &Row) -> serde_json::Value {
    let priced = qwen::model(&row.id).map(|rate| qwen::price(&wire(&row.tokens), rate, true));
    serde_json::json!({
        "id": row.id,
        "turns": row.tokens.turns,
        "tokens": token_total(&row.tokens),
        "input": row.tokens.input,
        "output": row.tokens.output,
        "reasoning": row.tokens.reasoning,
        "cacheRead": row.tokens.cache_read,
        "cacheWrite": row.tokens.cache_write,
        "usdUpperBound": priced.map(|p| p.usd),
        "creditsUpperBound": priced.map(|p| p.credits),
        "lastSeenMs": row.last_seen_ms,
    })
}
