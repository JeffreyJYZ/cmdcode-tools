// The dashboard frame.
//
// Order is the argument. The server's percentage leads because it is the only
// measured figure (rule 1); this machine's figures follow under a label that says
// what they are (rule 2), so nothing here reads as a second meter. A percentage
// the source did not supply never appears at all — an absent meter is not `0%`.
use super::date_of;
use super::ink::Ink;
use super::models::model_block;
use super::view::{credits, server_pct, View};
use crate::quse::status::Unavailable;

/// Indent that puts the bar under the percentage it draws.
const GAUGE_INDENT: usize = 2;
/// The widest bar this frame draws, whatever `-w/--bar-width` asked for — a bar
/// wider than the frame is what wrapped onto a row of its own.
const GAUGE_MAX: usize = 30;
/// Below this the row is dropped entirely rather than drawn as a stub.
const GAUGE_MIN: usize = 8;
/// Bytes one gauge glyph costs. `wrap_line` measures a row with `visible_bytes`
/// (lib.rs), not display columns, and both `━` and `╱` are three UTF-8 bytes —
/// so the bar is sized against that budget, or the wrapper wraps the very row it
/// was drawn to fit.
const GAUGE_BYTES_PER_GLYPH: usize = 3;
/// Frame width used when the terminal does not answer: wide enough for any bar
/// this module draws, so an unknown width never costs the row.
const GAUGE_DEFAULT_FRAME: usize = 100;

/// The frame's wrap width as the renderer can see it: the terminal's own columns,
/// else `COLUMNS`. `None` is "no answer", never zero columns.
///
/// Only reached when colour is on, so a piped or `--plain` frame never shells out
/// to `stty` for a row it will not draw.
fn frame_width() -> Option<usize> {
    crate::term_size()
        .map(|(_, cols)| cols)
        .filter(|&cols| cols > 0)
        .or_else(crate::columns_env)
}

/// The gauge on its own row, or `None` when there is no room to draw one.
///
/// Never appended to the meter line: the source word ends that line, and a bar
/// after it wrapped at the frame edge into a glyph row that read as garbage. The
/// bar shrinks to the frame and disappears below [`GAUGE_MIN`] instead of
/// emitting half a one. Colour-only — a plain frame has no bar at all.
pub(super) fn gauge_row(
    used_pct: f64,
    bar_width: usize,
    frame: Option<usize>,
    ink: &Ink,
) -> Option<String> {
    if !ink.colour {
        return None;
    }
    let room = frame
        .unwrap_or(GAUGE_DEFAULT_FRAME)
        .saturating_sub(GAUGE_INDENT)
        / GAUGE_BYTES_PER_GLYPH;
    let width = bar_width.min(GAUGE_MAX).min(room);
    if width < GAUGE_MIN {
        return None;
    }
    Some(format!(
        "{}{}{}{}",
        " ".repeat(GAUGE_INDENT),
        ink.for_pct(used_pct),
        crate::render::gauge(used_pct, 100.0, width),
        ink.reset,
    ))
}

/// The dashboard: one header line, the server's own share as the only headline
/// number, one attribution line, then the per-model table.
pub fn dashboard(view: &View) -> String {
    let ink = Ink::new(view.colour).width(view.bar_width);
    let mut out = String::from("QwenCloud");
    if let Some(tier) = view.catalog_tier() {
        out.push_str(&format!(" · {}", tier.name));
    } else if !view.tier.is_empty() {
        // A tier the catalogue does not know still names itself; it just cannot
        // print a quota it has no figure for.
        out.push_str(&format!(" · {}", view.tier));
    }
    if let Some(end) = view.period_end_ms {
        out.push_str(&format!(
            " · month ends {}",
            date_of(end.div_euclid(86_400_000))
        ));
    }
    // A period this module did not get from the server says so on the header, so
    // an inferred month is never read as the plan's own anniversary.
    if view.period_inferred && !view.period_label.is_empty() {
        out.push_str(&format!(" · {}", view.period_label));
    }
    out.push('\n');
    out.push_str(&meter_lines(view, &ink));
    out.push_str(&attribution_line(view, &ink));
    out.push_str(&model_block(view, &ink));
    out
}

/// Countdown to an instant in epoch ms. `None` for an implausible value, which
/// the billing API uses as its "no instant" sentinel rather than a real boundary.
fn reset_in(at_ms: i64, now_ms: i64) -> Option<String> {
    (at_ms as f64 >= cmduse_core::wire::MIN_PLAUSIBLE_EPOCH_MS)
        .then(|| (at_ms - now_ms).max(0) as u64 / 1000)
        .map(cmduse_core::duration)
}

