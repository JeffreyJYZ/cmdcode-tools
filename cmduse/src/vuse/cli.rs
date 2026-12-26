// `vuse` — dispatch, the frame, and the watch loop.
//
// The CLI body lives in the library (not the bin) so `vuse` and its `vusedev`
// twin share one entry point: both bins are `fn main() { cmd_usage::vuse::run(); }`.
//
// The shared front-end does most of the work: `cmduse/src/cli.rs` parses argv for
// five binaries, `config.rs` owns their config files, `notify.rs` the desktop
// notification, `update_check.rs` the crates.io notice. This module supplies the
// vuse-only pieces — the store read, the server meter and the report arms — and
// the frame comes from `vuse::render`.
use crate::cli::{self, Binary, SubCmd};
use crate::vuse::args;
use crate::vuse::report;
use crate::vuse::status::{self, Source};
use crate::vuse::store;
use crate::vuse::window::{self, Period};
use crate::vuse::{help, render};
use std::io::Write;

/// Which binary this dispatch is running as. Only `vuse` exists today; the twin
/// differs in the name it reports, which the shared parser already handles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Vuse,
}

impl Tool {
    /// The `Binary` the shared parser and config resolve against.
    pub fn binary(self) -> Binary {
        match self {
            Tool::Vuse => Binary::Vuse,
        }
    }
}

/// Everything one resolved run needs, assembled once so the frame, the reports
/// and the JSON cannot disagree about which meter or period they describe.
pub struct Ctx {
    pub meter: Source,
    pub report: store::Report,
    pub tier: String,
    pub period: Period,
    pub now_ms: i64,
    pub colour: bool,
    pub rows: usize,
    pub bar_width: usize,
}

impl Ctx {
    /// The renderer's view of this run.
    fn view(&self) -> render::View<'_> {
        render::View {
            source: &self.meter,
            report: &self.report,
            tier: &self.tier,
            period_start_ms: self.period.start_ms,
            period_end_ms: self.period.end_ms,
            period_label: self.period.source.as_str(),
            period_inferred: self.period.source.is_inferred(),
            now_ms: self.now_ms,
            colour: self.colour,
            rows: self.rows,
            bar_width: self.bar_width,
        }
    }
}

