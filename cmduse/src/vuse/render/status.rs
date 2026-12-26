// The status line: `statusline --json` for a machine consumer, and the `{key}`
// template for a prompt.
//
// The four short-window keys are null here for the same reason as in the
// dashboard JSON — this plan has no 5-hour and no weekly block, and a consumer
// must see absence rather than read `0%` off a window that does not exist.
use super::ink::Ink;
use super::view::{credits, server_pct, View};

pub fn statusline_json(view: &View) -> String {
    let meter = view.meter();
    let tier = view.catalog_tier();
    let w = meter.and_then(|m| m.window.clone());
    let five_spent = w
        .as_ref()
        .and_then(|x| if x.active { x.used_usd } else { None });
    let five_cap = w.as_ref().and_then(|x| x.limit_usd);
    let five_pct = w
        .as_ref()
        .and_then(|x| if x.active { x.used_pct } else { None });
    let granted = meter.and_then(|m| m.granted_usd);
    let remaining = meter.and_then(|m| m.remaining_usd);
    let month_spent = granted.zip(remaining).map(|(g, r)| (g - r).max(0.0));
    let month_pct = granted.zip(remaining).and_then(|(g, r)| {
        if g > 0.0 {
            Some(((g - r) / g * 1000.0).round() / 10.0)
        } else {
            None
        }
    });
    serde_json::to_string(&serde_json::json!({
        "plan": view.tier,
        "source": "vercel-token-pass",
        "period": view.period_label,
        "periodEnd": view.period_end_ms,
        "fiveHourSpent": five_spent,
        "fiveHourCap": five_cap,
        "fiveHourUsed": five_pct,
        "weeklySpent": serde_json::Value::Null,
        "weeklyCap": serde_json::Value::Null,
        "weeklyUsed": serde_json::Value::Null,
        "monthSpent": month_spent,
        "monthCap": granted.or_else(|| tier.map(|t| t.granted_usd)),
        "month_pct": month_pct,
        "month_pct_source": month_pct.map(|_| "server"),
        "monthlyRemaining": remaining,
        "localTurns": view.local().turns,
        "model": view.report.by_model.first().map(|r| r.id.clone()),
    }))
    .expect("json")
}

/// `vuse statusline`: cmduse's `{key}` template, resolved against this report.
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
            .map(|t| format!("{} credits", credits(t.granted_usd as u64)))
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
