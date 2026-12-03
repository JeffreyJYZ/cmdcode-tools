// ocuse — OpenCode Go/Zen usage, same CLI shape as cmduse.
//
// Data: opencode's own store (read-only), OpenCode Go's own usage endpoint when
// the account carries a Go key — the meters opencode.ai/console shows, see
// `ocuse::api` — and the generated docs catalogue.
//
// The front-end is the shared one: `cmduse/src/cli.rs` parses argv for both
// binaries, `config.rs` owns both config files, `notify.rs` the desktop
// notification, `update_check.rs` the crates.io notice. ocuse only supplies its
// own source (the store) and its own renderers.
//
// Lives in the library (not the bin) so `ocuse` and its `ocusedev` twin share
// one entry point: both bins are `fn main() { cmd_usage::ocuse::run(); }`.
use crate::cli::{self, Binary, SubCmd};
use crate::ocuse::window;
use crate::ocuse::{api, db, mcp, render, zen};
use crate::report_render::Fmt;
use std::collections::HashSet;
use std::ffi::OsString;
use std::io::Write;

/// `YYYY-MM-DD` -> epoch ms at 00:00 UTC, via the same civil helpers the window
/// module uses (no date dependency).
fn parse_day(value: &str) -> Option<i64> {
    let mut parts = value.split('-');
    let y: i64 = parts.next()?.parse().ok()?;
    let m: i64 = parts.next()?.parse().ok()?;
    let d: i64 = parts.next()?.parse().ok()?;
    (1..=12).contains(&m).then_some(())?;
    (1..=31).contains(&d).then_some(())?;
    Some(window::days_from_civil(y, m, d) * 86_400_000)
}

/// Flags whose value is the next argv token (mirrors the shared parser). Used
/// only to locate ocuse's `model <id>` positional before it parses.
const VALUE_FLAGS: &[&str] = &[
    "-i",
    "--interval",
    "-w",
    "--bar-width",
    "-b",
    "--bursts",
    "--days",
    "--last",
    "-l",
    "--since",
    "--hours",
    "--tz",
    "--db",
    "--plan",
    "--window",
    "--period-start",
    "--rows",
];

/// The catalogue flags. They are lifted out of argv rather than added to the
/// shared parser: that parser is cmduse's first, and cmduse has no catalogue of
/// its own to point at another source.
#[derive(Debug, Default)]
struct CatalogueFlags {
    /// `--no-catalog`: the baked `core/zen.json`, never the network or a cache.
    no_catalog: bool,
    /// `--cache <dur>`; `None` keeps the default 6h TTL.
    ttl_secs: Option<u64>,
    /// A `--cache` value that is not a duration — reported before anything runs.
    error: Option<String>,
}

impl CatalogueFlags {
    fn options(&self) -> crate::ocuse::catalogue::Options {
        let mut opts = crate::ocuse::catalogue::Options {
            no_catalog: self.no_catalog,
            ..Default::default()
        };
        if let Some(ttl) = self.ttl_secs {
            opts.ttl_secs = ttl;
        }
        opts
    }
}

/// Drop `--no-catalog` and `--cache <dur>` from argv, remembering both.
fn lift_catalogue_flags(argv: Vec<OsString>) -> (Vec<OsString>, CatalogueFlags) {
    let mut flags = CatalogueFlags::default();
    let mut kept: Vec<OsString> = Vec::with_capacity(argv.len());
    let mut iter = argv.into_iter();
    while let Some(arg) = iter.next() {
        let text = arg.to_string_lossy().into_owned();
        if text == "--no-catalog" {
            flags.no_catalog = true;
            continue;
        }
        if text != "--cache" && !text.starts_with("--cache=") {
            kept.push(arg);
            continue;
        }
        let value = match text.strip_prefix("--cache=") {
            Some(value) => value.to_string(),
            None => match iter.next() {
                Some(value) => value.to_string_lossy().into_owned(),
                None => {
                    flags.error = Some("--cache needs a duration (0, 30s, 15m, 6h, 1d)".into());
                    continue;
                }
            },
        };
        match parse_duration(&value) {
            Some(ttl) => flags.ttl_secs = Some(ttl),
            None => {
                flags.error = Some(format!(
                    "--cache expects 0, 30s, 15m, 6h or 1d (got '{value}')"
                ))
            }
        }
    }
    (kept, flags)
}