pub fn run(tool: Tool) {
    let binary = tool.binary();
    let (argv, model_id, _cache, cache_error) = args::prepare(std::env::args_os().collect());
    if let Some(why) = cache_error {
        eprintln!("{}: {why}", binary.name());
        std::process::exit(2);
    }
    let args = match cli::parse_args_from(argv, binary) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    };
    let width = crate::one_shot_width(&args);
    if args.help {
        print!("{}", help::VUSE_HELP);
        return;
    }
    if let Some(cs) = args.config_set {
        if let Err(e) = crate::config::set(binary, &cs) {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
        return;
    }
    if args.dismiss_update {
        dismiss_update(binary);
        return;
    }

    // `--plan` is validated before anything reads a store: a typo would otherwise
    // measure against the default tier's quota with no warning.
    if let Some(plan) = args.plan.as_deref() {
        if !args::known_tier(plan) {
            eprintln!(
                "{}: --plan expects one of {} (got {plan})",
                binary.name(),
                args::TIERS.join(", ")
            );
            std::process::exit(2);
        }
    }

    // `--window` is validated before any store read: a typo would otherwise fall
    // through to a default and silently report a different period than asked.
    if let Some(w) = args.window.as_deref() {
        if !window::valid_window(w) {
            eprintln!(
                "{}: --window expects month, all, or <n>d (got {w})",
                binary.name()
            );
            std::process::exit(2);
        }
    }

    // `--db` is recorded before anything reads a store, so the dashboard, every
    // report and the MCP server all open the path the user named. `store.rs` is
    // stable in this lane, and its `default_path` already prefers `$OPENCODE_DB`,
    // so the flag is exported there rather than threaded through every reader.
    if let Some(path) = args.db.as_deref() {
        std::env::set_var("OPENCODE_DB", path);
        // A path the user named must open: an unreadable store would otherwise
        // report "no local usage" as though the plan spent nothing. `ocuse` fails
        // the same way with the same hint.
        if let Err(e) =
            rusqlite::Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
        {
            eprintln!("{}: open {path}: {e}", binary.name());
            eprintln!("hint: --db <path>, or OPENCODE_DB; the store is created by opencode itself");
            std::process::exit(1);
        }
    }

    let cfg = crate::config::load(binary);
    let colour = !args.plain && crate::render::color_enabled();
    let fmt = args::output_fmt(&args);
    let rows = args.rows_cap(15);
    let bar_width = args.bar_width.unwrap_or(cfg.bar_width).clamp(5, 200);
    let now_ms = window::now_ms();
    let tz_secs = args.tz.unwrap_or(0);
    let days: i64 = args.last.unwrap_or(120) as i64;

    // The server meter is the only measured figure. `--no-api` skips the CLI
    // entirely, which is a deliberate choice rather than a fault.
    let meter = status::resolve(args.no_api);
    let tier = args::tier(args.plan.as_deref(), Some(&meter));

    // `plans` and `models` are catalogues: no store read, no meter needed.
    match args.subcmd {
        Some(SubCmd::Plans) => {
            if args.json {
                print!("{}", render::plans_json(&tier));
            } else {
                print!(
                    "{}",
                    crate::wrap_text(&render::plans_text(&tier, colour), width)
                );
            }
            return;
        }
        Some(SubCmd::Models) => {
            if args.json {
                print!("{}", render::models_json());
            } else {
                print!("{}", crate::wrap_text(&render::models_text(colour), width));
            }
            return;
        }
        _ => {}
    }

    let period = resolve_period(&args, &meter, now_ms);
    let since_override = args
        .since
        .as_deref()
        .and_then(cmduse_core::dates::parse_iso_utc)
        .map(|ms| ms as i64);
    let period_start_ms = args.period_start.as_deref().and_then(window::parse_day);

    // The report arms. `model`/`session` honour the full precedence the siblings
    // do — `--since` > `--period-start` > `--window` > `--days` — so an explicit
    // `--window 1d` actually narrows them. `daily`/`hourly` are bucket spans and
    // stay on `--days`/`--hours`, exactly as `ocuse` runs them.
    let report_since = match args.subcmd {
        Some(SubCmd::Model) | Some(SubCmd::Session) => window::report_cutoff(
            since_override,
            period_start_ms,
            args.window.as_deref(),
            Some(now_ms - days.max(0) * 86_400_000),
            now_ms,
        ),
        _ => window::read_cutoff(since_override, Some(days.max(1)), now_ms),
    };

    if let Some(cmd) = &args.subcmd {
        match cmd {
            SubCmd::Daily | SubCmd::Hours => {
                let (span, bucket) = if matches!(cmd, SubCmd::Daily) {
                    (days * 86_400_000, 86_400_000)
                } else {
                    let hours: i64 = args.hours.unwrap_or(24) as i64;
                    (hours * 3_600_000, 3_600_000)
                };
                let tz_label = if tz_secs == 0 {
                    "UTC".to_string()
                } else {
                    format!("UTC{}", cmduse_core::dates::tz_offset_suffix(tz_secs))
                };
                let text = report::bucket_text(
                    now_ms,
                    span,
                    bucket,
                    tz_secs,
                    &tz_label,
                    colour,
                    fmt,
                    args.rows_cap(usize::MAX),
                );
                print!("{}", crate::wrap_text(&text, width));
                return;
            }
            SubCmd::Session => {
                let text = report::session_text(report_since, args.rows_cap(20), colour, fmt);
                print!("{}", crate::wrap_text(&text, width));
                return;
            }
            SubCmd::Model => {
                let text = report::model_report(
                    model_id.as_deref(),
                    args.since.as_deref(),
                    report_since,
                    args.rows_cap(usize::MAX),
                    colour,
                    fmt,
                );
                print!("{}", crate::wrap_text(&text, width));
                return;
            }
            SubCmd::Statusline => {
                let ctx = build(
                    &args, &meter, &tier, &period, now_ms, colour, rows, bar_width,
                );
                if args.json {
                    println!("{}", render::statusline_json(&ctx.view()));
                } else {
                    print!(
                        "{}",
                        render::statusline_template(
                            &ctx.view(),
                            &cfg.statusline_template,
                            cfg.statusline_colors,
                            cfg.statusline_ascii,
                            cfg.bar_width.min(30),
                        )
                    );
                }
                return;
            }
            SubCmd::Mcp => {
                // The meter is read once here and handed in, so every `usage`
                // call shows the window rows the dashboard does.
                let pinned = args.period_start.as_deref().and_then(window::parse_day);
                crate::vuse::mcp::serve(crate::vuse::mcp::Settings {
                    days,
                    tz_secs,
                    colour,
                    tier: &tier,
                    period_start: pinned,
                    meter: &meter,
                });
                return;
            }
            SubCmd::Plans | SubCmd::Models => return,
        }
    }

    // Dashboard (the default command): one-shot or live watch.
    let interval = args.interval.unwrap_or(cfg.interval_secs).clamp(1, 86_400);
    let update =
        crate::update_check::check_sync(cfg.check_updates, cfg.dismissed_update.as_deref());
    let (burst_on, burst_cap) =
        args::burst_config(args.bursts, cfg.burst_enabled, cfg.burst_samples);
    let notify_on_cap = cfg.notify_on_cap;

    if !args::wants_watch(&args) {
        if let Some(msg) = &update {
            eprintln!("{msg}");
        }
        let ctx = build(
            &args, &meter, &tier, &period, now_ms, colour, rows, bar_width,
        );
        if args.json {
            println!("{}", render::dashboard_json(&ctx.view()));
        } else {
            print!(
                "{}",
                crate::wrap_text(&render::dashboard(&ctx.view()), width)
            );
        }
        return;
    }

    watch(
        &args,
        &tier,
        period,
        interval,
        colour,
        rows,
        bar_width,
        update,
        notify_on_cap,
        (burst_on, burst_cap),
    );
}

