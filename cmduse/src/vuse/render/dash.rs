// The dashboard frame.
//
// One `Frame`, one `render` call: the layout, the percentage rule, the gauge and
// the table widths all come from `crate::frame`, so this file only maps vuse's
// own state into it. Order is the argument. The server's percentage leads
// because it is the only measured figure; this machine's figures follow under a
// label that says what they are, so nothing here reads as a second meter. A
// percentage the source did not supply never appears at all — an absent meter is
// not `0%`.
use super::date_of;
use super::models::model_table;
use super::view::View;
use crate::frame::{render, Frame, PctSource, RenderOptions, Unit, WindowRow};
use cmduse_core::vuse;

/// The frame's wrap width, resolved the way every sibling resolves it:
/// `--width` (parsed once by the shared CLI), then the terminal's columns, then
/// `COLUMNS`, then 100. Always passed, colour or not: the frame wraps headline
/// cells atomically, and only a width-less frame falls through to the outer
/// `wrap_text`, which word-wraps `resets in 26d 2h` apart. The gauge stays
/// colour-gated on its own (`bar: view.colour`), so width is not the gauge's.
fn frame_width() -> Option<usize> {
    Some(crate::ocuse::render::resolved_width())
}

/// Countdown to an instant in epoch ms. `None` for an implausible value, which
/// the billing API uses as its "no instant" sentinel rather than a real boundary.
fn reset_in(at_ms: i64, now_ms: i64) -> Option<String> {
    (at_ms as f64 >= cmduse_core::wire::MIN_PLAUSIBLE_EPOCH_MS)
        .then(|| (at_ms - now_ms).max(0) as u64 / 1000)
        .map(cmduse_core::duration)
}

/// The dashboard drawn at `width`; `None` means no width is known, so nothing
/// wraps and no gauge is drawn. Tests pass a width to exercise both without a
/// terminal.
pub fn dashboard_at(view: &View, width: Option<usize>) -> String {
    let opts = RenderOptions {
        width: width.unwrap_or(0),
        colour: view.colour,
        ascii: false,
        bar_width: view.bar_width,
    };
    render(&frame(view), &opts)
}

/// The dashboard: one frame, wrapped at the width the CLI resolved.
pub fn dashboard(view: &View) -> String {
    dashboard_at(view, frame_width())
}

/// Map this run onto the neutral frame. Every field is what the source
/// publishes: the meter fills the month, the store fills the table.
pub fn frame(view: &View) -> Frame {
    let (table, hidden) = model_table(view);
    let meter = view.meter();
    let mut footnotes = Vec::new();
    if hidden > 0 {
        footnotes.push(format!("… {hidden} more models"));
    }
    footnotes.push("monthly reset UTC".into());
    if let Some(w) = meter.and_then(|m| m.window.clone()) {
        if let Some(r) = w.reset_at {
            footnotes.push(format!(
                "5-hour reset {}",
                cmduse_core::duration((r - view.now_ms).max(0) as u64 / 1000)
            ));
        }
    }
    footnotes.push("local estimate".into());
    if view.error().is_none() {
        if let Some(b) = meter.map(|m| m.gateway_balance_usd) {
            if b > 0.0 {
                footnotes.push(format!("AI Gateway balance ${b:.2}"));
            }
        }
    }
    Frame {
        title: "Vercel Token Pass".into(),
        plan: plan_label(view),
        period_end: view
            .period_end_ms
            .map(|ms| date_of(ms.div_euclid(86_400_000))),
        windows: windows(view),
        summary: Some(attribution(view)),
        table,
        footnotes,
        // The one failure the user must fix in another terminal; the frame
        // wraps it at word boundaries, so the command is never clipped.
        error: view.error().map(|why| format!("usage: {}", why.reason())),
    }
}

/// The tier a human reads, plus the period's own name when it was inferred:
/// a guessed boundary is never passed off as the plan's anniversary.
fn plan_label(view: &View) -> Option<String> {
    let name = view
        .catalog_tier()
        .map(|tier| tier.name.to_string())
        .or_else(|| (!view.tier.is_empty()).then(|| view.tier.to_string()))?;
    if view.period_inferred && !view.period_label.is_empty() {
        Some(format!("{name} · {}", view.period_label))
    } else {
        Some(name)
    }
}

/// The month is the only window this plan has. A window the payload grew is
/// surfaced beside it rather than dropped, and a window with no percentage is
/// never rendered as `0%`.
fn windows(view: &View) -> Vec<WindowRow> {
    let Some(meter) = view.meter() else {
        // No meter: no headline number at all. The reason is the error line.
        return Vec::new();
    };
    let tier = view.catalog_tier();
    let pct = (meter.used_pct * 10.0).round() / 10.0;
    // An unknown tier still prints the server's share, but no quota is invented
    // and no credit count is claimed: "(0)" would be a fabricated measurement.
    let headline = match (tier, view.server_usd_used()) {
        (Some(tier), Some(used)) => WindowRow {
            label: "Monthly".into(),
            used,
            cap: Some(tier.granted_usd),
            unit: Unit::Dollars,
            money: Some((used, tier.granted_usd)),
            pct: Some(pct),
            pct_source: PctSource::Server,
            reset: meter
                .reset_at
                .or(view.period_end_ms)
                .and_then(|at| reset_in(at, view.now_ms)),
            note: None,
            bar: view.colour,
        },
        _ => WindowRow {
            label: "Monthly".into(),
            pct: None,
            note: Some(format!("{pct}% used · quota unknown")),
            reset: meter
                .reset_at
                .or(view.period_end_ms)
                .and_then(|at| reset_in(at, view.now_ms)),
            ..WindowRow::default()
        },
    };
    let mut rows = vec![headline];
    if let Some(plan) = vuse::plan(view.tier) {
        if plan.id == "token-pass" {
            if let Some(w) = meter.window.clone() {
                let pct = w.used_pct.map(|p| (p * 10.0).round() / 10.0);
                rows.push(WindowRow {
                    label: "5h".into(),
                    used: w.used_usd.unwrap_or(0.0),
                    cap: w.limit_usd,
                    unit: Unit::Dollars,
                    money: None,
                    pct,
                    pct_source: PctSource::Server,
                    reset: w.reset_at.and_then(|at| reset_in(at, view.now_ms)),
                    note: if w.state == "idle" {
                        Some("idle".into())
                    } else {
                        None
                    },
                    bar: false,
                });
            }
        }
    }
    rows
}

/// This machine's own figures: turns and tokens, one source word.
///
/// No dollar amount at all. The server's usage value prints on the headline
/// from the window's own money pair, and a local price beside it would be a
/// second, disagreeing measurement: the provider publishes no cache rate, so
/// pricing a cache-heavy account at the input rate overstates it ~5×. Turns and
/// tokens are what the store actually recorded.
fn attribution(view: &View) -> String {
    let local = view.local();
    if local.turns == 0 {
        // No rows is not a zero spend: this machine recorded nothing, which is a
        // different statement from "the plan spent nothing".
        return "no local usage recorded for this plan".into();
    }
    let mut line = format!(
        "{} turns · {} tokens · local",
        local.turns,
        cmduse_core::compact(local.tokens),
    );
    if !local.unpriced.is_empty() {
        // A model with no published rate is named, never silently counted.
        line.push_str(&format!(" (unpriced: {})", local.unpriced.join(", ")));
    }
    line
}
