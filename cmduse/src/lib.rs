mod api;
pub mod cli;
mod config;
// Where the API key comes from: opencode's store first, then the legacy files.
mod credentials;
mod mcp;
mod notify;
// OpenCode Go/Zen half (the `ocuse` bin): local usage from opencode.db plus the
// docs catalogue in core/zen.json. Independent of the CommandCode code paths.
pub mod ocuse;
// Volcengine ARK Agent Plan half (the `arkuse` bin): the control plane's AFP
// meters through arkcli, plus opencode's `agent-plan` rows and core/ark.json.
pub mod arkuse;
// OpenDesign half (the `oduse` bin): the desktop app's own store plus its local
// wallet daemon, against the plan table in core/od.json.
pub mod oduse;
mod paths;
// Qwen Cloud Token Plan half (the `quse` bin): the plan's monthly meter through
// the `qwencloud` CLI plus local token attribution, against core/qwen.json.
pub mod quse;
mod render;
mod report_render;
mod reports;
// An interrupt (Ctrl-C / SIGTERM) is the documented way out of a live
// dashboard, so it is a clean stop: exit 0, terminal restored.
pub mod signals;
mod snapshot;
// The other agent CLIs on this machine (`pi`, `dsh`), as usage sources: ocuse
// counts the Go traffic they ran, not only opencode's own.
mod stores;
mod update_check;
// The refresh cadence the four live frames share (one interval = one frame).
mod watch_tick;

pub use watch_tick::{refresh_tick, tick_schedule};

#[cfg(test)]
mod cli_tests;

#[cfg(test)]
mod config_tests;

#[cfg(test)]
mod mcp_tests;

#[cfg(test)]
mod render_tests;

#[cfg(test)]
mod main_tests;

use std::io::{IsTerminal, Write};

use crate::render::{BOLD, DIM, RESET};

