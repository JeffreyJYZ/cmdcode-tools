use super::date_of;
use super::view::{token_total, wire, View};
use crate::vuse::status::Unavailable;
use crate::vuse::store::Row;
use cmduse_core::vuse;

pub fn dashboard_json(view: &View) -> String {
    let local = view.local();
    let meter = view.meter();
    let plan_id = view.tier;
    let plan = vuse::plan(plan_id);
    let granted = meter.and_then(|m| m.granted_usd);
    let remaining = meter.and_then(|m| m.remaining_usd);
    let used_usd = granted.zip(remaining).map(|(g, r)| (g - r).max(0.0));
    let used_pct_server = granted.zip(remaining).and_then(|(g, r)| {
        if g > 0.0 {
            Some(((g - r) / g * 1000.0).round() / 10.0)
        } else {
            None
        }
    });
    let resets_at = meter.and_then(|m| m.reset_at);
    let window_json = meter.and_then(|m| m.window.as_ref()).map(|w| {
        serde_json::json!({
            "limitUsd": w.limit_usd,
            "usedUsd": w.used_usd,
            "usedPct": w.used_pct,
            "active": w.active,
            "startedAt": w.started_at,
            "resetAt": w.reset_at,
            "resetAtIso": w.reset_at_iso.clone(),
            "state": w.state,
        })
    });
    let gateway_balance = meter.map(|m| m.gateway_balance_usd).unwrap_or(0.0);
    let total_used = meter.map(|m| m.total_used_usd).unwrap_or(0.0);
    serde_json::to_string_pretty(&serde_json::json!({
        "source": vuse::SOURCE,
        "generatedAt": view.now_ms,
        "plan": plan_id,
        "planName": plan.map(|p| p.name),
        "planCost": plan.map(|p| serde_json::json!({"listUsd": p.price_usd, "grantedUsd": p.granted_usd})),
        "periodStart": view.period_start_ms,
        "periodStartAt": view.period_start_ms,
        "periodEnd": view.period_end_ms.map(|ms| date_of(ms.div_euclid(86_400_000))),
        "periodEndAt": view.period_end_ms,
        "periodLabel": view.period_label,
        "periodInferred": view.period_inferred,
        "meterSource": meter.is_some().then_some("server"),
        "meterError": view.error().map(Unavailable::reason),
        "meter": meter.map(|_| serde_json::json!({
            "grantedUsd": granted,
            "remainingUsd": remaining,
            "usedUsd": used_usd,
            "usedPct": used_pct_server,
            "resetsAt": resets_at,
            "resetsAtIso": meter.and_then(|m| m.resets_at_iso.clone()),
            "gatewayBalanceUsd": gateway_balance,
            "totalUsedUsd": total_used,
            "window": window_json,
        })),
        "summary": {
            "turns": local.turns,
            "tokens": local.tokens,
            "input": view.report.total.input,
            "output": view.report.total.output,
            "reasoning": view.report.total.reasoning,
            "cacheRead": view.report.total.cache_read,
            "cacheWrite": view.report.total.cache_write,
            "costUsd": local.usd,
            "listCostUsd": local.list_usd,
            "source": "local",
        },
        "models": view.report.by_model.iter().map(model_json).collect::<Vec<_>>(),
        "providers": view.report.providers,
        "sources": view.report.sources,
    }))
    .expect("json")
}

fn model_json(row: &Row) -> serde_json::Value {
    let priced =
        vuse::model(&row.id).and_then(|rate| vuse::price(&wire(&row.tokens), rate, "token-pass"));
    serde_json::json!({
        "id": row.id,
        "turns": row.tokens.turns,
        "tokens": token_total(&row.tokens),
        "input": row.tokens.input,
        "output": row.tokens.output,
        "reasoning": row.tokens.reasoning,
        "cacheRead": row.tokens.cache_read,
        "cacheWrite": row.tokens.cache_write,
        "costUsd": priced.as_ref().map(|p| p.allowance_usd),
        "listCostUsd": priced.as_ref().map(|p| p.list_usd),
        "lastSeenMs": row.last_seen_ms,
        "multiplier": vuse::model(&row.id).and_then(|m| vuse::multiplier(m, "token-pass")),
    })
}