/// `0` / `30s` / `15m` / `6h` / `1d`, or a bare count of seconds.
fn parse_duration(text: &str) -> Option<u64> {
    let text = text.trim();
    let (digits, scale) = match text.chars().last()? {
        's' => (text.get(..text.len() - 1)?, 1),
        'm' => (text.get(..text.len() - 1)?, 60),
        'h' => (text.get(..text.len() - 1)?, 3_600),
        'd' => (text.get(..text.len() - 1)?, 86_400),
        _ => (text, 1),
    };
    digits.parse::<u64>().ok().map(|count| count * scale)
}

/// argv -> (what the shared parser sees, the `model` id, the catalogue flags).
fn prepare(argv: Vec<OsString>) -> (Vec<OsString>, Option<String>, CatalogueFlags) {
    let (argv, flags) = lift_catalogue_flags(argv);
    let (argv, model_id) = split_model_id(argv);
    (argv, model_id, flags)
}

/// ocuse's `model` command takes an optional model id, which is a plain
/// positional; the shared parser (written for cmduse, whose `model` takes none)
/// rejects a stray positional. Pull the id out first so `ocuse model <id>`
/// keeps working — the rest of argv parses exactly as the shared parser does.
fn split_model_id(argv: Vec<OsString>) -> (Vec<OsString>, Option<String>) {
    let strs: Vec<String> = argv
        .iter()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    let mut drop_at = None;
    let mut skip_value = false;
    let mut after_model = false;
    for (i, tok) in strs.iter().enumerate() {
        if skip_value {
            skip_value = false;
            continue;
        }
        if tok.starts_with('-') {
            // `--flag=value` carries its own value; `-w40` is attached, not a
            // separate token. Only the bare value flags consume the next token.
            if VALUE_FLAGS.contains(&tok.as_str()) {
                skip_value = true;
            }
            continue;
        }
        if after_model {
            drop_at = Some(i);
            break;
        }
        after_model = tok == "model";
    }
    let id = drop_at.map(|i| strs[i].clone());
    let argv = argv
        .into_iter()
        .enumerate()
        .filter(|(i, _)| Some(*i) != drop_at)
        .map(|(_, a)| a)
        .collect();
    (argv, id)
}

/// ocuse-only catalogue flags. They are lifted from argv in this file rather
/// than parsed by the shared parser (`cli.rs` is cmduse's), so their help cannot
/// live in `OCUSE_HELP`; printed right after it, so no flag is undocumented.
const CATALOGUE_HELP: &str = "\
Catalogue (ocuse only; live from GET /zen/go/v1/models, 6h disk cache):
      --no-catalog      Use only the catalogue baked into the binary
      --cache <dur>     Catalogue cache TTL: 0 (off), 30s, 15m, 6h (default), 1d
";

/// The live watch loop is the default command, but `-1`/`--once` and `--json`
/// both want a single frame printed and an exit. A bare `--json` used to fall
/// into the loop and print no JSON at all, so it is one-shot too.
fn wants_watch(args: &cli::Args) -> bool {
    !args.once && !args.json
}

/// cmduse's small-terminal rule: one clipped line instead of the full frame.
fn compact_frame(rows: usize, cols: usize) -> bool {
    cols > 0 && (rows < 16 || cols < 40)
}

/// Spend-burst sparkline derivation, identical to cmduse's `lib.rs`: a CLI
/// `-b/--bursts` turns it on for the run; otherwise it follows the config flag.
/// The cap is the CLI value, else the config sample count, clamped 5–240.
fn burst_config(bursts: Option<usize>, enabled: bool, samples: usize) -> (bool, usize) {
    let on = bursts.is_some() || enabled;
    let cap = if on {
        bursts.or(Some(samples)).unwrap_or(40).clamp(5, 240)
    } else {
        0
    };
    (on, cap)
}

/// Report output format, mirroring cmduse's (`--json` / `--csv` / table).
fn output_fmt(args: &cli::Args) -> Fmt {
    if args.json {
        Fmt::Json
    } else if args.csv {
        Fmt::Csv
    } else {
        Fmt::Table
    }
}

/// The period's end (epoch ms), resolved from the report's own resolved start so
/// an inferred anniversary gets one too. `--window all` has no boundary (`None`);
/// an `<n>d` window ends n days after it started; every other mode — the calendar
/// month, `--period-start`, an inferred anniversary — runs to the same
/// day-of-month next month. The rolling 5h/weekly windows never carry an end:
/// they have no real reset (see `render_text`).
fn period_end(report: &window::Report, window_mode: &str, inferred: bool) -> Option<i64> {
    // Inference pins the start itself, so it outranks the window mode.
    if inferred {
        return Some(window::next_month(report.since_ms));
    }
    if window_mode == "all" {
        None
    } else if let Some(d) = window_mode
        .strip_suffix('d')
        .and_then(|v| v.parse::<i64>().ok())
    {
        Some(report.since_ms + d * 86_400_000)
    } else {
        Some(window::next_month(report.since_ms))
    }
}

