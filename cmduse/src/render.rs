use crate::api::{CreditsResp, SubData, UsageSummary};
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

/// One compact windows line: every window the source publishes, each labelled,
/// each with its own reset when the source gave one. The caller owns the labels
/// and the percentages' precision; no slot is filled with a guessed window or a
/// derived reset. `5h 3% (reset 2h 31m) · wk 59% (reset 3d)` is the register.
pub fn windows_line(parts: &[(&str, String, Option<String>)]) -> String {
    parts
        .iter()
        .map(|(label, pct, reset)| match reset {
            Some(reset) => format!("{label} {pct} (reset {reset})"),
            None => format!("{label} {pct}"),
        })
        .collect::<Vec<_>>()
        .join(" · ")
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

/// One local model row for the compact dashboard. The Account API has no
/// per-model dimension, so these come from this machine's sessions; no limit is
/// published for one, so the `LIMIT`/`LOCAL` cells stay blank.
#[derive(Debug, Clone)]
pub struct ModelRow {
    pub id: String,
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

/// The compact default: the Account API's own totals lead. A table appears
/// only when this machine actually recorded model spend; its header names the
/// source, and no column is printed that the API cannot fill. Fields are
/// single-space separated so `wrap_text` wraps an overlong id, never clips it.
pub fn render_dashboard(s: &Snapshot, colour: bool) -> String {
    let mut out = String::from("Command Code");
    if !s.sub.plan_id.is_empty() {
        out.push_str(&format!(" · {}", plan_name(&s.sub.plan_id)));
    }
    if let Some(end) = &s.sub.current_period_end {
        out.push_str(&format!(", ends {}", &end[..10.min(end.len())]));
    }
    out.push('\n');

    // The account's own monthly credit pool is this binary's authoritative
    // figure. No server publishes a percentage here, so none is invented: the
    // used dollar pair comes from the API's remaining credits against the
    // plan's published cap, under a name that says exactly what it is.
    let period_end_ms = s
        .sub
        .current_period_end
        .as_deref()
        .and_then(cmduse_core::dates::parse_iso_utc)
        .map(|ms| ms as i64);
    let cap = plan_monthly_cap(&s.sub.plan_id).filter(|cap| *cap > 0.0);
    if let Some(why) = &s.err {
        out.push_str(&paint(format!("usage API: {why}"), colour, DIM));
        out.push('\n');
    } else if let Some(cap) = cap {
        let used = (cap - s.credits.credits.monthly_credits).max(0.0);
        let mut head = format!(
            "{} of {} monthly credits used (account)",
            money(used),
            money(cap)
        );
        if let Some(secs) = period_end_ms.map(|at| (at - s.now as i64 * 1000).max(0) / 1000) {
            if secs > 0 {
                head.push_str(&format!(
                    " · resets in {}",
                    cmduse_core::duration(secs as u64)
                ));
            }
        }
        out.push_str(&paint(head, colour, CYAN));
        out.push('\n');
    } else {
        // No published cap means no denominator; print the account's remaining
        // credits rather than a share that cannot be checked.
        out.push_str(&paint(
            format!(
                "{} monthly credits remaining (account)",
                money(s.credits.credits.monthly_credits)
            ),
            colour,
            CYAN,
        ));
        out.push('\n');
    }

    // The shorter windows behind the headline. The month already owns the line
    // above with its own reset, so repeating it here would print one figure
    // twice. A failed account call leaves stale windows unprinted rather than
    // dressing them up as current. No bars, no pace and no explanation of absent
    // windows.
    if s.err.is_none() {
        let now_ms = s.now as i64 * 1000;
        let mut parts: Vec<(&str, String, Option<String>)> = Vec::new();
        for (label, window) in [
            ("5h", &s.credits.window_limits.five_hour),
            ("wk", &s.credits.window_limits.weekly),
        ] {
            if let Some(window) = window.as_ref().filter(|w| w.cap > 0.0) {
                parts.push((
                    label,
                    cmduse_core::pct(window.used, window.cap),
                    reset_countdown(window.reset_at.map(|at| at as i64), now_ms),
                ));
            }
        }
        if !parts.is_empty() {
            out.push_str(&paint(windows_line(&parts), colour, DIM));
            out.push('\n');
        }
    }

    // The account API has no per-model dimension, so this table is this
    // machine's sessions and the header says so. A row whose spend rounds to
    // $0.00 is not data: printing it would read as money vanishing against the
    // account line above. With no rows there is no table and no explanation.
    let rows: Vec<&ModelRow> = s
        .model_rows
        .iter()
        .filter(|row| (row.spend * 100.0).round() >= 1.0)
        .collect();
    if !rows.is_empty() {
        out.push('\n');
        out.push_str("MODEL SPEND (local sessions)\n");
        for row in rows.iter().take(MODEL_ROWS) {
            out.push_str(&format!(
                "{} {}\n",
                row.id,
                paint(money(row.spend), colour, CYAN)
            ));
        }
        // The only gap this source can have is account-wide versus this
        // machine: another harness or another machine spent the rest. There
        // are no per-model limits here that could move, so no limit-change
        // cause belongs on this line.
        let local: f64 = rows.iter().map(|row| row.spend).sum();
        if let Some(account) = s.summary.total_cost.filter(|cost| *cost > 0.0) {
            if (account - local).abs() > 0.01 {
                out.push_str(&paint(
                    format!(
                        "account {} vs {} from this store's sessions — usage outside this store (another harness or machine)",
                        money(account),
                        money(local)
                    ),
                    colour,
                    DIM,
                ));
                out.push('\n');
            }
        }
    }
    out
}

fn paint(text: impl Into<String>, colour: bool, code: &str) -> String {
    let text = text.into();
    if colour {
        format!("{code}{text}{RESET}")
    } else {
        text
    }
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
        render_dashboard(s, true)
    }
}

/// Plain (no-SGR) path for scripts and pipes; `--verbose` keeps the original
/// full layout byte-for-byte.
pub fn render_plain(s: &Snapshot) -> String {
    if VERBOSE.load(Ordering::Relaxed) {
        render_plain_verbose(s)
    } else {
        render_dashboard(s, false)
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
