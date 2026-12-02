// The live frame: the default command's loop.
//
// Same contract as the other three binaries — the frame's last line carries no
// newline, so the cursor parks there and the countdown rewrites that one line
// each second instead of repainting the whole frame. One difference the source
// forces: the store is re-read every tick, so a turn finishing in the desktop app
// shows up on the next refresh without a restart.
use crate::oduse::meter::{self, Source};
use crate::oduse::od::{Catalog, Plan};
use crate::oduse::wallet::Wallet;
use crate::oduse::{period, render, sources, window};
use std::io::Write;

pub struct Loop<'a> {
    pub db_path: &'a str,
    /// The harness store (`opencode.db`), read as the second source.
    pub opencode_path: &'a str,
    pub catalog: &'a Catalog,
    pub plan: &'a Plan,
    pub plan_id: &'a str,
    pub rows: usize,
    pub colour: bool,
    pub bar_width: usize,
    /// `--width` for the shared watch wrap; `None` = resolve from tty/COLUMNS.
    pub width: Option<usize>,
    /// Machine formats never reach the watch loop, so they must never wrap.
    pub machine: bool,
    pub interval: u64,
    pub burst_on: bool,
    pub burst_cap: usize,
    pub notify_on_cap: bool,
    pub update: Option<String>,
    /// The read cutoff for the report (an explicit `--since`, else `--days`).
    pub read_since: i64,
    pub period_start: Option<i64>,
    pub period_label: String,
    pub period_mode: String,
    pub period_inferred: bool,
    /// Whether the period is one the plan anchors, so the frame may print an
    /// elapsed share from it.
    pub period_anchored: bool,
    pub wallet: Option<Wallet>,
    pub wallet_error: Option<String>,
    /// Which meter supplied the last good balance.
    pub wallet_source: Option<Source>,
    /// `--no-wallet`: both routes are off, so no poll is attempted.
    pub no_wallet: bool,
    /// `--session-cookie <path>` and the API host, for each tick's resolution.
    pub session_cookie: Option<String>,
    pub api_base: String,
    /// `--workspace <id>`, so each tick asks the same workspace the first one did.
    pub workspace: Option<String>,
    /// `--no-api`: no meter route is tried at all.
    pub no_api: bool,
}

/// `(rows, cols)` are the terminal's; a known tiny one gets the compact line.
fn compact_frame(rows: usize, cols: usize) -> bool {
    cols > 0 && (rows < 16 || cols < 40)
}

pub fn run(mut config: Loop<'_>) {
    let ink = render::Ink::new(config.colour);
    let mut out = std::io::stdout();
    let mut prev_lines = 0usize;
    let mut history: Vec<f64> = Vec::new();
    let mut last_five: Option<f64> = None;
    let mut over = false;
    let interval = config.interval;
    let colour = config.colour;
    // The one meter answer this run has. Refreshed each tick, but a failed tick
    // holds it rather than swapping in a different measurement.
    let mut last_snapshot: Option<crate::oduse::snapshot::Snapshot> = None;
    loop {
        // Re-ask each tick, keeping the last good answer through a blip: the
        // number on screen is still the meter's, so nothing became unavailable.
        let resolved = meter::resolve(
            config.no_wallet,
            config.session_cookie.as_deref(),
            &config.api_base,
        );
        if resolved.wallet.is_some() {
            config.wallet = resolved.wallet;
            config.wallet_error = None;
            config.wallet_source = resolved.source;
        } else if config.wallet.is_none() {
            config.wallet_error = resolved.error;
            config.wallet_source = None;
        }
        let now = window::now_ms();
        let (rows, sources, notes, read_error) =
            match sources::read(config.db_path, config.opencode_path, config.read_since) {
                Ok(found) => (found.rows, found.names, found.notes, None),
                Err(error) => (Vec::new(), Vec::new(), Vec::new(), Some(error)),
            };
        let mut report = window::build(
            &rows,
            config.catalog,
            config.plan_id,
            now,
            config.period_start,
        );
        // The account's window meter, resolved with the last good answer in hand
        // so a transient child-process timeout holds the figure instead of
        // swapping in this store's cut.
        let resolved_meter = crate::oduse::meter_resolve::resolve_keeping(
            last_snapshot.as_ref(),
            config.workspace.as_deref(),
            config.session_cookie.as_deref(),
            &config.api_base,
            config.no_api,
            Some(config.db_path),
        );
        if let Some(snapshot) = &resolved_meter.snapshot {
            // Only a server reading is worth keeping: a stale local figure would
            // pin the estimate forever once the CLI came back.
            if snapshot.stale.is_none() && snapshot.source.is_server() {
                last_snapshot = Some(snapshot.clone());
            }
        }
        report.snapshot = resolved_meter.snapshot;
        report.snapshot_error = resolved_meter.error;
        report.period_label = config.period_label.clone();
        report.period_end_ms =
            period::end(report.since_ms, &config.period_mode, config.period_inferred);
        report.period_anchored = config.period_anchored;
        report.wallet = config.wallet.clone();
        report.wallet_error = config.wallet_error.clone();
        report.wallet_source = config.wallet_source;
        report.sources = sources;
        report.notes = notes;

        let (term_rows, cols) = crate::term_size().unwrap_or((0, 0));
        let cols_opt = (cols > 0).then_some(cols);
        let delta = last_five
            .map(|prev| (report.five_hour.credits - prev).max(0.0))
            .unwrap_or(0.0);
        last_five = Some(report.five_hour.credits);
        if config.burst_on {
            history.push(delta);
            if history.len() > config.burst_cap {
                history.remove(0);
            }
        }
        if config.notify_on_cap {
            // OpenDesign limits the plan, so one verdict covers every window.
            let now_over = window::over_window(&report, config.plan);
            if let Some(name) = now_over {
                if !over {
                    crate::notify::cap(
                        "oduse: limit exceeded",
                        &format!("OpenDesign {name} window is over its cap"),
                    );
                }
            }
            over = now_over.is_some();
        }
        // A vanished store replaces the dashboard with one line inside the same
        // frame: an `eprintln` here would sit outside the in-place UI and scroll
        // the redraw contract away.
        let text = match &read_error {
            Some(error) => format!("{}oduse: {error}{}", ink.bold, ink.reset),
            None => {
                let burst_slice: &[f64] = if config.burst_on { &history } else { &[] };
                if compact_frame(term_rows, cols) {
                    render::compact_line(&report, config.plan, burst_slice, colour)
                } else {
                    render::watch_frame(
                        &report,
                        config.plan,
                        config.db_path,
                        config.rows,
                        colour,
                        burst_slice,
                        interval,
                        config.bar_width,
                    )
                }
            }
        };
        let update_box = config
            .update
            .as_ref()
            .map(|m| crate::render::update_box(m, cols_opt, colour));
        let status = format!(
            "{}refreshing every {interval}s · ctrl-c to quit{}",
            ink.dim, ink.reset
        );
        let frame = match &update_box {
            Some(u) => format!("{u}{text}\n{status}"),
            None => format!("{text}\n{status}"),
        };
        let width = crate::frame_width(config.width, config.machine, cols_opt);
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