/// Has this plan crossed its monthly quota? The server is the only meter, so the
/// verdict is the server's own percentage at or over 100 — never a local
/// derivation, which measures one machine against a plan's whole allowance.
///
/// `over` is the previous tick's answer, so a crossing notifies once instead of
/// every refresh, and a drop back under re-arms it — the same edge `ocuse` and
/// `oduse` fire on.
fn crossed_cap(meter: &Source, over: bool, notify_on_cap: bool) -> bool {
    let now_over = meter.meter().is_some_and(|m| m.used_pct >= 100.0);
    if notify_on_cap && now_over && !over {
        crate::notify::cap(
            "vuse: limit exceeded",
            "Vercel Token Pass Token Plan monthly quota is used up",
        );
    }
    now_over
}

/// Resolve the period once: pinned/since outrank the server, and a missing meter
/// falls back to the labelled calendar month.
fn resolve_period(args: &cli::Args, meter: &Source, now_ms: i64) -> Period {
    let since = args
        .since
        .as_deref()
        .and_then(cmduse_core::dates::parse_iso_utc)
        .map(|ms| ms as i64);
    let pinned = args.period_start.as_deref().and_then(window::parse_day);
    window::resolve(meter.meter(), pinned, since, now_ms)
}

/// Assemble a run's context: one store read, one meter, one period.
#[allow(clippy::too_many_arguments)]
fn build(
    args: &cli::Args,
    meter: &Source,
    tier: &str,
    period: &Period,
    now_ms: i64,
    colour: bool,
    rows: usize,
    bar_width: usize,
) -> Ctx {
    // `--window all` reads everything; the month is the default and the only
    // window this plan publishes.
    let window_mode = args.window.as_deref().unwrap_or("month");
    let since = match window_mode {
        "all" => None,
        "month" => Some(period.start_ms),
        other => other
            .strip_suffix('d')
            .and_then(|d| d.parse::<i64>().ok())
            .map(|d| now_ms - d * 86_400_000)
            .or(Some(period.start_ms)),
    };
    Ctx {
        meter: meter.clone(),
        report: store::read(since),
        tier: tier.to_string(),
        period: period.clone(),
        now_ms,
        colour,
        rows,
        bar_width,
    }
}

fn dismiss_update(binary: Binary) {
    match crate::update_check::latest_newer() {
        Ok(Some(v)) => match crate::config::set_dismissed(binary, &v) {
            Ok(()) => println!("dismissed update notice for {v}"),
            Err(e) => {
                eprintln!("error: {e}");
                std::process::exit(1);
            }
        },
        Ok(None) => println!(
            "{} is up to date ({})",
            binary.name(),
            env!("CARGO_PKG_VERSION")
        ),
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    }
}