pub fn run() {
    let (argv, model_id, flags) = prepare(std::env::args_os().collect());
    if let Some(why) = &flags.error {
        eprintln!("ocuse: {why}");
        std::process::exit(2);
    }
    let args = match cli::parse_args_from(argv, Binary::Ocuse) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    };
    let width = crate::one_shot_width(&args);
    if args.help {
        cli::usage(Binary::Ocuse);
        print!("{CATALOGUE_HELP}");
        return;
    }
    if let Some(cs) = args.config_set {
        if let Err(e) = crate::config::set(Binary::Ocuse, &cs) {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
        return;
    }
    if args.dismiss_update {
        match crate::update_check::latest_newer() {
            Ok(Some(v)) => match crate::config::set_dismissed(Binary::Ocuse, &v) {
                Ok(()) => println!("dismissed update notice for {v}"),
                Err(e) => {
                    eprintln!("error: {e}");
                    std::process::exit(1);
                }
            },
            Ok(None) => println!("ocuse is up to date ({})", env!("CARGO_PKG_VERSION")),
            Err(e) => {
                eprintln!("error: {e}");
                std::process::exit(1);
            }
        }
        return;
    }

    let cfg = crate::config::load(Binary::Ocuse);
    let colours = !args.plain && crate::render::color_enabled();
    let fmt = output_fmt(&args);
    let db_path = args.db.clone().unwrap_or_else(db::default_path);
    let days: i64 = args.last.unwrap_or(120) as i64;
    let hours: i64 = args.hours.unwrap_or(24) as i64;
    let rows: usize = args.rows_cap(15);
    let now = window::now_ms();
    let tz_secs = args.tz.unwrap_or(0);

    // The catalogue every number below is measured against: Go's own model list
    // when it answers, a cache inside its TTL, else the baked seed. Resolved
    // once, before any renderer reads it, so the watch loop never refetches and
    // every output names the same source.
    crate::ocuse::catalogue::init(&flags.options());

    // `plans` needs neither the store nor a plan id: the catalogue is static.
    if let Some(SubCmd::Plans) = args.subcmd {
        if args.json {
            print!("{}", render::plans_json());
        } else {
            print!("{}", crate::wrap_text(&render::plans_text(colours), width));
        }
        return;
    }

    // Which Go plan the allowances are measured against: explicit, because the
    // store records no subscription and the usage endpoint reports a percentage
    // rather than a plan id.
    let catalog = zen::catalog();
    let plan_id = args
        .plan
        .clone()
        .unwrap_or_else(|| zen::DEFAULT_PLAN.to_string());
    if catalog.plan(&plan_id).is_none() {
        eprintln!(
            "ocuse: --plan expects one of {} (got {plan_id})",
            catalog.plan_ids().join(", ")
        );
        std::process::exit(2);
    }

    // `models` is the catalogue joined with one plan's allowances: no store read.
    if let Some(SubCmd::Models) = args.subcmd {
        if args.json {
            print!("{}", render::models_json(&plan_id, args.gated));
        } else {
            print!(
                "{}",
                crate::wrap_text(&render::models_text(&plan_id, args.gated, colours), width)
            );
        }
        return;
    }

    // `--since` (an ISO-8601 instant) pins the report window for model/session,
    // as in cmduse; it outranks --period-start and --window. `parse_iso_utc`
    // yields epoch milliseconds (the same units as the store's timestamps).
    let since_override = args
        .since
        .as_deref()
        .and_then(cmduse_core::dates::parse_iso_utc)
        .map(|ms| ms as i64);

    // `model [--days N | --since ISO]`: an explicit `--days` is a window of its
    // own, not only a read cutoff. Without this the period stayed on the calendar
    // month, so `--days 365` read a year of rows and counted only the month.
    // `--window`, `--period-start` and `--infer-anniversary` still outrank it.
    let model_days = args
        .last
        .filter(|_| matches!(args.subcmd, Some(SubCmd::Model)))
        .filter(|_| args.window.is_none() && args.period_start.is_none());
    let window_mode = args.window.clone().unwrap_or_else(|| match model_days {
        Some(d) => format!("{d}d"),
        None => "month".into(),
    });
    let period_start = if let Some(ms) = since_override {
        Some(ms)
    } else if let Some(day) = args.period_start.as_deref().and_then(parse_day) {
        Some(day)
    } else if window_mode == "all" {
        Some(0)
    } else if window_mode == "month" {
        Some(window::calendar_month_start(now))
    } else if let Some(d) = window_mode
        .strip_suffix('d')
        .and_then(|v| v.parse::<i64>().ok())
    {
        Some(now - d * 86_400_000)
    } else {
        eprintln!("ocuse: --window expects month, all, or <n>d (got {window_mode})");
        std::process::exit(2);
    };
    let period_label = if let Some(iso) = &args.since {
        format!("since {iso}")
    } else if args.period_start.is_some() {
        "period start (pinned)".to_string()
    } else {
        match window_mode.as_str() {
            "all" => "all time".to_string(),
            "month" => "calendar month".to_string(),
            other => other.to_string(),
        }
    };
    let period_start =
        if args.infer_anniversary && args.period_start.is_none() && args.since.is_none() {
            None
        } else {
            period_start
        };
    // Only the inference branch leaves `period_start` unset; the report then
    // resolves the anniversary itself, so remember which mode produced it.
    let period_inferred = period_start.is_none();

    // OpenCode Go's own meters: the console's numbers, straight from the account
    // (see `ocuse::api`). A missing key, a refused key, or no network leaves
    // `None` and a named reason, and every window row falls back to the local
    // derivation.
    let fetch_account = || -> Result<api::Usage, api::Unavailable> {
        if args.no_api {
            return Err(api::Unavailable::Disabled);
        }
        match api::key() {
            Some(key) => api::fetch(&key),
            None => Err(api::Unavailable::NoKey),
        }
    };
    let (mut account, mut account_error) = match fetch_account() {
        Ok(usage) => (Some(usage), None),
        Err(why) => (None, why.reason()),
    };
    // The endpoint knows the billing anniversary; the calendar month is a guess,
    // and slicing the totals by it would disagree with the monthly meter printed
    // in the same frame. So when the endpoint answered and nothing pinned the
    // period, take the account's own month: `(start, reset)`.
    let account_month = account
        .as_ref()
        .and_then(|a| a.monthly.reset_ms())
        .map(|reset| (window::prev_month(reset), reset));
    let account_month = if window_mode == "month"
        && !period_inferred
        && since_override.is_none()
        && args.period_start.is_none()
    {
        account_month
    } else {
        None
    };
    let period_start = account_month.map(|(start, _)| start).or(period_start);
    let period_label = match account_month {
        Some(_) => "Go billing month".to_string(),
        None => period_label,
    };

    // The reader hands back the clients it opened, not the ones that happened to
    // produce a row: an empty period must still name what was consulted.
    let read_since = |since_ms: i64| match db::read_all(&db_path, since_ms) {
        Ok(read) => read,
        Err(error) => {
            eprintln!("ocuse: {error}");
            eprintln!("hint: --db <path>, or OPENCODE_DB; the store is created by opencode itself");
            std::process::exit(1);
        }
    };
    // The report's own read window: the period's start (plus the rolling week),
    // never a flat 120 days — reading three months to show one was 30 s of serde.
    // An explicit `--days` still truncates at `now − N` exactly.
    let report_window = window::read_since(
        now,
        period_start,
        period_inferred,
        args.last.map(|d| d as i64),
    );
    let build_at = |t: i64, account: Option<&api::Usage>, account_error: Option<&str>| {
        let read = read_since(report_window);
        let mut report = window::build_with_clients(
            &read.rows,
            catalog,
            &plan_id,
            t,
            period_start,
            account,
            &read.clients,
        );
        report.period_label = period_label.clone();
        report.account = account.cloned();
        report.account_error = account_error.map(str::to_string);
        report.period_end_ms = account_month
            .map(|(_, reset)| reset)
            .or_else(|| period_end(&report, &window_mode, period_inferred));
        // The blend is only knowable once the catalogue (and its sampled cap
        // history) has been resolved, which happens before the first build.
        window::apply_cap_history(&mut report, crate::ocuse::catalogue::cap_changes());
        report
    };

    match args.subcmd {
        Some(SubCmd::Statusline) => {
            let report = build_at(now, account.as_ref(), account_error.as_deref());
            if args.json {
                println!("{}", render::statusline_json(&report, &plan_id));
            } else {
                print!(
                    "{}",
                    render::statusline_template(
                        &report,
                        &plan_id,
                        &cfg.statusline_template,
                        cfg.statusline_colors,
                        cfg.statusline_ascii,
                        cfg.bar_width.min(30),
                    )
                );
            }
            return;
        }
        Some(SubCmd::Daily) => {
            let text = render::bucket_text(
                &read_since(now - days * 86_400_000).rows,
                now,
                days * 86_400_000,
                86_400_000,
                tz_secs,
                colours,
                fmt,
                args.rows_cap(usize::MAX),
            );
            print!("{}", crate::wrap_text(&text, width));
            return;
        }
        Some(SubCmd::Hours) => {
            let text = render::bucket_text(
                &read_since(now - hours * 3_600_000).rows,
                now,
                hours * 3_600_000,
                3_600_000,
                tz_secs,
                colours,
                fmt,
                args.rows_cap(usize::MAX),
            );
            print!("{}", crate::wrap_text(&text, width));
            return;
        }
        Some(SubCmd::Session) => {
            let text = render::session_text(
                &read_since(report_window).rows,
                args.rows_cap(20),
                colours,
                fmt,
            );
            print!("{}", crate::wrap_text(&text, width));
            return;
        }
        Some(SubCmd::Mcp) => {
            // stdio JSON-RPC; stdout carries protocol only, so nothing else may print.
            mcp::run(mcp::Settings {
                db_path: &db_path,
                days,
                tz_secs,
                colour: false,
                plan: &plan_id,
                period_start,
                account: account.as_ref(),
                account_error: account_error.as_deref(),
            });
            return;
        }
        Some(SubCmd::Model) => {
            let report = build_at(now, account.as_ref(), account_error.as_deref());
            let text = if fmt == Fmt::Table {
                match &model_id {
                    Some(id) => render::model_text(&report, id, colours),
                    None => render::render_text(
                        &report,
                        &db_path,
                        args.rows_cap(usize::MAX),
                        colours,
                        args.bar_width.unwrap_or(cfg.bar_width).clamp(5, 200),
                    ),
                }
            } else {
                render::model_report(&report, model_id.as_deref(), fmt)
            };
            print!("{}", crate::wrap_text(&text, width));
            return;
        }
        // served above: plans and models need no store read
        Some(SubCmd::Plans) | Some(SubCmd::Models) => return,
        None => {}
    }

    // Dashboard (the default command): one-shot or live watch.
    let interval = args.interval.unwrap_or(cfg.interval_secs).clamp(1, 86_400);
    let bar_width = args.bar_width.unwrap_or(cfg.bar_width).clamp(5, 200);
    let (burst_on, burst_cap) = burst_config(args.bursts, cfg.burst_enabled, cfg.burst_samples);
    let notify_on_cap = cfg.notify_on_cap;

    // Update check before any output. Watch mode draws the notice inside the
    // redrawn frame (an eprintln sits outside the in-place UI and scrolls away);
    // one-shot has no frame, so it goes to stderr.
    let update =
        crate::update_check::check_sync(cfg.check_updates, cfg.dismissed_update.as_deref());

    if !wants_watch(&args) {
        if let Some(msg) = &update {
            eprintln!("{msg}");
        }
        let report = build_at(now, account.as_ref(), account_error.as_deref());
        if args.json {
            println!("{}", render::render_json(&report));
        } else {
            print!(
                "{}",
                crate::wrap_text(
                    &render::render_text(&report, &db_path, rows, colours, bar_width),
                    width
                )
            );
        }
        return;
    }

    // Live frame, cmduse's redraw contract: the frame's last line carries no
    // newline, so the cursor parks there and the countdown can rewrite that one
    // line each second instead of repainting the whole frame.
    let ink = render::Ink::new(colours);
    let mut out = std::io::stdout();
    let mut prev_lines = 0usize;
    let mut history: Vec<f64> = Vec::new();
    let mut last_five: Option<f64> = None;
    // Per-model cap-hit notifications: fire once on the rising edge into "over".
    let mut over: HashSet<String> = HashSet::new();
    let use_color = crate::render::color_enabled();
    loop {
        // Re-ask each tick, keeping the last answer through a blip so the frame
        // cannot flip back and forth between the account's meters and the local
        // estimate. A blip's *reason* is dropped with it, for the same reason: the
        // rows on screen are still the account's, so nothing was unavailable.
        match fetch_account() {
            Ok(fresh) => {
                account = Some(fresh);
                account_error = None;
            }
            Err(why) => {
                if account.is_none() {
                    account_error = why.reason();
                }
            }
        }
        let report = build_at(window::now_ms(), account.as_ref(), account_error.as_deref());
        let (term_rows, cols) = crate::term_size().unwrap_or((0, 0));
        let cols_opt = (cols > 0).then_some(cols);
        let compact = compact_frame(term_rows, cols);
        // 5-hour spend only rises between refreshes, so the delta is the burst;
        // a sparkline of the cumulative figure would just stay full.
        let delta = last_five
            .map(|prev| (report.five_hour.cost - prev).max(0.0))
            .unwrap_or(0.0);
        last_five = Some(report.five_hour.cost);
        if burst_on {
            history.push(delta);
            if history.len() > burst_cap {
                history.remove(0);
            }
        }
        if notify_on_cap {
            let mut over_now: HashSet<String> = HashSet::new();
            // The account's own verdicts first: they are what the console shows,
            // and they cover the windows no local per-model figure can.
            if let Some(a) = &account {
                for (key, label, meter) in [
                    ("window:5h", "5-hour window", &a.rolling),
                    ("window:wk", "weekly window", &a.weekly),
                    ("window:mo", "monthly limit", &a.monthly),
                ] {
                    if meter.exceeded() {
                        over_now.insert(key.to_string());
                        if !over.contains(key) {
                            crate::notify::cap(
                                "ocuse: limit exceeded",
                                &format!("OpenCode Go {label} is over its limit"),
                            );
                        }
                    }
                }
            }
            for model in &report.models {
                if let Some(window) = window::over_window(model) {
                    over_now.insert(model.id.clone());
                    if !over.contains(&model.id) {
                        crate::notify::cap(
                            "ocuse: limit exceeded",
                            &format!("OpenCode Go {} is over its {window} limit", model.id),
                        );
                    }
                }
            }
            over = over_now;
        }
        let burst_slice: &[f64] = if burst_on { &history } else { &[] };
        let text = if compact {
            render::compact_line(&report, burst_slice, colours)
        } else {
            render::watch_frame(
                &report,
                &db_path,
                rows,
                colours,
                burst_slice,
                interval,
                bar_width,
            )
        };
        let update_box = update
            .as_ref()
            .map(|m| crate::render::update_box(m, cols_opt, use_color && !args.plain));
        let status = format!(
            "{}refreshing every {interval}s · ctrl-c to quit{}",
            ink.dim, ink.reset
        );
        let frame = match &update_box {
            Some(u) => format!("{u}{text}\n{status}"),
            None => format!("{text}\n{status}"),
        };
        let width = crate::watch_width(&args, cols_opt);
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

    fn argv(args: &[&str]) -> Vec<OsString> {
        std::iter::once(OsString::from("ocuse"))
            .chain(args.iter().map(OsString::from))
            .collect()
    }

    fn parse(args: &[&str]) -> cli::Args {
        cli::parse_args_from(argv(args), Binary::Ocuse).expect("parses")
    }

    #[test]
    fn json_and_one_shot_leave_the_watch_loop() {
        assert!(wants_watch(&parse(&[]))); // default: live frame
        assert!(wants_watch(&parse(&["-W"])));
        assert!(!wants_watch(&parse(&["-1"]))); // -1
        assert!(!wants_watch(&parse(&["--once"])));
        assert!(!wants_watch(&parse(&["--json"]))); // bare --json too
    }

    #[test]
    fn compact_frame_switches_on_small_terminals() {
        assert!(!compact_frame(40, 120)); // roomy
        assert!(compact_frame(10, 120)); // too few rows
        assert!(compact_frame(40, 30)); // too few columns
        assert!(!compact_frame(0, 0)); // unknown size: never compact
        assert!(compact_frame(0, 20)); // cols known, tiny
    }

    #[test]
    fn burst_state_derives_from_args_and_config() {
        // config off, no CLI flag → off
        assert_eq!(burst_config(None, false, 40), (false, 0));
        // CLI flag turns it on for the run, using its own sample count
        assert_eq!(burst_config(Some(30), false, 40), (true, 30));
        // config on → on with the configured samples
        assert_eq!(burst_config(None, true, 25), (true, 25));
        // CLI value wins over config's
        assert_eq!(burst_config(Some(60), true, 25), (true, 60));
        // a hand-edited config below the floor is clamped, like cmduse's
        assert_eq!(burst_config(None, true, 3), (true, 5));
    }

    #[test]
    fn gated_is_a_shared_flag() {
        // `--gated` filters `models` on both binaries, so it goes through the
        // shared parser instead of being lifted out of argv first.
        let a = cli::parse_args_from(argv(&["models", "--gated", "--plan", "go"]), Binary::Ocuse)
            .expect("parses");
        assert!(a.gated);
        assert_eq!(a.subcmd, Some(SubCmd::Models));
        assert_eq!(a.plan.as_deref(), Some("go"));
        assert!(
            !cli::parse_args_from(argv(&["models"]), Binary::Ocuse)
                .expect("parses")
                .gated
        );
    }

    #[test]
    fn no_api_is_an_ocuse_flag() {
        // The account's meters are only reachable from ocuse, so the escape
        // hatch belongs to it; cmduse's account API is its own source.
        assert!(parse(&["-1", "--no-api"]).no_api);
        assert!(!parse(&["-1"]).no_api);
        assert!(
            cli::parse_args_from(argv(&["--no-api"]), Binary::Cmduse).is_err(),
            "cmduse rejects --no-api"
        );
    }

    #[test]
    fn output_fmt_maps_the_flags() {
        let of = |args: &[&str]| output_fmt(&parse(args));
        assert!(matches!(of(&[]), Fmt::Table));
        assert!(matches!(of(&["--json"]), Fmt::Json));
        assert!(matches!(of(&["--csv"]), Fmt::Csv));
    }

    #[test]
    fn period_end_resolves_from_the_reports_own_start() {
        let since = window::days_from_civil(2026, 9, 15) * 86_400_000;
        let report = window::Report {
            period_label: "calendar month".into(),
            now_ms: since,
            since_ms: since,
            period_end_ms: None,
            month_inferred: false,
            account: None,
            account_error: None,
            clients: Vec::new(),
            five_hour: Default::default(),
            weekly: Default::default(),
            month: Default::default(),
            models: Vec::new(),
            cap_blend: window::CapBlend::from_server(0.0),
        };
        // Month / --period-start: same day-of-month next month.
        assert_eq!(
            period_end(&report, "month", false),
            Some(window::next_month(since))
        );
        // An <n>d window ends n days after it started.
        assert_eq!(
            period_end(&report, "30d", false),
            Some(since + 30 * 86_400_000)
        );
        // All time has no boundary.
        assert_eq!(period_end(&report, "all", false), None);
        // Inference pins the start itself, so it outranks the window mode.
        assert_eq!(
            period_end(&report, "30d", true),
            Some(window::next_month(since))
        );
    }

    #[test]
    fn model_id_is_pulled_out_before_parsing() {
        let (rest, id) = split_model_id(argv(&["model", "glm-5.3-flash"]));
        assert_eq!(id.as_deref(), Some("glm-5.3-flash"));
        // the id is gone; the rest still parses as the shared parser expects
        assert_eq!(
            cli::parse_args_from(rest, Binary::Ocuse).unwrap().subcmd,
            Some(SubCmd::Model)
        );

        // no id → the parser sees a bare `model`
        let (_, id) = split_model_id(argv(&["model"]));
        assert!(id.is_none());

        // a flag value that happens to be a word is not mistaken for the id
        let (rest, id) = split_model_id(argv(&["--plan", "go", "model", "glm-5.3-flash"]));
        assert_eq!(id.as_deref(), Some("glm-5.3-flash"));
        assert!(cli::parse_args_from(rest, Binary::Ocuse).is_ok());

        // value flags between `model` and the id are skipped, not consumed
        let (_, id) = split_model_id(argv(&["model", "--days", "7", "glm-5.3-flash"]));
        assert_eq!(id.as_deref(), Some("glm-5.3-flash"));

        // other commands pass through untouched
        let (_, id) = split_model_id(argv(&["daily", "--days", "7"]));
        assert!(id.is_none());
    }

    #[test]
    fn ocuse_reaches_shared_flag_parity() {
        // every shared flag cmduse's help prints is accepted by ocuse's parser
        for args in [
            vec!["-1"],
            vec!["-W"],
            vec!["-p"],
            vec!["-i", "30"],
            vec!["-w", "20"],
            vec!["-b", "40"],
            vec!["--json"],
            vec!["--csv"],
            vec!["--tz", "+05:30"],
            vec!["--days", "7"],
            vec!["--hours", "6"],
            vec!["--since", "2026-01-01T00:00:00Z"],
            vec!["--dismiss-update"],
            vec!["--gated"],
            vec!["config", "set", "interval=10"],
        ] {
            assert!(
                cli::parse_args_from(argv(&args), Binary::Ocuse).is_ok(),
                "ocuse must accept {args:?}"
            );
        }
        // `--local` stays cmduse-only (ocuse is always local); `--gated` is a
        // shared flag now, so it must parse for ocuse too.
        assert!(cli::parse_args_from(argv(&["--local"]), Binary::Ocuse).is_err());
        assert!(cli::parse_args_from(argv(&["--gated"]), Binary::Ocuse).is_ok());
    }

    #[test]
    fn ocuse_parses_every_shared_subcommand() {
        // The shared parser hands both binaries the same command surface,
        // including `models` (implemented for ocuse now).
        for (word, want) in [
            ("daily", SubCmd::Daily),
            ("days", SubCmd::Daily),
            ("hourly", SubCmd::Hours),
            ("hours", SubCmd::Hours),
            ("model", SubCmd::Model),
            ("session", SubCmd::Session),
            ("sessions", SubCmd::Session),
            ("project", SubCmd::Session),
            ("statusline", SubCmd::Statusline),
            ("models", SubCmd::Models),
            ("plans", SubCmd::Plans),
            ("mcp", SubCmd::Mcp),
        ] {
            for binary in [Binary::Cmduse, Binary::Ocuse] {
                let a = cli::parse_args_from(
                    std::iter::once(OsString::from("x"))
                        .chain(std::iter::once(OsString::from(word))),
                    binary,
                )
                .unwrap_or_else(|e| panic!("{binary:?} must parse {word}: {e}"));
                assert_eq!(a.subcmd.as_ref(), Some(&want), "{binary:?} {word}");
            }
        }
    }

    #[test]
    fn catalogue_flags_are_lifted_before_the_shared_parser() {
        let (rest, id, flags) = prepare(argv(&["--no-catalog", "-1"]));
        assert!(flags.no_catalog);
        assert!(flags.ttl_secs.is_none());
        assert!(id.is_none());
        // The shared parser never sees them, and the run is otherwise intact.
        assert!(
            cli::parse_args_from(rest, Binary::Ocuse)
                .expect("parses")
                .once
        );
        // cmduse has no catalogue of its own, so the flag stays ocuse's.
        assert!(cli::parse_args_from(argv(&["--no-catalog"]), Binary::Cmduse).is_err());
    }

    #[test]
    fn cache_flag_takes_durations_and_keeps_the_model_id() {
        for (text, want) in [
            ("0", 0),
            ("30s", 30),
            ("15m", 900),
            ("6h", 21_600),
            ("1d", 86_400),
            ("45", 45),
        ] {
            let (_, _, flags) = prepare(argv(&["--cache", text, "-1"]));
            assert_eq!(flags.error, None, "{text}");
            assert_eq!(flags.ttl_secs, Some(want), "{text}");
        }
        // The attached form parses too, and its value is never mistaken for the
        // `model` positional.
        let (_, id, flags) = prepare(argv(&["model", "--cache=2h", "glm-5.3-flash"]));
        assert_eq!(id.as_deref(), Some("glm-5.3-flash"));
        assert_eq!(flags.ttl_secs, Some(7_200));
        // A word is not a duration, and it fails before anything runs.
        assert!(prepare(argv(&["--cache", "soon"])).2.error.is_some());
        assert!(prepare(argv(&["--cache"])).2.error.is_some());
    }

    #[test]
    fn ocuse_help_carries_the_shared_tokens() {
        let c = cli::usage_text(Binary::Cmduse);
        let o = cli::usage_text(Binary::Ocuse);
        // every shared flag token cmduse prints appears in ocuse's help too
        for tok in [
            "-1",
            "--once",
            "-W",
            "--watch",
            "-p",
            "--plain",
            "-h",
            "--help",
            "-V",
            "--version",
            "--json",
            "--csv",
            "-i",
            "--interval",
            "-w",
            "--bar-width",
            "-b",
            "--bursts",
            "--days",
            "--since",
            "--hours",
            "--tz",
            "--dismiss-update",
            "NO_COLOR",
            "config set",
        ] {
            if c.contains(tok) {
                assert!(o.contains(tok), "ocuse help missing shared token {tok}");
            }
        }
    }
}
