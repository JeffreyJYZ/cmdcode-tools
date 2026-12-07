use crate::api::{CreditsResp, SubData, UsageSummary};
use crate::frame::ModelRow as FrameModelRow;
use crate::frame::{self, Frame, ModelTable, PctSource, RenderOptions, Unit, WindowRow};
pub use cmduse_core::{compact, money, plan_monthly_cap, plan_name, PLANS};
use std::io::IsTerminal;
use std::sync::atomic::{AtomicBool, Ordering};

/// Colors unless `NO_COLOR` is set non-empty (no-color.org) or stdout is not a
/// terminal — piping a report must never leak SGR escapes.
pub fn color_enabled() -> bool {
    let no_color = std::env::var("NO_COLOR").is_ok_and(|v| !v.is_empty());
    !no_color && std::io::stdout().is_terminal()
}

pub const RESET: &str = "\x1b[0m";
pub const DIM: &str = "\x1b[2m";
pub const BOLD: &str = "\x1b[1m";
pub const GREEN: &str = "\x1b[32m";
pub const YELLOW: &str = "\x1b[33m";
pub const RED: &str = "\x1b[31m";
pub const CYAN: &str = "\x1b[36m";

pub fn color_for(pct: f64) -> &'static str {
    if pct >= 90.0 {
        RED
    } else if pct >= 70.0 {
        YELLOW
    } else {
        GREEN
    }
}