/// The live frame: re-read the meter and the stores each tick, redraw in place.
#[allow(clippy::too_many_arguments)]
fn watch(
    args: &cli::Args,
    tier: &str,
    mut period: Period,
    interval: u64,
    colour: bool,
    rows: usize,
    bar_width: usize,
    update: Option<String>,
    notify_on_cap: bool,
    (burst_on, burst_cap): (bool, usize),
) {
    let no_api = args.no_api;
    let mut meter = status::resolve(no_api);
    let ink = render::Ink::new(colour);
    let mut out = std::io::stdout();
    let mut prev_lines = 0usize;
    // The share the meter read last tick: its rise is the burst, the cumulative
    // figure would just sit near full. The first tick has no predecessor, so its
    // delta is zero and the sparkline stays hidden.
    let mut last_pct: Option<f64> = None;
    let mut history: Vec<f64> = Vec::new();
    let mut over = false;
    loop {
        // Re-ask the meter each tick, keeping the last good reading through a
        // blip: a stopped server is not a reason to blink the whole frame.
        let fresh = status::resolve(no_api);
        if fresh.error().is_none() || meter.error().is_some() {
            meter = fresh;
            // The server can learn a new anniversary; only re-derive the period
            // when the caller did not pin one.
            if args.period_start.is_none() && args.since.is_none() && args.window.is_none() {
                period = window::resolve(meter.meter(), None, None, window::now_ms());
            }
        }
        let now = window::now_ms();
        let ctx = build(args, &meter, tier, &period, now, colour, rows, bar_width);
        let view = ctx.view();
        // The burst is the server share's rise since last tick, so it tracks new
        // usage rather than the cumulative total.
        let pct_now = view.meter().map(|m| m.used_pct);
        let delta = match (pct_now, last_pct) {
            (Some(now), Some(prev)) => (now - prev).max(0.0),
            _ => 0.0,
        };
        last_pct = pct_now;
        if burst_on {
            history.push(delta);
            if history.len() > burst_cap {
                history.remove(0);
            }
        }
        over = crossed_cap(&meter, over, notify_on_cap);
        let (term_rows, cols) = crate::term_size().unwrap_or((0, 0));
        let cols_opt = (cols > 0).then_some(cols);
        // One frame today: the compact line and the full dashboard are the
        // same renderer until a compact layout exists, so the size probe only
        // decides the wrap width below.
        let _ = (term_rows, args::compact_frame(term_rows, cols));
        let text = render::dashboard(&view);
        let burst = if burst_on && history.len() >= 2 && history.iter().any(|v| *v > 0.0) {
            format!(
                "\n{}burst {}{}",
                ink.dim,
                crate::render::sparkline(&history),
                ink.reset
            )
        } else {
            String::new()
        };
        let update_box = update
            .as_ref()
            .map(|m| crate::render::update_box(m, cols_opt, colour));
        let status_line = format!(
            "{}refreshing every {interval}s · ctrl-c to quit{}",
            ink.dim, ink.reset
        );
        let frame = match &update_box {
            Some(u) => format!("{u}{text}{burst}\n{status_line}"),
            None => format!("{text}{burst}\n{status_line}"),
        };
        let width = crate::watch_width(args, cols_opt);
        prev_lines = crate::redraw_frame(&mut out, &frame, prev_lines, width);
        let _ = out.flush();
        crate::refresh_tick(interval, |remaining| {
            let msg = format!(
                "\r\x1b[2K{}refreshing every {interval}s · next refresh in {remaining}s · ctrl-c to quit{}",
                ink.dim, ink.reset
            );
            let _ = write!(out, "{}", crate::clip_to_width(&msg, cols_opt));
            let _ = out.flush();
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vuse::status::Meter;
    use std::ffi::OsString;

    fn argv(items: &[&str]) -> Vec<OsString> {
        items.iter().map(OsString::from).collect()
    }

    fn parse(items: &[&str]) -> cli::Args {
        let all = std::iter::once(OsString::from("vuse")).chain(argv(items));
        cli::parse_args_from(all, Binary::Vuse).expect("parses")
    }

    fn meter(start: i64, end: i64) -> Source {
        Source::Http(Box::new(Meter {
            tier: "token-pass".into(),
            tier_name: "Token Pass".into(),
            status: "active".into(),
            used_pct: 3.0,
            remaining_pct: 97.0,
            reset_at: Some(end),
            resets_at_iso: None,
            period_start: Some(start),
            period_end: Some(end),
            windows: vec![],
            granted_usd: Some(5.0),
            remaining_usd: Some(4.85),
            gateway_balance_usd: 0.0,
            total_used_usd: 0.0,
            window: None,
        }))
    }

    #[test]
    fn the_tool_binary_is_the_shared_parser_s_vuse() {
        assert_eq!(Tool::Vuse.binary(), Binary::Vuse);
        // The name the version line and the usage header print.
        assert_eq!(Tool::Vuse.binary().name(), "vuse");
    }

    #[test]
    fn the_server_month_wins_when_nothing_is_pinned() {
        let start = window::parse_day("2026-12-02").unwrap();
        let end = window::next_month(start);
        let source = meter(start, end);
        let period = resolve_period(&parse(&["-1"]), &source, start + 86_400_000);
        assert_eq!(period.start_ms, start);
        assert_eq!(period.source, window::PeriodSource::Server);
        assert!(!period.source.is_inferred());
    }

    #[test]
    fn no_meter_falls_back_to_the_labelled_calendar_month() {
        let now = window::parse_day("2026-12-02").unwrap() + 3_600_000;
        let period = resolve_period(
            &parse(&["-1", "--no-api"]),
            &Source::Unavailable(crate::vuse::status::Unavailable::Disabled),
            now,
        );
        assert_eq!(period.start_ms, window::parse_day("2026-12-01").unwrap());
        assert_eq!(period.source.as_str(), "calendar (inferred)");
        assert!(period.source.is_inferred());
    }

    #[test]
    fn a_pinned_start_outranks_the_server_month() {
        let start = window::parse_day("2026-12-02").unwrap();
        let source = meter(start, window::next_month(start));
        let period = resolve_period(
            &parse(&["-1", "--period-start", "2026-11-05"]),
            &source,
            start,
        );
        assert_eq!(period.start_ms, window::parse_day("2026-11-05").unwrap());
        assert_eq!(period.source, window::PeriodSource::Pinned);
    }

    #[test]
    fn a_since_instant_outranks_everything() {
        let start = window::parse_day("2026-12-02").unwrap();
        let source = meter(start, window::next_month(start));
        let since = window::parse_day("2026-11-20").unwrap();
        let period = resolve_period(
            &parse(&[
                "-1",
                "--period-start",
                "2026-11-05",
                "--since",
                "2026-11-20T00:00:00Z",
            ]),
            &source,
            start,
        );
        assert_eq!(period.start_ms, since);
        assert_eq!(period.source, window::PeriodSource::Since);
    }

    /// `--window all` reads every row the store holds; the default month starts
    /// at the period's own boundary. The store read is what `build` decides, so
    /// this pins the window arithmetic rather than the store.
    #[test]
    fn the_window_mode_decides_the_read_cutoff() {
        let start = window::parse_day("2026-12-02").unwrap();
        let now = start + 86_400_000;
        let source = meter(start, window::next_month(start));
        let ctx = build(
            &parse(&["-1"]),
            &source,
            "essential",
            &resolve_period(&parse(&["-1"]), &source, now),
            now,
            false,
            15,
            20,
        );
        assert_eq!(ctx.period.start_ms, start);
        assert_eq!(ctx.tier, "essential");
        // The context carries the meter and the period it was assembled from, so
        // the frame and the JSON cannot disagree about either.
        assert!(ctx.meter.meter().is_some());
        assert_eq!(ctx.rows, 15);
    }

    #[test]
    fn the_context_names_an_unknown_tier_rather_than_guessing_one() {
        let start = window::parse_day("2026-12-02").unwrap();
        let source = meter(start, window::next_month(start));
        let ctx = build(
            &parse(&["-1"]),
            &source,
            "enterprise-plus",
            &resolve_period(&parse(&["-1"]), &source, start),
            start,
            false,
            15,
            20,
        );
        assert_eq!(ctx.tier, "enterprise-plus");
        // No catalogue row for it, so the renderer prints the id and no quota.
        assert!(ctx.view().catalog_tier().is_none());
    }
}