/// The server's own meter, or the named reason there is none.
///
/// When the CLI answered this is the whole headline: `usedPct` verbatim, the
/// credits it implies (arithmetic on the server's own number, not a second
/// measurement), and the reset it published. When it did not answer, the reason
/// prints and **no percentage appears at all** — an unavailable meter has no share
/// to show, and `0%` would claim an empty quota (rules 1, 6).
fn meter_lines(view: &View, ink: &Ink) -> String {
    let Some(meter) = view.meter() else {
        let why = view
            .error()
            .map(Unavailable::reason)
            .unwrap_or_else(|| "no meter".into());
        let mut out = ink.dim_on(format!("usage: {why}"));
        // The one failure the user must fix in another terminal; the command is
        // the whole fix, so it is printed rather than described.
        if view.error().is_some_and(Unavailable::is_not_logged_in) {
            out.push('\n');
            out.push_str(&ink.dim_on("run `qwencloud auth login`".into()));
        }
        out.push('\n');
        return out;
    };

    // Every figure on this line is derived from the server's own percentage, so
    // the line has one source and its word is `server` (rules 1, 4).
    let tier = view.catalog_tier();
    let mut line = format!(
        "{}% of {} credits used",
        ink.cyan_on(server_pct(meter.used_pct)),
        tier.map(|t| credits(t.credits))
            .unwrap_or_else(|| "—".into())
    );
    // The share as an absolute count and as usage value. A tier this build does
    // not know still prints its percentage, just no quota.
    if let Some(used) = view.server_credits_used() {
        line.push_str(&format!(" ({})", credits(used.round() as u64)));
    }
    if let (Some(usd), Some(cap)) = (view.server_usd_used(), view.usd_cap()) {
        line.push_str(&format!(
            " · {} of {} used",
            cmduse_core::money(usd),
            cmduse_core::money(cap),
        ));
    }
    // `reset_at` absent means no countdown at all, never `reset now` (rule 6).
    if let Some(reset) = meter.reset_at.and_then(|at| reset_in(at, view.now_ms)) {
        line.push_str(&format!(" · resets in {reset}"));
    }
    // A plan the server does not call active still prints its own status, so
    // `pending` or `suspended` is visible instead of reading as normal.
    if !meter.status.is_empty() && meter.status != "active" {
        line.push_str(&format!(" · {}", meter.status));
    }
    // The share and the two figures derived from it are all the server's, so one
    // source word covers the line (rule 4). Nothing may follow it: a gauge glued
    // here wrapped at the frame edge and read as a stray glyph row under a
    // truncated-looking `server ━`.
    line.push_str(" · server");
    let mut out = ink.bold_on(line);
    out.push('\n');
    // The gauge draws the server's own share — the same number the line states,
    // never a second derivation. Its own row, colour-only by construction (a
    // piped frame has no `ink.colour`, so no bar and no `stty` call at all).
    if let Some(row) = gauge_row(meter.used_pct, ink.bar_width, frame_width(), ink) {
        out.push_str(&row);
        out.push('\n');
    }

    // A second window the plan grew is surfaced rather than dropped. Today the
    // payload carries `monthly` alone, so this renders nothing; a plan that gains
    // a weekly block shows it here, labelled, instead of vanishing from a reader
    // that only knows one window (rule 5).
    let extra: Vec<String> = meter
        .windows
        .iter()
        .filter(|w| w.kind != "monthly")
        .map(|w| {
            let mut piece = format!("{} {}%", w.kind, server_pct(w.used_pct));
            if let Some(reset) = w.reset_at.and_then(|at| reset_in(at, view.now_ms)) {
                piece.push_str(&format!(" (reset {reset})"));
            }
            piece
        })
        .collect();
    if !extra.is_empty() {
        out.push_str(&ink.dim_on(extra.join(" · ")));
        out.push('\n');
    }
    out
}

/// This machine's own figures: turns and tokens, and **no dollar amount**.
///
/// The dollars were removed on purpose. The provider publishes no cache rate, so
/// pricing a cache-heavy account at the input rate overstated it ~5× — a figure
/// beside the server's that looked like a second measurement while measuring
/// something else. Turns and tokens are what the store actually recorded; money
/// on this plan comes from the server's percentage and nowhere else.
fn attribution_line(view: &View, ink: &Ink) -> String {
    let local = view.local();
    if local.turns == 0 {
        // No rows is not a zero spend: this machine recorded nothing, which is a
        // different statement from "the plan spent nothing".
        return ink.dim_on("no local usage recorded for this plan".into()) + "\n";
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
    let mut out = ink.dim_on(line);
    out.push('\n');
    // A model with no published rate is never priced at a default; it is named.
    if !local.unpriced.is_empty() {
        out.push_str(&ink.dim_on(format!(
            "unpriced model{}: {}",
            if local.unpriced.len() == 1 { "" } else { "s" },
            local.unpriced.join(", ")
        )));
        out.push('\n');
    }
    out
}