/// The gauge glyphs alone — no percentage label — for a caller that prints a
/// figure this helper cannot format: ARK's meter is the control plane's own
/// number, and `given_pct` must print `53`, never `53.0`.
pub fn gauge(used: f64, cap: f64, width: usize) -> String {
    let pct = if cap > 0.0 {
        (used / cap).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let filled = (pct * width as f64).round() as usize;
    format!(
        "{GREEN}{}{DIM}{}",
        "━".repeat(filled),
        "╱".repeat(width - filled)
    )
}

pub fn bar(used: f64, cap: f64, width: usize) -> String {
    let pct_val = if cap > 0.0 {
        (used / cap).clamp(0.0, 1.0) * 100.0
    } else {
        0.0
    };
    format!(
        "{}{pct_val:>5.1}%{} {}",
        color_for(pct_val),
        RESET,
        gauge(used, cap, width)
    )
}

pub fn rel_time(reset_at: Option<f64>, now: u64) -> String {
    // A sentinel that slipped in from a hand-built window is absence, not an
    // instant in 1970 (`rel_time` would say "resetting…" for it).
    cmduse_core::rel_time(cmduse_core::wire::plausible_reset(reset_at), Some(now))
}

/// Plan comparison table (mirrors the opencode plugin's plans table). The
/// current plan row is shown with a leading "*" and, when `colors`, in bold.
pub fn plans_table(current_plan_id: &str, colors: bool) -> String {
    // Empty id = plan unknown (no key/network): mark nothing rather than
    // falling through to plan_name("") == "Free" and bolding the wrong row.
    let mine = if current_plan_id.is_empty() {
        ""
    } else {
        plan_name(current_plan_id)
    };
    let (hl, rst) = if colors { (BOLD, RESET) } else { ("", "") };
    let mut o = format!(
        "{hl}{:<10} {:>8} {:>11} {:>8} {:>8}{rst}\n",
        "Plan", "Price", "Credits/mo", "5-hour", "Weekly"
    );
    for &(name, price, monthly, h5, wk) in PLANS {
        if name == mine {
            o.push_str(&format!(
                "{hl}*{:<9} {:>6}/mo {:>11} {:>8} {:>8}{rst}\n",
                name, price, monthly, h5, wk
            ));
        } else {
            o.push_str(&format!(
                " {:<9} {:>6}/mo {:>11} {:>8} {:>8}\n",
                name, price, monthly, h5, wk
            ));
        }
    }
    o.push_str("\nWindows throttle only included monthly credits; on-demand (`/extra`) credits are never throttled.\n");
    o
}

/// Plan table as JSON: array of {name, price, creditsMonthly, fiveHour, weekly, current}.
pub fn plans_json(current_plan_id: &str) -> String {
    let mine = if current_plan_id.is_empty() {
        ""
    } else {
        plan_name(current_plan_id)
    };
    let items: Vec<serde_json::Value> = PLANS
        .iter()
        .map(|(name, price, monthly, h5, wk)| {
            serde_json::json!({
                "name": name,
                "price": price,
                "creditsMonthly": monthly,
                "fiveHour": h5,
                "weekly": wk,
                "current": *name == mine,
            })
        })
        .collect();
    serde_json::Value::Array(items).to_string()
}

/// Machine-readable dashboard, one JSON object. Nested windows mirror the
/// CLI's own JSON (camelCase fields).
pub fn render_json(s: &Snapshot) -> String {
    use serde_json::{json, Value};

    fn win(w: &Option<crate::api::Window>) -> Value {
        match w {
            Some(w) => json!({
                "used": w.used,
                "cap": w.cap,
                "exceeded": w.exceeded,
                // A sentinel is absence: `resetAt: null` tells a consumer the
                // source never reported the instant, where `0` would look like
                // the epoch and count down to a reset that never happened.
                "resetAt": cmduse_core::wire::plausible_reset(w.reset_at),
            }),
            None => Value::Null,
        }
    }
    json!({
        "plan": plan_name(&s.sub.plan_id),
        "status": s.sub.status,
        // Where the figures come from, as the other two binaries name theirs
        // (`opencode.db`, `opencode`): here it is the account API.
        "source": "api",
        "periodEnd": s.sub.current_period_end.as_ref().map(|e| &e[..10.min(e.len())]),
        // Full period bounds in epoch ms, the same units as `resetAt`, so a
        // consumer can render the monthly window's resets countdown and elapsed
        // share without re-deriving them from a date. `periodEnd` stays the
        // display date, and `periodStart` is the family's name for the start
        // instant (`ocuse`/`arkuse` carry both that and `periodStartAt`).
        "periodStart": s.sub.current_period_start.as_deref().and_then(cmduse_core::dates::parse_iso_utc),
        "periodStartAt": s.sub.current_period_start.as_deref().and_then(cmduse_core::dates::parse_iso_utc),
        "periodEndAt": s.sub.current_period_end.as_deref().and_then(cmduse_core::dates::parse_iso_utc),
        "monthlyCredits": s.credits.credits.monthly_credits,
        "monthlyCap": plan_monthly_cap(&s.sub.plan_id),
        "purchasedCredits": s.credits.credits.purchased_credits,
        "freeCredits": s.credits.credits.free_credits,
        "fiveHour": win(&s.credits.window_limits.five_hour),
        "weekly": win(&s.credits.window_limits.weekly),
        "summary": {
            "requests": s.summary.total_count,
            "cost": s.summary.total_cost,
            "tokensIn": s.summary.total_tokens_in,
            "tokensOut": s.summary.total_tokens_out,
            "successRate": s.summary.success_rate,
        },
        "error": s.err,
    })
    .to_string()
}

/// Elapsed % of a rolling window (one decimal): window length = dur_secs,
/// ends at reset_at.
pub fn elapsed_pct(reset_at: Option<f64>, dur_secs: u64, now: u64) -> Option<f64> {
    cmduse_core::elapsed_pct(reset_at, dur_secs, Some(now))
}

/// `pro_rata`: also print the allowance consumed by this point in the window
/// (`cap × elapsed%`) as a "$X by now" segment. Monthly only — the rolling
/// windows' caps are throttles rather than budgets, so a pro-rata figure there
/// would read as a spend target.
pub fn window_line(
    label: &str,
    w: &crate::api::Window,
    now: u64,
    bar_width: usize,
    dur_secs: Option<u64>,
    pro_rata: bool,
) -> String {
    let flag = if w.exceeded {
        // Its own separator: the `resets in` segment may be absent, and the
        // flag must still read as a distinct clause either way.
        format!(" {RED}{BOLD}· LIMIT EXCEEDED{RESET}")
    } else {
        String::new()
    };
    // Field order is importance order: watch frames get clipped to the
    // terminal width from the right, so the actionable parts (limit flag,
    // pace warning) must sit before the informational elapsed share.
    // A sentinel (`resetAt: 0`) is absence here too: it cannot produce an
    // elapsed share or a pace ETA, so nothing derives from an instant the
    // source never reported.
    let reset_at = cmduse_core::wire::plausible_reset(w.reset_at);
    let elapsed = dur_secs.and_then(|d| elapsed_pct(reset_at, d, now));
    let thru = elapsed
        .map(|p| format!(" · {DIM}window {p:.1}% elapsed{RESET}"))
        .unwrap_or_default();
    let by_now = match (pro_rata, elapsed) {
        (true, Some(p)) => format!(" · {DIM}{} by now{RESET}", money(w.cap * p / 100.0)),
        _ => String::new(),
    };
    // burn-rate projection: spend rate over window elapsed time → when cap hits.
    // ponytail: assumes flat spend rate; bursty sessions shift the ETA.
    // upgrade: revisit if ETA misfires in practice (no server rate history yet).
    let pace = dur_secs
        .and_then(|d| {
            cmduse_core::pace_eta(reset_at, d, w.used, w.cap, now)
                .map(|secs| cmduse_core::duration(secs as u64))
        })
        .map(|eta| format!(" · {YELLOW}on pace to hit cap in {eta}{RESET}"))
        .unwrap_or_default();
    // No reported instant = no countdown. `rel_time(None, …)` would print
    // "unknown", which reads as a value the source never gave; the segment is
    // omitted instead, the same rule the compact line follows.
    let resets = reset_at
        .map(|_| format!("{DIM} · resets in {}", rel_time(reset_at, now)))
        .unwrap_or_default();
    format!(
        " {BOLD}{label:<8}{RESET} {} {DIM}{} / {}{resets}{flag}{pace}{thru}{by_now}{RESET}",
        bar(w.used, w.cap, bar_width),
        money(w.used),
        money(w.cap),
    )
}

/// Countdown to a reset instant in epoch ms from a clock in epoch ms. A window
/// already past its reset reads `now`, not a clamped zero and not a guessed
/// next boundary.
///
/// `None` means the source reported no instant — the frame then prints no
/// countdown at all. An implausible value (`0`, negative, before
/// [`cmduse_core::wire::MIN_PLAUSIBLE_EPOCH_MS`]) is that same absence: the
/// billing API uses `0` as its sentinel, and counting down to it would claim a
/// reset that never happened.
pub fn reset_countdown(reset_ms: Option<i64>, now_ms: i64) -> Option<String> {
    let reset_ms = reset_ms.filter(|ms| *ms as f64 >= cmduse_core::wire::MIN_PLAUSIBLE_EPOCH_MS)?;
    let secs = (reset_ms - now_ms).max(0) / 1000;
    Some(if secs > 0 {
        cmduse_core::duration(secs as u64)
    } else {
        "now".into()
    })
}

/// One local model row: what this machine recorded for a model in the period.
/// The Account API has no per-model dimension, so these come from the local
/// stores and are labelled as such wherever they print.
#[derive(Debug, Clone)]
pub struct ModelRow {
    pub id: String,
    pub requests: u64,
    /// Every token class, the same total the reports print.
    pub tokens: u64,
    pub spend: f64,
}

pub struct Snapshot {
    pub sub: SubData,
    pub credits: CreditsResp,
    pub summary: UsageSummary,
    pub now: u64,
    pub err: Option<String>,
    /// Per-model panel rendered from the local stores, the same source
    /// `cmduse model` reads. `ocuse` shows one on its dashboard, and parity is a
    /// standing rule; the Account API has no per-model dimension, so this block
    /// is a local subset and says so. Kept for `--verbose`, byte-for-byte.
    pub models: Option<String>,
    /// Structured form of the same local rows, for the compact dashboard.
    pub model_rows: Vec<ModelRow>,
}

/// Whether the full legacy dashboard is in force. `--verbose` (shared by all
/// four binaries) is parsed once before any render. Tests render the full layout
/// through `render` so the compatibility snapshot stays exercised; tests of the
/// default call `render_dashboard` directly.
static VERBOSE: AtomicBool = AtomicBool::new(cfg!(test));

/// Restore the full dashboard for this process. Called by the CLI when
/// `--verbose` is parsed; never writes a config or a file.
pub fn set_verbose(on: bool) {
    VERBOSE.store(on, Ordering::Relaxed);
}

/// One window built from the account API's own figures.
///
/// The percentage is arithmetic on the API's numbers, not a local measurement,
/// so the row's source is the account API (`server` in the frame) and the value
/// is rounded to one decimal here: the frame prints a server figure verbatim,
/// and the raw quotient would print sixteen digits. Source and value are set in
/// one constructor, so the word can never describe a different figure.
fn account_row(label: &str, w: &crate::api::Window, now_ms: i64, bar: bool) -> WindowRow {
    let pct = (w.cap > 0.0).then(|| ((w.used / w.cap * 100.0) * 10.0).round() / 10.0);
    WindowRow {
        label: label.into(),
        used: w.used,
        cap: Some(w.cap),
        unit: Unit::Dollars,
        // The unit is already dollars here; a second money pair would print the
        // same allowance twice.
        money: None,
        pct,
        pct_source: PctSource::Server,
        reset: reset_countdown(w.reset_at.map(|at| at as i64), now_ms),
        note: None,
        bar,
    }
}

/// The dashboard as data: one neutral frame the shared renderer draws. Every
/// field comes from the same snapshot the JSON emits, so the two can never
/// describe different meters.
pub(crate) fn dashboard_frame(s: &Snapshot, width: Option<usize>, colour: bool) -> Frame {
    let now_ms = s.now as i64 * 1000;
    let monthly_cap = plan_monthly_cap(&s.sub.plan_id).filter(|cap| *cap > 0.0);
    let period_reset = s
        .sub
        .current_period_end
        .as_deref()
        .and_then(cmduse_core::dates::parse_iso_utc)
        .and_then(|at| reset_countdown(Some(at as i64), now_ms));
    let mut windows: Vec<WindowRow> = Vec::new();
    let mut footnotes: Vec<String> = Vec::new();

    // A failed account call leaves stale windows unprinted rather than dressing
    // them up as current; the reason is the frame's error line.
    if s.err.is_none() {
        match monthly_cap {
            Some(cap) => {
                // The account's own monthly credit pool: used = cap - remaining,
                // reset = the subscription period end.
                let (w, _) = cmduse_core::monthly_window(
                    cap,
                    s.credits.credits.monthly_credits,
                    s.sub.current_period_start.as_deref(),
                    s.sub.current_period_end.as_deref(),
                );
                windows.push(account_row("Monthly", &w, now_ms, colour));
                // The pool's composition beside the share above: the remaining
                // monthly credits, what was purchased and what came free.
                footnotes.push(format!(
                    "credits {} monthly · {} purchased · {} free",
                    money(s.credits.credits.monthly_credits),
                    money(s.credits.credits.purchased_credits),
                    money(s.credits.credits.free_credits),
                ));
            }
            None => {
                // No published cap means no denominator; the account's remaining
                // credits print rather than a share that cannot be checked.
                windows.push(WindowRow {
                    label: "Monthly".into(),
                    cap: None,
                    unit: Unit::Dollars,
                    pct: None,
                    note: Some(format!(
                        "{} monthly credits remaining (account)",
                        money(s.credits.credits.monthly_credits)
                    )),
                    reset: period_reset,
                    ..WindowRow::default()
                });
            }
        }

        // The shorter windows behind the month, each with its own reset. A
        // window the account did not report is omitted, never printed as 0%.
        let mut any_short = false;
        for (label, window, name) in [
            ("5h", &s.credits.window_limits.five_hour, "5-hour"),
            ("wk", &s.credits.window_limits.weekly, "weekly"),
        ] {
            if let Some(w) = window {
                any_short = true;
                windows.push(account_row(label, w, now_ms, false));
                if w.exceeded {
                    footnotes.push(format!("{name} window over its cap"));
                }
            }
        }
        if !any_short {
            windows.push(WindowRow {
                label: "5h/wk".into(),
                note: Some("none on this plan (pay-as-you-go)".into()),
                ..WindowRow::default()
            });
        }
    }

    // This billing period, one line. The Monthly row above already states the
    // spend against the plan's pool, so the period's own cost and its share of
    // that pool are not repeated here: they measure the same money and read as
    // a second percentage beside the headline. Cells join as whole phrases, and
    // an optional one is dropped when the width cannot hold it.
    let summary = (s.err.is_none()).then(|| {
        let cells = [
            (
                true,
                format!("{} requests", compact(s.summary.total_count.unwrap_or(0))),
            ),
            (
                false,
                format!(
                    "{} in / {} out tokens",
                    compact(s.summary.total_tokens_in.unwrap_or(0)),
                    compact(s.summary.total_tokens_out.unwrap_or(0)),
                ),
            ),
            (
                true,
                format!("{:.0}% success", s.summary.success_rate.unwrap_or(0.0)),
            ),
        ];
        fit_cells(&cells, width)
    });

    // The per-model panel: this machine's sessions, the same rows `cmduse
    // model` prints. It is a local subset of the account and the title and the
    // footnote both say so; no account figure is repeated beside it.
    let (table, hidden) = local_model_table(s);
    if hidden > 0 {
        footnotes.push(format!("… {hidden} more models"));
    }
    if table.is_some() {
        footnotes.push("model rows are this machine's session logs".into());
    }
    footnotes.push("credit figures from the Command Code account API".into());

    Frame {
        title: "Command Code".into(),
        plan: (!s.sub.plan_id.is_empty()).then(|| plan_name(&s.sub.plan_id).to_string()),
        period_end: s
            .sub
            .current_period_end
            .as_deref()
            .map(|end| end[..10.min(end.len())].to_string()),
        windows,
        summary,
        table,
        footnotes,
        error: s.err.as_ref().map(|why| format!("usage API: {why}")),
    }
}

/// Join summary cells as whole phrases within `width`. With no width every cell
/// prints; with one, an optional cell is dropped rather than letting the frame
/// wrap the line mid-phrase (`21.2% of credits` alone on a row). Required cells
/// are never dropped: if they alone overflow, the frame's word wrapper handles
/// them.
fn fit_cells(cells: &[(bool, String)], width: Option<usize>) -> String {
    let join = |keep: &[bool]| {
        cells
            .iter()
            .zip(keep)
            .filter(|(_, kept)| **kept)
            .map(|((_, cell), _)| cell.clone())
            .collect::<Vec<_>>()
            .join(" · ")
    };
    let mut keep = vec![true; cells.len()];
    let Some(width) = width.filter(|w| *w > 0) else {
        return join(&keep);
    };
    while join(&keep).chars().count() > width {
        // Drop the last optional cell; a required one is never dropped.
        match keep
            .iter()
            .enumerate()
            .rev()
            .find(|(i, kept)| **kept && !cells[*i].0)
        {
            Some((i, _)) => keep[i] = false,
            None => break,
        }
    }
    join(&keep)
}

/// The per-model panel from this machine's stores: the columns `cmduse model`
/// prints, capped, plus the period total. The account API has no per-model
/// dimension, so the title says these rows are local; a row that rounds to
/// $0.00 is not data, and a fully empty panel is no table at all. Returns the
/// table and how many rows the cap hid.
fn local_model_table(s: &Snapshot) -> (Option<ModelTable>, usize) {
    let rows: Vec<&ModelRow> = s
        .model_rows
        .iter()
        .filter(|row| (row.spend * 100.0).round() >= 1.0)
        .collect();
    if rows.is_empty() {
        return (None, 0);
    }
    let mut table_rows: Vec<FrameModelRow> = rows
        .iter()
        .take(MODEL_ROWS)
        .map(|row| FrameModelRow {
            name: row.id.clone(),
            cells: vec![compact(row.requests), compact(row.tokens), money(row.spend)],
        })
        .collect();
    // The period total over every row, not only the ones the cap shows.
    table_rows.push(FrameModelRow {
        name: "TOTAL".into(),
        cells: vec![
            compact(rows.iter().map(|row| row.requests).sum()),
            compact(rows.iter().map(|row| row.tokens).sum()),
            money(rows.iter().map(|row| row.spend).sum()),
        ],
    });
    (
        Some(ModelTable {
            title: "By model (local sessions)".into(),
            columns: vec![
                "MODEL".into(),
                "REQS".into(),
                "TOKENS".into(),
                "COST".into(),
            ],
            rows: table_rows,
        }),
        rows.len().saturating_sub(MODEL_ROWS),
    )
}

/// The frame width: the shared CLI's `--width` first, then the terminal, then
/// `COLUMNS`, then 100. The CLI parses `--width` once and stores it on the
/// ocuse renderer, so reading it there keeps all five binaries on one decision
/// instead of each re-parsing argv.
fn dashboard_width() -> Option<usize> {
    Some(crate::ocuse::render::resolved_width())
}

/// The frame at a known width. Split from [`render_dashboard`] so a test can
/// exercise the gauge and the table's width rules without a terminal.
pub fn render_dashboard_at(
    s: &Snapshot,
    colour: bool,
    width: Option<usize>,
    bar_width: usize,
) -> String {
    frame::render(
        &dashboard_frame(s, width, colour),
        &RenderOptions {
            width: width.unwrap_or(0),
            colour,
            ascii: false,
            bar_width,
        },
    )
}

/// The default dashboard: the account's own figure leads, this machine's model
/// spend follows under a title that names it.
pub fn render_dashboard(s: &Snapshot, colour: bool, bar_width: usize) -> String {
    render_dashboard_at(s, colour, dashboard_width(), bar_width)
}

/// Rows shown in the compact per-model panel. `cmduse model` prints all; the
/// dashboard keeps the same short panel the legacy frame used.
pub const MODEL_ROWS: usize = 6;

/// Default dashboard for a coloured terminal; `--verbose` keeps the original
/// full layout byte-for-byte.
pub fn render(s: &Snapshot, bar_width: usize) -> String {
    if VERBOSE.load(Ordering::Relaxed) {
        render_verbose(s, bar_width)
    } else {
        render_dashboard(s, true, bar_width)
    }
}

/// Plain (no-SGR) path for scripts and pipes; `--verbose` keeps the original
/// full layout byte-for-byte.
pub fn render_plain(s: &Snapshot) -> String {
    if VERBOSE.load(Ordering::Relaxed) {
        render_plain_verbose(s)
    } else {
        // Colour off: the frame draws no gauge (the bar is colour-gated), so
        // the bar width is unused; the width still fits the summary's cells.
        render_dashboard(s, false, 0)
    }
}

pub fn render_verbose(s: &Snapshot, bar_width: usize) -> String {
    // error: single minimal frame. Don't render fake zero-data plan/credits
    // below it (was: "Free · —" with $0.00 everywhere on API failure).
    if let Some(e) = &s.err {
        return format!(
            "{BOLD}Command Code Usage{RESET} {DIM}· fetch failed{RESET}\n{RED}error:{RESET} {e}\n{DIM}retrying on next refresh{RESET}"
        );
    }
    let mut o = String::new();
    o.push_str(&format!(
        "{BOLD}Command Code Usage{RESET} {DIM}· {} · {}{RESET}\n",
        plan_name(&s.sub.plan_id),
        s.sub.status
    ));
    if let Some(end) = &s.sub.current_period_end {
        o.push_str(&format!(
            "{DIM}Period ends {}{RESET}\n",
            &end[..10.min(end.len())]
        ));
    }
    o.push('\n');

    let monthly_cap = plan_monthly_cap(&s.sub.plan_id);
    match monthly_cap {
        Some(cap) => {
            o.push_str(&format!(
                "{BOLD}Credits{RESET} {} / {} monthly · {} purchased · {} free\n",
                money(s.credits.credits.monthly_credits),
                money(cap),
                money(s.credits.credits.purchased_credits),
                money(s.credits.credits.free_credits),
            ));
        }
        None => {
            o.push_str(&format!(
                "{BOLD}Credits{RESET} {} monthly · {} purchased · {} free\n",
                money(s.credits.credits.monthly_credits),
                money(s.credits.credits.purchased_credits),
                money(s.credits.credits.free_credits),
            ));
        }
    }

    o.push_str(&format!("\n{BOLD}Usage windows{RESET}\n"));
    // Monthly: cap from plan table, used = cap - remaining monthly credits.
    // reset_at is the subscription period end parsed by cmduse-core, which
    // honors an explicit +HH:MM offset when present and reads UTC otherwise.
    if let Some(cap) = monthly_cap {
        let (w, dur) = cmduse_core::monthly_window(
            cap,
            s.credits.credits.monthly_credits,
            s.sub.current_period_start.as_deref(),
            s.sub.current_period_end.as_deref(),
        );
        o.push_str(&window_line("Monthly", &w, s.now, bar_width, dur, true));
        o.push('\n');
    }
    match (
        &s.credits.window_limits.five_hour,
        &s.credits.window_limits.weekly,
    ) {
        (Some(h5), Some(wk)) => {
            o.push_str(&window_line(
                "5-hour",
                h5,
                s.now,
                bar_width,
                Some(cmduse_core::FIVE_HOUR_SECS),
                false,
            ));
            o.push('\n');
            o.push_str(&window_line(
                "Weekly",
                wk,
                s.now,
                bar_width,
                Some(cmduse_core::WEEKLY_SECS),
                false,
            ));
            o.push('\n');
        }
        (None, None) => {
            o.push_str(&format!(" {DIM}none on this plan (pay-as-you-go){RESET}\n"));
        }
        (h5, wk) => {
            if let Some(w) = h5 {
                o.push_str(&window_line(
                    "5-hour",
                    w,
                    s.now,
                    bar_width,
                    Some(cmduse_core::FIVE_HOUR_SECS),
                    false,
                ));
                o.push('\n');
            }
            if let Some(w) = wk {
                o.push_str(&window_line(
                    "Weekly",
                    w,
                    s.now,
                    bar_width,
                    Some(cmduse_core::WEEKLY_SECS),
                    false,
                ));
                o.push('\n');
            }
        }
    }

    o.push_str(&format!("\n{BOLD}This billing period{RESET}\n"));
    // The dashboard's one period-wide share: how much of the plan's monthly
    // credit pool this period has eaten. Only a plan with a published cap has a
    // denominator, and the figure is computed here — so it keeps `pct`'s one
    // decimal rather than the server's whole percent.
    let credit_share = plan_monthly_cap(&s.sub.plan_id)
        .filter(|cap| *cap > 0.0)
        .map(|cap| {
            format!(
                " · {CYAN}{}{RESET} of credits",
                cmduse_core::pct(s.summary.total_cost.unwrap_or(0.0), cap)
            )
        })
        .unwrap_or_default();
    o.push_str(&format!(
        " Requests {CYAN}{}{RESET} · Cost {CYAN}{}{RESET} · Tokens {CYAN}{}{RESET} in / {CYAN}{}{RESET} out · Success {CYAN}{:.0}%{RESET}{credit_share}\n",
        compact(s.summary.total_count.unwrap_or(0)),
        money(s.summary.total_cost.unwrap_or(0.0)),
        compact(s.summary.total_tokens_in.unwrap_or(0)),
        compact(s.summary.total_tokens_out.unwrap_or(0)),
        s.summary.success_rate.unwrap_or(0.0),
    ));

    if let Some(models) = &s.models {
        o.push_str(models);
    }

    o
}

/// One-shot plain output (no ANSI colors), for scripts — the legacy layout.
pub fn render_plain_verbose(s: &Snapshot) -> String {
    if let Some(e) = &s.err {
        return format!("Command Code Usage · fetch failed\nerror: {e}\n");
    }
    let mut o = String::new();
    o.push_str(&format!(
        "Command Code Usage · {} · {}\n",
        plan_name(&s.sub.plan_id),
        s.sub.status
    ));
    if let Some(end) = &s.sub.current_period_end {
        o.push_str(&format!("Period ends {}\n", &end[..10.min(end.len())]));
    }
    let monthly_cap = plan_monthly_cap(&s.sub.plan_id);
    match monthly_cap {
        Some(cap) => o.push_str(&format!(
            "Credits: {} / {} monthly, {} purchased, {} free\n",
            money(s.credits.credits.monthly_credits),
            money(cap),
            money(s.credits.credits.purchased_credits),
            money(s.credits.credits.free_credits),
        )),
        None => o.push_str(&format!(
            "Credits: {} monthly, {} purchased, {} free\n",
            money(s.credits.credits.monthly_credits),
            money(s.credits.credits.purchased_credits),
            money(s.credits.credits.free_credits),
        )),
    }
    // Monthly allowance window (cap from the plan table, reset from the
    // subscription period) — same math as the colored dashboard.
    if let Some(cap) = monthly_cap {
        let (w, dur) = cmduse_core::monthly_window(
            cap,
            s.credits.credits.monthly_credits,
            s.sub.current_period_start.as_deref(),
            s.sub.current_period_end.as_deref(),
        );
        o.push_str(&plain_window_line("Monthly", &w, s.now, dur, true));
    }
    if let Some(w) = &s.credits.window_limits.five_hour {
        o.push_str(&plain_window_line(
            "5-hour",
            w,
            s.now,
            Some(cmduse_core::FIVE_HOUR_SECS),
            false,
        ));
    }
    if let Some(w) = &s.credits.window_limits.weekly {
        o.push_str(&plain_window_line(
            "Weekly",
            w,
            s.now,
            Some(cmduse_core::WEEKLY_SECS),
            false,
        ));
    }
    // The same period-wide share the coloured dashboard prints: this period's
    // cost against the plan's monthly credit pool, when the plan publishes one.
    let credit_share = plan_monthly_cap(&s.sub.plan_id)
        .filter(|cap| *cap > 0.0)
        .map(|cap| {
            format!(
                " · {} of credits",
                cmduse_core::pct(s.summary.total_cost.unwrap_or(0.0), cap)
            )
        })
        .unwrap_or_default();
    o.push_str(&format!(
        "Period: {} requests, {}, {} in/{} out tokens{credit_share}\n",
        s.summary.total_count.unwrap_or(0),
        money(s.summary.total_cost.unwrap_or(0.0)),
        compact(s.summary.total_tokens_in.unwrap_or(0)),
        compact(s.summary.total_tokens_out.unwrap_or(0)),
    ));
    if let Some(models) = &s.models {
        o.push_str(models);
    }
    o
}

/// One plain (no-SGR) window line: usage %, dollars, reset countdown, elapsed
/// share, the burn-rate pace warning, and (when `pro_rata`) the "$X by now"
/// allowance consumed at this point in the window. Mirrors `window_line`.
pub(crate) fn plain_window_line(
    label: &str,
    w: &crate::api::Window,
    now: u64,
    dur_secs: Option<u64>,
    pro_rata: bool,
) -> String {
    let pct = if w.cap > 0.0 {
        (w.used / w.cap * 1000.0).round() / 10.0
    } else {
        0.0
    };
    // A sentinel is absence, exactly as in the coloured renderer: no elapsed
    // share, no pro-rata figure and no pace ETA from an instant never given.
    let reset_at = cmduse_core::wire::plausible_reset(w.reset_at);
    let elapsed_pct_value = dur_secs.and_then(|d| elapsed_pct(reset_at, d, now));
    let elapsed = elapsed_pct_value
        .map(|p| format!(" · window {p:.1}% elapsed"))
        .unwrap_or_default();
    let by_now = match (pro_rata, elapsed_pct_value) {
        (true, Some(p)) => format!(" · {} by now", money(w.cap * p / 100.0)),
        _ => String::new(),
    };
    // burn-rate projection, same as the colored dashboard: flat-spend estimate
    // of when the cap is hit at the current rate.
    let pace = dur_secs
        .and_then(|d| {
            cmduse_core::pace_eta(reset_at, d, w.used, w.cap, now)
                .map(|secs| cmduse_core::duration(secs as u64))
        })
        .map(|eta| format!(" · on pace to hit cap in {eta}"))
        .unwrap_or_default();
    let flag = if w.exceeded { " · LIMIT EXCEEDED" } else { "" };
    // Same importance order as the colored renderer: clipped watch frames must
    // keep the flag and the pace warning before the elapsed share. A window
    // with no reported instant prints no "resets in" segment at all.
    let resets = reset_at
        .map(|_| format!(" · resets in {}", rel_time(reset_at, now)))
        .unwrap_or_default();
    format!(
        "{label}: {pct:.1}% ({} / {}){resets}{flag}{pace}{elapsed}{by_now}\n",
        money(w.used),
        money(w.cap),
    )
}

/// ASCII cost trend: 8-point sparkline, last `cap` samples of $ spent.
pub fn sparkline(history: &[f64]) -> String {
    const BARS: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    if history.len() < 2 {
        return String::new();
    }
    let max = history.iter().cloned().fold(0.0_f64, f64::max);
    if max <= 0.0 {
        return "▁".repeat(history.len());
    }
    // any nonzero activity gets a visible bar; otherwise a 0.02 delta next
    // to an old 0.50 spike rounds to zero and looks dead
    history
        .iter()
        .map(|v| {
            let idx = (v / max * 7.0).round() as usize;
            BARS[idx.max(if *v > 0.0 { 1 } else { 0 })]
        })
        .collect()
}

/// Char-safe greedy word wrap; overlong words are hard-split. `w` is the
/// inner content width in characters.
fn wrap_chars(s: &str, w: usize) -> Vec<String> {
    if w == 0 {
        return vec![s.to_string()];
    }
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut cur_len = 0usize;
    for word in s.split(' ') {
        let mut word = word;
        if cur_len > 0 && cur_len + 1 + word.chars().count() > w {
            out.push(std::mem::take(&mut cur));
            cur_len = 0;
        }
        while word.chars().count() > w {
            let split = word
                .char_indices()
                .nth(w)
                .map(|(i, _)| i)
                .unwrap_or(word.len());
            let (head, tail) = word.split_at(split);
            if cur_len > 0 {
                out.push(std::mem::take(&mut cur));
                cur_len = 0;
            }
            out.push(head.to_string());
            word = tail;
        }
        if cur_len > 0 {
            cur.push(' ');
            cur_len += 1;
        }
        cur.push_str(word);
        cur_len += word.chars().count();
    }
    if cur_len > 0 {
        out.push(cur);
    }
    if out.is_empty() {
        out.push(String::new());
    }
    out
}

/// Boxed update notice for the watch frame. Wraps to the terminal width and
/// colours the whole box yellow when `colors`.
pub fn update_box(msg: &str, cols: Option<usize>, colors: bool) -> String {
    let msg_len = msg.chars().count();
    let max_inner = cols.map_or(msg_len, |c| c.saturating_sub(4).max(8));
    let inner = msg_len.min(max_inner).max(8);
    let bar = "─".repeat(inner + 2);
    let (hl, rst) = if colors { (YELLOW, RESET) } else { ("", "") };
    let mut out = format!("{hl}╭{bar}╮{rst}\n");
    for chunk in wrap_chars(msg, inner) {
        let body = format!("{chunk:<inner$}");
        out.push_str(&format!("{hl}│ {body} │{rst}\n"));
    }
    out.push_str(&format!("{hl}╰{bar}╯{rst}\n"));
    out
}