pub fn run() {
    signals::install();
    let args = cli::parse_args(cli::Binary::Cmduse);
    if args.help {
        cli::usage(cli::Binary::Cmduse);
        return;
    }

    if let Some(cs) = args.config_set {
        if let Err(e) = config::set(cli::Binary::Cmduse, &cs) {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
        return;
    }

    if args.dismiss_update {
        match update_check::latest_newer() {
            Ok(Some(v)) => match config::set_dismissed(cli::Binary::Cmduse, &v) {
                Ok(()) => println!("dismissed update notice for {v}"),
                Err(e) => {
                    eprintln!("error: {e}");
                    std::process::exit(1);
                }
            },
            Ok(None) => println!("cmduse is up to date ({})", env!("CARGO_PKG_VERSION")),
            Err(e) => {
                eprintln!("error: {e}");
                std::process::exit(1);
            }
        }
        return;
    }

    if let Some(cli::SubCmd::Mcp) = args.subcmd {
        mcp::run();
        return;
    }

    let fmt = output_fmt(&args);
    let colors = !args.plain && render::color_enabled();
    let tz = args.tz.unwrap_or(0);
    let width = one_shot_width(&args);

    // offline local reports — no API, no key needed
    match args.subcmd {
        Some(cli::SubCmd::Daily) => {
            match daily_output(args.last, tz, args.local, fmt, rows_cap(&args, usize::MAX)) {
                Ok(text) => print!("{}", wrap_text(&text, width)),
                Err(e) => {
                    eprintln!("error: {e}");
                    std::process::exit(1);
                }
            }
            return;
        }
        Some(cli::SubCmd::Hours) => {
            match hourly_output(args.hours, tz, args.local, fmt, rows_cap(&args, usize::MAX)) {
                Ok(text) => print!("{}", wrap_text(&text, width)),
                Err(e) => {
                    eprintln!("error: {e}");
                    std::process::exit(1);
                }
            }
            return;
        }
        Some(cli::SubCmd::Model) => {
            let text = match args.model_id.as_deref() {
                Some(id) => {
                    model_detail_output(id, args.since.as_deref(), args.last, tz, fmt, colors)
                }
                None => model_output(
                    args.since.as_deref(),
                    args.last,
                    tz,
                    fmt,
                    colors,
                    rows_cap(&args, usize::MAX),
                ),
            };
            print!("{}", wrap_text(&text, width));
            return;
        }
        Some(cli::SubCmd::Session) => {
            let text = session_output(
                args.since.as_deref(),
                args.last,
                tz,
                fmt,
                colors,
                rows_cap(&args, 20),
            );
            print!("{}", wrap_text(&text, width));
            return;
        }
        Some(cli::SubCmd::Statusline) => {
            statusline_cmd(&args);
            return;
        }
        Some(cli::SubCmd::Models) => {
            models_cmd(&args);
            return;
        }
        Some(cli::SubCmd::Plans) => {
            plans_cmd(&args);
            return;
        }
        // handled (and served) before this match; unreachable
        Some(cli::SubCmd::Mcp) => {}
        None => {}
    }

    let cfg = config::load(cli::Binary::Cmduse);
    let interval = args.interval.unwrap_or(cfg.interval_secs).clamp(1, 86_400);
    let bar_width = args.bar_width.unwrap_or(cfg.bar_width).clamp(5, 200);
    // spend-burst sparkline is opt-in: -b/--bursts on the CLI turns it on for
    // this run; otherwise it follows the config flag (default off).
    let burst_on = args.bursts.is_some() || cfg.burst_enabled;
    let burst_cap = if burst_on {
        args.bursts
            .or(Some(cfg.burst_samples))
            .unwrap_or(40)
            .clamp(5, 240)
    } else {
        0
    };
    let notify_on_cap = cfg.notify_on_cap;

    // Update check before any output. Watch mode draws the notice inside the
    // redrawn frame (an eprintln sits outside the in-place UI and scrolls
    // away); one-shot has no frame, so it goes to stderr. Report subcommands
    // returned earlier, so this only covers the dashboard.
    let update = update_check::check_sync(cfg.check_updates, cfg.dismissed_update.as_deref());

    if args.once {
        if let Some(msg) = &update {
            eprintln!("{msg}");
        }
        let s = snapshot::snapshot(false, render::color_enabled());
        if args.json {
            println!("{}", render::render_json(&s));
        } else if args.plain || !render::color_enabled() {
            print!("{}", wrap_text(&render::render_plain(&s), width));
        } else {
            print!("{}", wrap_text(&render::render(&s, bar_width), width));
        }
        return;
    }

    // live mode: true in-place redraw. Frame's last line = status line,
    // drawn WITHOUT trailing newline so the cursor stays on it. Spinner
    // and countdown rewrite that line in place. No scroll, no drift.
    //
    // Terminal size is re-queried every refresh: on a window too small for
    // the full dashboard we swap to a compact single-line frame instead of
    // exiting, so shrinking/widening mid-run follows live (term_size is NOT
    // cached).
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    let mut prev_lines = 0usize;
    // One-shot guards ANSI with color_enabled(); the watch path must too, or a
    // pipe (e.g. `cmduse | tee`) leaks SGR. Reuse the same decision.
    let use_color = render::color_enabled();
    // deltas ($ per refresh) feed the spend-burst sparkline. Session-only:
    // no disk persistence — a fresh run shows a fresh trend, never old data.
    let mut history: Vec<f64> = Vec::new();
    let mut history_used: Vec<f64> = Vec::new(); // raw cumulative 5h spend
                                                 // cap-hit notifications: fire once on the rising edge into "exceeded"
    let mut was_exceeded_5h = false;
    let mut was_exceeded_wk = false;
    // Only the live dashboard wants the /dev/tty spinner; a piped run must not
    // paint the terminal it was spawned from.
    let spinner = !args.plain && std::io::stdout().is_terminal();
    loop {
        let s = snapshot::snapshot(spinner, use_color && !args.plain);
        let (rows, cols) = term_size().unwrap_or((0, 0));
        // <8x4 is not a usable dashboard even in compact form: keep drawing
        // the compact line anyway (clip keeps it stable), no hard exit.
        let compact = cols > 0 && (rows < 16 || cols < 40);
        // track 5-hour spend DELTA between refreshes — cumulative spend is
        // monotonic (sparkline of it is all-full); deltas show burst vs idle
        let used = s
            .credits
            .window_limits
            .five_hour
            .as_ref()
            .map(|w| w.used)
            .unwrap_or(0.0);
        let delta = history_used
            .last()
            .map(|prev| (used - prev).max(0.0))
            .unwrap_or(0.0);
        history_used.push(used);
        if history_used.len() > 60 {
            history_used.remove(0);
        }
        if burst_on {
            history.push(delta);
            if history.len() > burst_cap {
                history.remove(0);
            }
        }
        if notify_on_cap {
            let ex5 = s
                .credits
                .window_limits
                .five_hour
                .as_ref()
                .map(|w| w.exceeded)
                .unwrap_or(false);
            let exwk = s
                .credits
                .window_limits
                .weekly
                .as_ref()
                .map(|w| w.exceeded)
                .unwrap_or(false);
            if ex5 && !was_exceeded_5h {
                notify::cap(
                    "cmduse: limit exceeded",
                    "Command Code 5-hour window is over its cap",
                );
            }
            if exwk && !was_exceeded_wk {
                notify::cap(
                    "cmduse: limit exceeded",
                    "Command Code weekly window is over its cap",
                );
            }
            was_exceeded_5h = ex5;
            was_exceeded_wk = exwk;
        }
        let text = if compact {
            compact_dashboard(
                &s,
                if burst_on { &history } else { &[] },
                use_color && !args.plain,
            )
        } else if args.plain || !use_color {
            render::render_plain(&s)
        } else {
            render::render(&s, bar_width)
        };
        let spark = if compact || !burst_on {
            String::new()
        } else if history.len() >= 2 && history.iter().any(|v| *v > 0.0) {
            if use_color && !args.plain {
                format!(
                    "{DIM}spend bursts ({}s samples){RESET} {}\n",
                    interval,
                    render::sparkline(&history)
                )
            } else {
                format!(
                    "spend bursts ({}s samples) {}\n",
                    interval,
                    render::sparkline(&history)
                )
            }
        } else {
            String::new() // idle (all-zero deltas) → no row, no flat-line noise
        };
        let update_box = update
            .as_ref()
            .map(|m| render::update_box(m, (cols > 0).then_some(cols), use_color && !args.plain));
        let status_line = if use_color && !args.plain {
            format!("{DIM}refreshing every {interval}s · ctrl-c to quit{RESET}")
        } else {
            format!("refreshing every {interval}s · ctrl-c to quit")
        };
        let frame = match &update_box {
            Some(u) => format!("{u}{text}{spark}{status_line}"),
            None => format!("{text}{spark}{status_line}"),
        };
        let width = watch_width(&args, (cols > 0).then_some(cols));
        prev_lines = redraw_frame(&mut out, &frame, prev_lines, width);
        out.flush().ok();
        // countdown: rewrite just the status line each second (cursor already on it)
        refresh_tick(interval, |remaining| {
            let msg = if use_color && !args.plain {
                format!(
                    "\r\x1b[2K{DIM}refreshing every {interval}s · next refresh in {remaining}s · ctrl-c to quit{RESET}"
                )
            } else {
                format!("\r\x1b[2Krefreshing every {interval}s · next refresh in {remaining}s · ctrl-c to quit")
            };
            write!(out, "{}", clip_to_width(&msg, (cols > 0).then_some(cols))).ok();
            out.flush().ok();
        });
    }
}

/// Minimal one-line dashboard for windows too small for the full frame:
/// plan + remaining monthly credits (clip handles the rest). Stays stable
/// where the full 14-row dashboard would scroll every refresh. When the
/// spend-burst sparkline is active it is inlined at the end of the same line
/// (clip trims it first on very narrow windows).
fn compact_dashboard(s: &crate::render::Snapshot, history: &[f64], colors: bool) -> String {
    use crate::render::plan_name;
    if let Some(e) = &s.err {
        if colors {
            return format!("{BOLD}error{RESET} {e}\n");
        } else {
            return format!("error {e}\n");
        }
    }
    let cap = cmduse_core::plan_monthly_cap(&s.sub.plan_id);
    let cap_txt = cap.map(cmduse_core::money).unwrap_or_else(|| "-".into());
    let rem_txt = cmduse_core::money(s.credits.credits.monthly_credits);
    let h5 = s
        .credits
        .window_limits
        .five_hour
        .as_ref()
        .map(|w| cmduse_core::money(w.used))
        .unwrap_or_else(|| "-".into());
    let status = if s.sub.status.is_empty() {
        String::new()
    } else {
        format!(" · {}", s.sub.status)
    };
    let spark = if history.len() >= 2 && history.iter().any(|v| *v > 0.0) {
        if colors {
            format!(" {DIM}{}{RESET}", crate::render::sparkline(history))
        } else {
            format!(" {}", crate::render::sparkline(history))
        }
    } else {
        String::new()
    };
    if colors {
        format!(
            "{BOLD}{}{RESET} {rem_txt}/{cap_txt} · 5h {h5}{status}{spark}\n",
            plan_name(&s.sub.plan_id)
        )
    } else {
        format!(
            "{} {rem_txt}/{cap_txt} · 5h {h5}{status}{spark}\n",
            plan_name(&s.sub.plan_id)
        )
    }
}

/// Terminal (rows, cols) from `stty size`. None when not a tty or the probe
/// fails — redraw then skips clipping (safe: non-tty can't wrap).
/// Deliberately UNcached: the watch loop re-queries every refresh so resizing
/// mid-run switches between the full and compact dashboards live.
pub fn term_size() -> Option<(usize, usize)> {
    let out = std::process::Command::new("sh")
        .arg("-c")
        .arg("stty size < /dev/tty")
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut it = text.split_whitespace();
    let rows = it.next()?.parse().ok()?;
    let cols = it.next()?.parse().ok()?;
    Some((rows, cols))
}

/// Visible columns of a rendered line: SGR escapes and control chars are zero
/// width. Shared by the clip guard and the word wrapper so the two cannot
/// disagree on what "fits" means.
fn visible_columns(s: &str) -> usize {
    let mut vis = 0usize;
    let mut cs = s.chars().peekable();
    while let Some(&c) = cs.peek() {
        match c {
            '\x1b' => {
                cs.next();
                for e in cs.by_ref() {
                    if e.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
            c if (c as u32) < 0x20 => {
                cs.next(); // \r etc: zero width
            }
            _ => {
                vis += 1;
                cs.next();
            }
        }
    }
    vis
}

/// Keep a frame line from auto-wrapping: count visible columns ignoring SGR
/// escapes and control chars, and drop trailing visible chars that would
/// push past `cols`. Appends a reset so a truncated color run can't leak.
pub fn clip_to_width(line: &str, cols: Option<usize>) -> String {
    let Some(cols) = cols else { return line.into() };
    if cols == 0 {
        return String::new();
    }
    let vis = visible_columns(line);
    if vis <= cols {
        return line.into();
    }
    let mut out = String::new();
    let mut kept = 0usize;
    let mut cs = line.chars();
    while let Some(c) = cs.next() {
        match c {
            '\x1b' => {
                out.push(c);
                for e in cs.by_ref() {
                    out.push(e);
                    if e.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
            '\r' => out.push(c), // carriage return is meaningful: keep it
            c if (c as u32) < 0x20 => {}
            _ => {
                if kept < cols {
                    out.push(c);
                    kept += 1;
                }
            }
        }
    }
    if out.ends_with("\x1b[0m") {
        out
    } else {
        out + "\x1b[0m"
    }
}

/// UTF-8 byte length of the visible chars in a line. Wrapping budgets bytes,
/// not just display columns: `awk length` and other byte-counting tools then
/// agree with `--width`, and a line that fits in bytes also fits on screen.
/// A line with multibyte glyphs is therefore a little narrower on screen.
fn visible_bytes(s: &str) -> usize {
    let mut vis = 0usize;
    let mut cs = s.chars().peekable();
    while let Some(&c) = cs.peek() {
        match c {
            '\x1b' => {
                cs.next();
                for e in cs.by_ref() {
                    if e.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
            c if (c as u32) < 0x20 => {
                cs.next();
            }
            _ => {
                vis += c.len_utf8();
                cs.next();
            }
        }
    }
    vis
}

/// `COLUMNS` as a positive integer: the fallback when there is no tty.
pub fn columns_env() -> Option<usize> {
    std::env::var("COLUMNS")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .filter(|&n| n > 0)
}

/// Resolve the watch-frame wrap width. Priority: an explicit `--width`, the
/// terminal's own column count, `COLUMNS`, then 100. `None` from a source means
/// "no answer", never "zero columns", so a missing source cannot blank a frame.
pub fn resolve_width(
    explicit: Option<usize>,
    tty_cols: Option<usize>,
    columns: Option<usize>,
) -> usize {
    explicit
        .filter(|&n| n > 0)
        .or_else(|| tty_cols.filter(|&n| n > 0))
        .or_else(|| columns.filter(|&n| n > 0))
        .unwrap_or(100)
}

/// Width the watch loop wraps at, given the tty columns already queried this
/// refresh. Machine formats never enter the watch loop, so `--json`/`--csv`
/// ignore `--width` entirely and get `None` (no wrap, byte-identical output).
pub fn frame_width(
    explicit: Option<usize>,
    machine: bool,
    tty_cols: Option<usize>,
) -> Option<usize> {
    if machine {
        return None;
    }
    Some(resolve_width(explicit, tty_cols, columns_env()))
}

/// `frame_width` driven by parsed args, for the three binaries whose watch loop
/// owns them directly.
pub fn watch_width(args: &cli::Args, tty_cols: Option<usize>) -> Option<usize> {
    frame_width(args.width, args.json || args.csv, tty_cols)
}

/// The same resolution for one-shot text output: `--width` → tty → `COLUMNS` →
/// 100, with `--json`/`--csv` still returning `None` so machine formats never
/// get a newline inserted into a record.
pub fn one_shot_width(args: &cli::Args) -> Option<usize> {
    watch_width(args, term_size().map(|(_, c)| c))
}

/// A table row is aligned by two or more runs of spaces (or drawn with box
/// characters). Reflowing it would break the columns, so those rows are left
/// byte-identical; a prose line has at most one padded label gap.
fn table_row(line: &str) -> bool {
    let t = line.trim();
    if t.is_empty() {
        return false;
    }
    if t.contains('│') || t.contains('┌') || t.contains('└') || t.starts_with('+') {
        return true;
    }
    let mut gaps = 0usize;
    let mut run = 0usize;
    for c in t.chars() {
        if c.is_whitespace() {
            run += 1;
        } else {
            if run >= 2 {
                gaps += 1;
            }
            run = 0;
        }
    }
    if run >= 2 {
        gaps += 1;
    }
    gaps >= 2
}

/// Wrap a whole one-shot text output line by line at `width`, preserving the
/// trailing newline byte-for-byte. Table rows are emitted unchanged.
pub fn wrap_text(text: &str, width: Option<usize>) -> String {
    let mut out = String::with_capacity(text.len());
    for (i, line) in text.split('\n').enumerate() {
        if i > 0 {
            out.push('\n');
        }
        if table_row(line) {
            out.push_str(line);
        } else {
            out.push_str(&wrap_line(line, width).join("\n"));
        }
    }
    out
}

/// Wrap one rendered frame line at `width` visible columns. Continuation lines
/// repeat the original left margin and the colour still active at the break, so
/// a wrapped explanation reads as one indented block. Words are never split and
/// no ellipsis is added: a line that does not fit keeps every glyph, just on
/// more rows. A line that already fits is returned byte-identical; `None` means
/// "no width known" and leaves the line unchanged, as before.
pub fn wrap_line(line: &str, width: Option<usize>) -> Vec<String> {
    let Some(width) = width.filter(|&w| w > 0) else {
        return vec![line.into()];
    };
    if visible_bytes(line) <= width {
        return vec![line.into()];
    }

    enum Tok {
        Escape(String),
        Cr,
        Control(char),
        Space(String),
        Word(String),
    }

    let chars: Vec<char> = line.chars().collect();
    let mut toks: Vec<Tok> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\x1b' {
            let start = i;
            i += 1;
            while i < chars.len() && !chars[i].is_ascii_alphabetic() {
                i += 1;
            }
            if i < chars.len() {
                i += 1;
            }
            toks.push(Tok::Escape(chars[start..i].iter().collect()));
        } else if c == '\r' {
            toks.push(Tok::Cr);
            i += 1;
        } else if (c as u32) < 0x20 {
            toks.push(Tok::Control(c));
            i += 1;
        } else if c.is_whitespace() {
            let start = i;
            while i < chars.len()
                && chars[i].is_whitespace()
                && chars[i] != '\x1b'
                && (chars[i] as u32) >= 0x20
            {
                i += 1;
            }
            toks.push(Tok::Space(chars[start..i].iter().collect()));
        } else {
            let start = i;
            while i < chars.len()
                && !chars[i].is_whitespace()
                && chars[i] != '\x1b'
                && (chars[i] as u32) >= 0x20
            {
                i += 1;
            }
            toks.push(Tok::Word(chars[start..i].iter().collect()));
        }
    }

    // The renderer's left margin is the leading whitespace, skipping any SGR
    // that precedes it. Repeating it keeps wrapped prose in the same column.
    let mut margin = String::new();
    for t in &toks {
        match t {
            Tok::Space(s) => margin.push_str(s),
            Tok::Escape(_) => {}
            _ => break,
        }
    }
    let margin_cols = margin.len();

    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut cur_cols = 0usize;
    let mut has_content = false;
    let mut style = String::new();
    let mut pending = String::new();

    for tok in toks {
        match tok {
            Tok::Space(s) => pending.push_str(&s),
            Tok::Escape(e) => {
                cur.push_str(&pending);
                cur_cols += pending.len();
                pending.clear();
                let sgr = e.starts_with("\x1b[") && e.ends_with('m');
                cur.push_str(&e);
                if sgr {
                    if e == "\x1b[0m" || e == "\x1b[m" {
                        style.clear();
                    } else {
                        style.push_str(&e);
                    }
                }
            }
            Tok::Cr => {
                cur.push_str(&pending);
                cur_cols += pending.len();
                pending.clear();
                cur.push('\r');
            }
            Tok::Control(c) => {
                cur.push_str(&pending);
                cur_cols += pending.len();
                pending.clear();
                cur.push(c);
            }
            Tok::Word(w) => {
                let wc = w.len();
                let pc = pending.len();
                if has_content && cur_cols + pc + wc > width {
                    // Break at the separator, never inside the word. Close the
                    // colour on the old row and reopen it on the continuation.
                    if !style.is_empty() {
                        cur.push_str("\x1b[0m");
                    }
                    lines.push(std::mem::take(&mut cur));
                    cur = margin.clone();
                    cur_cols = margin_cols;
                    if !style.is_empty() {
                        cur.push_str(&style);
                    }
                    cur.push_str(&w);
                    cur_cols += wc;
                    has_content = true;
                } else {
                    cur.push_str(&pending);
                    cur_cols += pc;
                    cur.push_str(&w);
                    cur_cols += wc;
                    has_content = true;
                }
                pending.clear();
            }
        }
    }
    cur.push_str(&pending);
    if !lines.is_empty() && !style.is_empty() {
        // Only wrapped frames carry a trailing reset; a single-line frame must
        // stay byte-identical to today's output.
        cur.push_str("\x1b[0m");
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}

/// In-place terminal redraw of one frame. Assumes the cursor parks on the
/// previous frame's last line (no trailing newline). Returns the new frame's
/// line count so the caller can pass it back as `prev_lines`.
pub fn redraw_frame(
    out: &mut impl Write,
    frame: &str,
    prev_lines: usize,
    width: Option<usize>,
) -> usize {
    if prev_lines > 0 {
        // move cursor up to top of previous frame (we're ON its last line)
        write!(out, "\x1b[{}F", prev_lines - 1).ok();
    }
    // Wrap, never cut: a long note keeps every word on a continuation line
    // with the same margin and colour. The count below is the wrapped count,
    // so the shrink/clear math stays in step with what is on screen.
    let lines: Vec<String> = frame
        .lines()
        .flat_map(|line| wrap_line(line, width))
        .collect();
    let n = lines.len();
    for (i, line) in lines.iter().enumerate() {
        if i + 1 < n {
            write!(out, "\x1b[2K\r{line}\n").ok();
        } else {
            // last line: clear and write, NO newline — cursor stays here
            write!(out, "\x1b[2K\r{line}").ok();
        }
    }
    if n < prev_lines {
        // new frame shorter than old (error frame): clear the stale rows
        // below the new frame WITHOUT touching the frame we just wrote.
        // First move down one row (no clear) so the frame's last line
        // survives, then clear-and-advance each remaining stale row,
        // clear the old bottom row, and step back up to the new bottom.
        // Writing \n at the very bottom row would scroll and desync —
        // clear in place with \x1b[2K\x1b[1B instead.
        write!(out, "\x1b[1B").ok();
        for _ in (n + 1)..prev_lines {
            write!(out, "\x1b[2K\x1b[1B").ok();
        }
        write!(out, "\x1b[2K").ok();
        write!(out, "\x1b[{}F", prev_lines - n).ok();
    }
    n
}

fn models_cmd(args: &cli::Args) {
    if args.gated {
        if let Some(days) = cmduse_core::gate_age_days(cmduse_core::dates::now_secs()) {
            if days > 30 {
                eprintln!(
                    "warning: gating snapshot is {days}d old (CLI {}) — run `bun run extract` from the repo root",
                    cmduse_core::GATE_CLI_VERSION
                );
            }
        }
    }
    let key = match api::api_key() {
        Ok(k) => k,
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    };
    // --gated needs the plan + credits to know what the account may use.
    let (plan_id, unlocked) = if args.gated {
        match (api::subscriptions(&key), api::credits(&key)) {
            (Ok(s), Ok(c)) => (
                s.plan_id,
                c.credits.purchased_credits > 0.0 || c.credits.free_credits > 0.0,
            ),
            _ => (String::new(), true), // unknown → show everything
        }
    } else {
        (String::new(), true)
    };
    match api::models(&key) {
        Ok(list) => {
            if args.json {
                for m in &list {
                    if args.gated {
                        // annotate every model with the gating verdict
                        let (allowed, reason) = cmduse_core::gate(&m.id, &plan_id, unlocked);
                        let line = serde_json::json!({
                            "id": m.id,
                            "name": m.name,
                            "context_length": m.context_length,
                            "owned_by": m.owned_by,
                            "allowed": allowed,
                            "reason": reason,
                        });
                        println!("{line}");
                    } else {
                        let line = serde_json::to_string(m).unwrap_or_else(|_| "{}".into());
                        println!("{line}");
                    }
                }
                return;
            }
            let list: Vec<_> = if args.gated {
                list.into_iter()
                    .filter(|m| cmduse_core::gate_allowed(&m.id, &plan_id, unlocked))
                    .collect()
            } else {
                list
            };
            if list.is_empty() {
                println!("no models returned");
                return;
            }
            let mut rows: Vec<_> = list
                .iter()
                .map(|m| {
                    let ctx = m
                        .context_length
                        .map(|n| format!("{} ctx", render::compact(n)))
                        .unwrap_or_else(|| "-".into());
                    let name = m.name.as_deref().unwrap_or(&m.id);
                    (m.id.as_str(), name, ctx)
                })
                .collect();
            rows.sort_by(|a, b| a.1.cmp(b.1));
            let more = rows.len().saturating_sub(rows_cap(args, usize::MAX));
            for (id, name, ctx) in rows.into_iter().take(rows_cap(args, usize::MAX)) {
                println!("{name:<36} {ctx:<10} {id}");
            }
            if more > 0 {
                println!("… {more} more (--rows N to widen)");
            }
        }
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    }
}

fn plans_cmd(args: &cli::Args) {
    // current plan id is best-effort: without a key/network, show no mark.
    let current = api::api_key()
        .ok()
        .and_then(|k| api::subscriptions(&k).ok())
        .map(|s| s.plan_id)
        .unwrap_or_default();
    if args.json {
        print!("{}", render::plans_json(&current));
    } else {
        print!(
            "{}",
            wrap_text(
                &render::plans_table(&current, render::color_enabled()),
                one_shot_width(args)
            )
        );
    }
}

// --- shared tool/report bodies (CLI subcommands AND `cmduse mcp` tools) ---
// One implementation each; the MCP layer is a thin adapter over these.

/// One-shot dashboard, plain text (no SGR) — the MCP `usage` tool body.
pub(crate) fn usage_output() -> String {
    render::render_plain(&snapshot::snapshot(false, render::color_enabled()))
}

/// Plan comparison table. `colors` off for MCP, `render::color_enabled()` for
/// the CLI. Current-plan mark is best-effort (no key/network → no mark).
pub(crate) fn plans_output(colors: bool) -> String {
    let current = api::api_key()
        .ok()
        .and_then(|k| api::subscriptions(&k).ok())
        .map(|s| s.plan_id)
        .unwrap_or_default();
    render::plans_table(&current, colors)
}

/// Gated live model list as aligned text. `Err` = API/network failure.
pub(crate) fn models_output(gated: bool) -> Result<String, String> {
    let key = api::api_key().map_err(|e| e.to_string())?;
    let (plan_id, unlocked) = if gated {
        match (api::subscriptions(&key), api::credits(&key)) {
            (Ok(s), Ok(c)) => (
                s.plan_id,
                c.credits.purchased_credits > 0.0 || c.credits.free_credits > 0.0,
            ),
            _ => (String::new(), true), // unknown → show everything
        }
    } else {
        (String::new(), true)
    };
    let list = api::models(&key).map_err(|e| e.to_string())?;
    let list: Vec<_> = if gated {
        list.into_iter()
            .filter(|m| cmduse_core::gate_allowed(&m.id, &plan_id, unlocked))
            .collect()
    } else {
        list
    };
    if list.is_empty() {
        return Ok("no models returned\n".into());
    }
    let mut rows: Vec<_> = list
        .iter()
        .map(|m| {
            let ctx = m
                .context_length
                .map(|n| format!("{} ctx", render::compact(n)))
                .unwrap_or_else(|| "-".into());
            let name = m.name.as_deref().unwrap_or(&m.id);
            (m.id.as_str(), name, ctx)
        })
        .collect();
    rows.sort_by(|a, b| a.1.cmp(b.1));
    let mut out = String::new();
    for (id, name, ctx) in rows {
        out.push_str(&format!("{name:<36} {ctx:<10} {id}\n"));
    }
    Ok(out)
}

/// Account-wide daily report; local CLI-log fallback when no key/--local.
/// `rows` caps the table (`--rows N`, `0`/`usize::MAX` = every row); the
/// machine formats always carry the whole period.
pub(crate) fn daily_output(
    days: Option<usize>,
    tz: i64,
    local: bool,
    fmt: report_render::Fmt,
    rows: usize,
) -> Result<String, String> {
    let tz_suffix = |t: i64| cmduse_core::dates::tz_offset_suffix(t);
    // account-wide (all harnesses) via API when key available; local fallback
    let data_source = if local {
        None
    } else {
        api::api_key()
            .ok()
            .map(|k| reports::load_account_daily(days.unwrap_or(7), &k, tz))
    };
    match data_source {
        Some(Ok(by_day)) => {
            let total = reports::sum_days(&by_day);
            Ok(report_render::table(
                "account",
                "all harnesses",
                &by_day,
                &total,
                None,
                rows,
                fmt,
                false,
            ))
        }
        Some(Err(e)) => Err(e.to_string()),
        None => {
            let d = reports::load_local(tz);
            // The extra clients are named, not implied: the figures below now
            // include a `pi`/`dsh` session on a `command-code*` provider.
            let subtitle = if tz != 0 {
                format!(
                    "offline, ~/.commandcode/projects + pi, dsh, UTC{}",
                    tz_suffix(tz)
                )
            } else {
                "offline, ~/.commandcode/projects + pi, dsh".to_string()
            };
            Ok(report_render::table(
                "local", &subtitle, &d.by_day, &d.total, days, rows, fmt, false,
            ))
        }
    }
}

/// Hourly report; local CLI sessions with --local, else all harnesses.
pub(crate) fn hourly_output(
    hours: Option<usize>,
    tz: i64,
    local: bool,
    fmt: report_render::Fmt,
    cap: usize,
) -> Result<String, String> {
    let tz_suffix = |t: i64| cmduse_core::dates::tz_offset_suffix(t);
    let rows = if local {
        reports::load_local_hourly(hours.unwrap_or(24), tz)
    } else {
        let key = api::api_key().map_err(|e| e.to_string())?;
        reports::load_account_hourly(hours.unwrap_or(24), &key, tz).map_err(|e| e.to_string())?
    };
    let subtitle = if local {
        if tz != 0 {
            format!("local, CLI sessions, UTC{}", tz_suffix(tz))
        } else {
            "local, CLI sessions".to_string()
        }
    } else if tz != 0 {
        format!("all harnesses, UTC{}", tz_suffix(tz))
    } else {
        "all harnesses, UTC".to_string()
    };
    Ok(report_render::hourly_table(
        &rows, fmt, &subtitle, false, cap,
    ))
}

/// The local-report window bound, in epoch MILLISECONDS — the unit both
/// `parse_iso_utc` and `UsageRecord::timestamp` use. ISO `since` wins; else
/// `days` back from now. (The `days` branch used to emit SECONDS here while the
/// records parse to ms, so `--days N` compared ms against seconds and silently
/// kept every record — the filter was a no-op.)
fn local_since(since_iso: Option<&str>, days: Option<usize>) -> Option<f64> {
    match since_iso {
        Some(iso) => cmduse_core::dates::parse_iso_utc(iso),
        None => {
            days.map(|d| (cmduse_core::dates::now_secs() as f64 - (d as f64) * 86_400.0) * 1000.0)
        }
    }
}

/// Local usage by model (offline CLI logs). `since_iso` is echoed into `--json`
/// output as-is.
pub(crate) fn model_output(
    since_iso: Option<&str>,
    days: Option<usize>,
    tz: i64,
    fmt: report_render::Fmt,
    colors: bool,
    rows: usize,
) -> String {
    let d = reports::load_local_since(tz, local_since(since_iso, days));
    report_render::model_table(&d.by_model, fmt, colors, since_iso, rows)
}

/// One model's row from the local logs (`model <id>`), same window flags as the
/// table it sits in.
pub(crate) fn model_detail_output(
    id: &str,
    since_iso: Option<&str>,
    days: Option<usize>,
    tz: i64,
    fmt: report_render::Fmt,
    colors: bool,
) -> String {
    let d = reports::load_local_since(tz, local_since(since_iso, days));
    report_render::model_detail(&d.by_model, id, fmt, colors, since_iso)
}

/// Local usage by project/session (offline CLI logs), same window as `model`.
pub(crate) fn session_output(
    since_iso: Option<&str>,
    days: Option<usize>,
    tz: i64,
    fmt: report_render::Fmt,
    colors: bool,
    rows: usize,
) -> String {
    let d = reports::load_local_since(tz, local_since(since_iso, days));
    report_render::project_table(&d.by_project, fmt, colors, rows)
}

/// Table rows to print, resolved against this command's own default. `--rows 0`
/// means every row; absent falls back to `default`. Capping is a display concern
/// only — the machine formats always carry the full set.
fn rows_cap(args: &cli::Args, default: usize) -> usize {
    args.rows_cap(default)
}

/// Report output format. `--json`/`--csv` are mutually exclusive (parse-guarded).
fn output_fmt(args: &cli::Args) -> report_render::Fmt {
    if args.json {
        report_render::Fmt::Json
    } else if args.csv {
        report_render::Fmt::Csv
    } else {
        report_render::Fmt::Table
    }
}

/// The statusline's machine view. The window names are the family's
/// (`*Spent`/`*Cap`, which `ocuse` and `arkuse` already used): CommandCode's
/// month is a credit pool, so its spent half is the pool minus what the account
/// reports left, clamped at zero. `fiveHourUsed`/`weeklyUsed`/`monthlyRemaining`
/// ride along as aliases so an existing prompt keeps working. `source`, `period`,
/// `periodEnd` and `model` come from the shared key set; the old `monthlyCap`
/// duplicate is gone (it was drift, not a documented alias — the `-1 --json`
/// dashboard still carries its own `monthlyCap`). A cap the source does not
/// publish is `null`, never `0`; the month's spent half is null with it, since
/// `cap − remaining` has no meaning without a cap.
fn statusline_json(
    plan: &str,
    month_cap: Option<f64>,
    month_remaining: f64,
    five_hour: (f64, Option<f64>),
    weekly: (f64, Option<f64>),
    period_end_ms: Option<f64>,
) -> serde_json::Value {
    let (h5u, h5c) = five_hour;
    let (wku, wkc) = weekly;
    serde_json::json!({
        "plan": plan,
        "source": "api",
        "period": "billing month",
        "periodEnd": period_end_ms,
        // The account API returns no per-model id, so there is no top model to
        // name; the key stays null so a consumer reads one shape on every binary.
        "model": serde_json::Value::Null,
        "monthSpent": month_cap.map(|cap| (cap - month_remaining).max(0.0)),
        "monthCap": month_cap,
        "fiveHourSpent": h5u,
        "fiveHourCap": h5c,
        "weeklySpent": wku,
        "weeklyCap": wkc,
        "monthlyRemaining": month_remaining,
        "fiveHourUsed": h5u,
        "weeklyUsed": wku,
    })
}

fn statusline_cmd(args: &cli::Args) {
    let cfg = config::load(cli::Binary::Cmduse);
    let s = snapshot::snapshot(false, render::color_enabled());
    let plan = render::plan_name(&s.sub.plan_id);
    let cap = render::plan_monthly_cap(&s.sub.plan_id);
    if let Some(e) = &s.err {
        println!("cmduse: {e}");
        std::process::exit(1);
    }
    if args.json {
        let w = |o: &Option<api::Window>| -> (f64, Option<f64>) {
            (
                o.as_ref().map(|w| w.used).unwrap_or(0.0),
                o.as_ref().map(|w| w.cap),
            )
        };
        let out = statusline_json(
            plan,
            cap,
            s.credits.credits.monthly_credits,
            w(&s.credits.window_limits.five_hour),
            w(&s.credits.window_limits.weekly),
            s.sub
                .current_period_end
                .as_deref()
                .and_then(cmduse_core::dates::parse_iso_utc),
        );
        print!("{out}");
        return;
    }
    let h5 = s
        .credits
        .window_limits
        .five_hour
        .as_ref()
        .map(|w| (w.used, w.cap));
    let wk = s
        .credits
        .window_limits
        .weekly
        .as_ref()
        .map(|w| (w.used, w.cap));
    // pace ETAs for the {5h_eta}/{wk_eta} placeholders
    let now = s.now;
    let eta_of = |w: &Option<api::Window>, dur: u64| -> Option<String> {
        let w = w.as_ref()?;
        let secs = cmduse_core::pace_eta(w.reset_at, dur, w.used, w.cap, now)?;
        Some(format!(
            "on pace to hit cap in {}",
            cmduse_core::duration(secs as u64)
        ))
    };
    let h5_eta = eta_of(
        &s.credits.window_limits.five_hour,
        cmduse_core::FIVE_HOUR_SECS,
    );
    let wk_eta = eta_of(&s.credits.window_limits.weekly, cmduse_core::WEEKLY_SECS);
    let d = report_render::StatusData {
        plan,
        monthly_remaining: s.credits.credits.monthly_credits,
        // The text template has no null token; it keeps its old zero fallback.
        monthly_cap: cap.unwrap_or(0.0),
        five_hour: &h5,
        weekly: &wk,
        five_hour_eta: h5_eta,
        weekly_eta: wk_eta,
        bar_width: cfg.bar_width.min(30),
        colors: cfg.statusline_colors,
        ascii: cfg.statusline_ascii,
    };
    print!(
        "{}",
        report_render::render_statusline(&cfg.statusline_template, &d)
    );
}
