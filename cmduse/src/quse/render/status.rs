// The status line: `statusline --json` for a machine consumer, and the `{key}`
// template for a prompt.
//
// The four short-window keys are null here for the same reason as in the
// dashboard JSON — this plan has no 5-hour and no weekly block, and a consumer
// must see absence rather than read `0%` off a window that does not exist.
use super::ink::Ink;
use super::view::{credits, server_pct, View};
use cmduse_core::qwen;

pub fn statusline_json(view: &View) -> String {
    let meter = view.meter();
    let tier = view.catalog_tier();
    serde_json::to_string(&serde_json::json!({
        "plan": view.tier,
        "source": "qwencloud",
        "period": view.period_label,
        "periodEnd": view.period_end_ms,
        // Credits, the plan's own unit, from the server's own percentage — the
        // only measured figure on this plan.
        "monthSpent": view.server_credits_used(),
        "monthCap": tier.map(|t| t.credits),
        // No 5-hour and no weekly window exists on this plan: null, never 0.
        "fiveHourSpent": serde_json::Value::Null,
        "fiveHourCap": serde_json::Value::Null,
        "weeklySpent": serde_json::Value::Null,
        "weeklyCap": serde_json::Value::Null,
        "model": view.report.by_model.first().map(|r| r.id.clone()),
        // The server's own share and which source produced it. Null when the CLI
        // did not answer — an absent meter is not a 0% one.
        "month_pct": meter.map(|m| m.used_pct),
        "month_pct_source": meter.map(|_| "server"),
        // The aliases keep their cmduse meaning. `monthlyRemaining` is a credit
        // remainder only when the server gave a share and the tier is known.
        "fiveHourUsed": serde_json::Value::Null,
        "weeklyUsed": serde_json::Value::Null,
        "monthlyRemaining": meter
            .zip(tier)
            .map(|(m, t)| qwen::monthly_credits_used(m.remaining_pct, t.credits)),
        // Family extras: the plan's own unit and this machine's turn count. No
        // dollar key — a local price is an upper bound, not this figure.
        "creditsPerUsd": qwen::CREDITS_PER_USD,
        "localTurns": view.local().turns,
    }))
    .expect("json")
}

/// `quse statusline`: cmduse's `{key}` template, resolved against this report.
///
/// Placeholders (case-insensitive):
///   {plan} {period}            tier id / period label
///   {month} {month_pct} {month_bar}
///   {local} {local_turns}      this machine's USD estimate and turn count
///   {models}                   top model by tokens
///   {source}                   `server`, or `—` when no meter answered
///   | and newlines             literal separators
///
/// The 5-hour and weekly placeholders resolve to `—` rather than an empty string,
/// so a template written for a sibling binary can never print a window this plan
/// does not have as if it were zero.
pub fn statusline_template(
    view: &View,
    tpl: &str,
    colours: bool,
    ascii: bool,
    bar_width: usize,
) -> String {
    let ink = Ink::new(colours);
    let meter = view.meter();
    let local = view.local();
    let tier = view.catalog_tier();
    crate::report_render::render_template(tpl, |key| match key {
        "plan" => view.tier.to_string(),
        "period" => view.period_label.to_string(),
        "month" => tier
            .map(|t| format!("{} credits", credits(t.credits)))
            .unwrap_or_else(|| "—".into()),
        "month_pct" => meter
            .map(|m| format!("{}%", server_pct(m.used_pct)))
            .unwrap_or_else(|| "—".into()),
        "month_bar" => match meter {
            Some(m) => crate::report_render::bar(m.used_pct, bar_width, ascii, colours),
            None => String::new(),
        },
        "local" => ink.cyan_on(cmduse_core::money(local.usd)),
        "local_turns" => local.turns.to_string(),
        "models" => view
            .report
            .by_model
            .first()
            .map(|r| r.id.clone())
            .unwrap_or_else(|| "—".into()),
        "source" => {
            if meter.is_some() {
                "server".into()
            } else {
                "—".into()
            }
        }
        // The windows this plan does not have. A dash, never `0`.
        "five_hour" | "5h" | "five_hour_pct" | "5h_pct" | "five_hour_bar" | "5h_bar" | "weekly"
        | "wk" | "weekly_pct" | "wk_pct" | "weekly_bar" | "wk_bar" => "—".into(),
        _ => String::new(),
    })
}
