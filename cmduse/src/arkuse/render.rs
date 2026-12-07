// arkuse's presentation: a watch frame, a one-shot dashboard, a status line, and
// JSON.
//
// Reuses cmduse-core's pure formatters (compact/pct/duration) and cmduse's own
// palette, gauge and sparkline, so all three binaries read the same. ARK's unit
// is AFP — the plan's own currency — so no row prints `money()`'s `$`; yuan
// appears only where a price is meant (1 AFP = ¥0.002 at every tier).
use crate::arkuse::ark;
use crate::arkuse::window::{Report, Totals};
use crate::report_render::Fmt;
use cmduse_core::{compact, duration, pct};
use std::sync::atomic::{AtomicBool, Ordering};

/// Gauge width for the window bars when neither config nor `--bar-width` says
/// otherwise — cmduse's own default.
pub const DEFAULT_BAR_WIDTH: usize = 20;

/// ANSI styles — cmduse's palette, or empty strings when colour is off, so a
/// piped run never leaks SGR escapes.
pub struct Ink {
    pub colour: bool,
    /// Gauge width for the window bars (config / `--bar-width`).
    pub bar_width: usize,
    pub bold: &'static str,
    pub dim: &'static str,
    pub reset: &'static str,
    pub cyan: &'static str,
    pub green: &'static str,
    pub yellow: &'static str,
    pub red: &'static str,
}

impl Ink {
    pub fn new(colour: bool) -> Self {
        if colour {
            Self {
                colour,
                bar_width: DEFAULT_BAR_WIDTH,
                bold: crate::render::BOLD,
                dim: crate::render::DIM,
                reset: crate::render::RESET,
                cyan: crate::render::CYAN,
                green: crate::render::GREEN,
                yellow: crate::render::YELLOW,
                red: crate::render::RED,
            }
        } else {
            Self {
                colour,
                bar_width: DEFAULT_BAR_WIDTH,
                bold: "",
                dim: "",
                reset: "",
                cyan: "",
                green: "",
                yellow: "",
                red: "",
            }
        }
    }

    /// Override the gauge width (config / `--bar-width`); chains after `new`.
    pub fn width(mut self, width: usize) -> Self {
        self.bar_width = width;
        self
    }

    fn cyan_on(&self, text: String) -> String {
        format!("{}{text}{}", self.cyan, self.reset)
    }

    fn dim_on(&self, text: String) -> String {
        format!("{}{text}{}", self.dim, self.reset)
    }

    fn bold_on(&self, text: String) -> String {
        format!("{}{text}{}", self.bold, self.reset)
    }

    /// Severity for a used/limit percentage — cmduse's thresholds.
    fn for_pct(&self, pct_used: f64) -> &'static str {
        if !self.colour {
            ""
        } else if pct_used >= 90.0 {
            self.red
        } else if pct_used >= 70.0 {
            self.yellow
        } else {
            self.green
        }
    }

    /// The percentage plus cmduse's gauge, and the row's only percentage in
    /// colour mode — the body drops its own `x% of limit` so the figure is not
    /// printed twice. The label is passed in because ARK's meter is the control
    /// plane's own figure (`given_pct`, so `53` never becomes `53.0`) while a
    /// local estimate carries our one decimal. Empty when colour is off, so the
    /// plain frame keeps its script-friendly column layout and its own share.
    fn bar_label(&self, pct_used: f64, label: &str) -> String {
        if !self.colour {
            return String::new();
        }
        format!(
            "{}{label:>5}%{} {}",
            self.for_pct(pct_used),
            self.reset,
            crate::render::gauge(pct_used, 100.0, self.bar_width),
        )
    }
}

/// AFP with thousands separators and no decimals. AFP is a countable quota, not
/// a currency: a tenth of a point is below the control plane's own noise (it
/// reports fractions, the console floors them).
pub fn afp(value: f64) -> String {
    let rounded = value.round() as i64;
    let digits = rounded.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    if rounded < 0 {
        format!("-{out}")
    } else {
        out
    }
}

/// Yuan, for prices only — never for metered usage, which is AFP.
pub fn yuan(value: f64) -> String {
    format!("¥{:.2}", (value * 100.0).round() / 100.0)
}

/// A percentage exactly as the control plane published it. ARK serves fractions
/// (`29.756678`), so this keeps one decimal; local percentages keep `pct`'s own
/// formatting.
fn given_pct(value: f64) -> String {
    if (value - value.round()).abs() < 1e-9 {
        format!("{}", value.round() as i64)
    } else {
        format!("{value:.1}")
    }
}

/// `YYYY-MM-DD` for a Unix day number — `cmduse_core::dates::civil_from_days`,
/// so the three binaries cannot drift on the calendar.
pub fn date_of(day: i64) -> String {
    cmduse_core::dates::civil_from_days(day)
}

fn shorten(path: &str) -> String {
    match std::env::var("HOME") {
        Ok(home) if path.starts_with(&home) => format!("~{}", &path[home.len()..]),
        _ => path.to_string(),
    }
}

/// The account meter's window boundary: its reset instant and the window's
/// length, so the row can measure elapsed share and pace on the server's clock.
fn meter_reset(meter: &crate::arkuse::api::Meter, dur_secs: Option<u64>) -> Option<(i64, u64)> {
    match (meter.reset_ms(), dur_secs) {
        (Some(at), Some(dur)) if dur > 0 => Some((at, dur)),
        _ => None,
    }
}

/// A locally cut window's boundary: the oldest row still inside the cut plus the
/// window's length, matching the Go side's rolling reset. `None` when the window
/// holds no rows, because `now + length` is not a reset the data supports.
fn rolling(report: &Report, totals: &Totals, dur_secs: i64) -> Option<(i64, u64)> {
    report
        .rolling_reset(totals, dur_secs)
        .map(|at| (at, dur_secs as u64))
}

#[allow(clippy::too_many_arguments)]
/// One window row's inputs. The control plane's meters and the local estimate
/// both go through this one builder, so the two branches cannot drift apart in
/// which fields a row carries or in the order it carries them.
///
/// Unlike Go, ARK publishes the quota itself (`total`), so the row can print a
/// true `used / quota` pair and a pace against it. The local branch has no
/// quota — it shows AFP alone, never a denominator this store cannot know.
struct RowSpec<'a> {
    label: &'a str,
    /// This store's own totals for the window.
    used: &'a Totals,
    /// The account's meter, when it answered.
    meter: Option<&'a crate::arkuse::api::Meter>,
    /// The window's reset instant and its length in seconds.
    reset: Option<(i64, u64)>,
    /// The plan's published quota for this window, used only when no meter
    /// answered — ARK publishes the split, so the local estimate can print the
    /// same `used / quota` pair the console does instead of AFP alone.
    quota: Option<f64>,
    /// Whether an even-burn figure belongs on this row: the monthly window alone
    /// is a budget, where "what even burn would have spent by now" is a fair
    /// comparison; the throttles above it would read as a spend target.
    pro_rata: bool,
}

fn window_line(ink: &Ink, spec: &RowSpec<'_>, now_ms: i64, catalog: &ark::Catalog) -> String {
    let now_secs = (now_ms / 1000).max(0) as u64;
    let reset_at = spec.reset.map(|(at, _)| at as f64);
    let dur_secs = spec.reset.map(|(_, dur)| dur);
    let elapsed = dur_secs.and_then(|d| cmduse_core::elapsed_pct(reset_at, d, Some(now_secs)));
    let reset = spec
        .reset
        .map(|(at, _)| duration(((at - now_ms) / 1000).max(0) as u64))
        .unwrap_or_default();
    let reset_text = if reset.is_empty() {
        String::new()
    } else if ink.colour {
        format!(" · resets in {reset}")
    } else {
        format!(" · resets {reset}")
    };
    let thru = elapsed
        .map(|p| format!(" · {}window {p:.1}% elapsed{}", ink.dim, ink.reset))
        .unwrap_or_default();
    // This store's AFP against the plan's published quota: the local branch's
    // percentage. It under-reads the console (the meter counts every client and
    // bills at its own coefficient), which is why the row says `est.`.
    let local_pct = spec
        .quota
        .filter(|quota| *quota > 0.0)
        .map(|quota| spec.used.afp / quota * 100.0);

    // Server branch: the quota is the server's own, so the pair and the pace are
    // exact. Local branch: the catalogue's quota, labelled as the estimate it is.
    let (body, tone, pct) = match spec.meter {
        Some(meter) => {
            let pace = spec
                .reset
                .and_then(|(at, d)| {
                    cmduse_core::pace_eta(Some(at as f64), d, meter.used, meter.quota, now_secs)
                        .map(|secs| duration(secs as u64))
                })
                .map(|eta| format!(" · {}on pace to hit cap in {eta}{}", ink.yellow, ink.reset))
                .unwrap_or_default();
            let by_now = match (spec.pro_rata, elapsed) {
                (true, Some(p)) => format!(
                    " · {}{} by now{}",
                    ink.dim,
                    afp(meter.quota * p / 100.0),
                    ink.reset
                ),
                _ => String::new(),
            };
            let flag = if meter.exceeded() {
                format!(" {}{}LIMIT EXCEEDED{}", ink.red, ink.bold, ink.reset)
            } else if !meter.status.eq_ignore_ascii_case("ok") {
                format!(" {}{}{}{}", ink.red, meter.status, ink.reset, "")
            } else {
                String::new()
            };
            let pct_tone = ink.for_pct(meter.percent);
            let share = if ink.colour {
                // The gauge already carries the share; printing it again here is
                // the duplication this row used to read as `28.5% ━━━ 28.5% of limit`.
                String::new()
            } else {
                format!(
                    " · {}{}% of limit{}",
                    pct_tone,
                    given_pct(meter.percent),
                    ink.reset
                )
            };
            let tail = format!("{reset_text}{flag}{pace}{thru}{by_now}");
            let body = format!(
                "{} / {} AFP{share} · {}{} local{}{tail}",
                afp(meter.used),
                afp(meter.quota),
                ink.dim,
                afp(spec.used.afp),
                ink.reset,
            );
            (body, pct_tone, Some(meter.percent))
        }
        None => {
            let quota = spec.quota.filter(|quota| *quota > 0.0);
            let head = match (quota, local_pct) {
                (Some(quota), Some(p)) => {
                    let share = if ink.colour {
                        format!("{}(est.){}", ink.dim, ink.reset)
                    } else {
                        format!(" · {}{p:.1}% of limit (est.){}", ink.for_pct(p), ink.reset)
                    };
                    format!("{} / {} AFP{share}", afp(spec.used.afp), afp(quota),)
                }
                _ => format!("{} AFP", afp(spec.used.afp)),
            };
            let pace = match (spec.reset, quota, local_pct) {
                (Some((at, d)), Some(quota), Some(_)) => {
                    cmduse_core::pace_eta(Some(at as f64), d, spec.used.afp, quota, now_secs)
                        .map(|secs| {
                            format!(
                                " · {}on pace to hit cap in {}{}",
                                ink.yellow,
                                duration(secs as u64),
                                ink.reset
                            )
                        })
                        .unwrap_or_default()
                }
                _ => String::new(),
            };
            let by_now = match (spec.pro_rata, quota, elapsed) {
                (true, Some(quota), Some(p)) => {
                    format!(
                        " · {}{} by now{}",
                        ink.dim,
                        afp(quota * p / 100.0),
                        ink.reset
                    )
                }
                _ => String::new(),
            };
            let body = format!(
                "{head} · {}{} · {} requests{}{pace}{reset_text}{thru}{by_now}",
                ink.dim,
                yuan(catalog.yuan(spec.used.afp)),
                compact(spec.used.requests),
                ink.reset,
            );
            (body, ink.for_pct(local_pct.unwrap_or(0.0)), local_pct)
        }
    };
    if ink.colour {
        let bar = pct
            .map(|p| {
                let label = match spec.meter {
                    Some(meter) => given_pct(meter.percent),
                    None => format!("{p:.1}"),
                };
                format!("{} ", ink.bar_label(p, &label))
            })
            .unwrap_or_default();
        format!(
            " {}{:<8}{} {}{}{body}{}\n",
            ink.bold, spec.label, ink.reset, bar, tone, ink.reset,
        )
    } else {
        format!("  {:<8} {body}\n", spec.label)
    }
}

/// One model's row: id, coefficient in force, AFP and requests this period. No
/// per-model limit exists on ARK — the quota is plan-level — so there is no USE
/// column to invent. The share of *period* AFP moved to `top_models`, so this
/// row states only what this model itself did.
fn model_row(ink: &Ink, model: &crate::arkuse::window::ModelUsage) -> String {
    let coef = format!("{:>5.2}", model.coef);
    let coef_cell = if ink.colour {
        format!("{}{coef}{}", ink.cyan, ink.reset)
    } else {
        coef
    };
    format!(
        "{:<28} {coef_cell} {:>9} {:>7}\n",
        model.id,
        afp(model.month.afp),
        compact(model.month.requests),
    )
}

/// The period's three biggest models, with their share of *all* use — month AFP
/// in one column pair, tokens (input + output) in the other.
///
/// The share used to hang off each model row as a single trailing `%` of AFP.
/// It moved here because a share only means something against the whole, and
/// the whole is what this block states; the row table below is per model with no
/// limit to divide by (the quota is plan-level, not per model). Tokens are
/// counted without cache reads: those run an order of magnitude larger and
/// would make every AFP share look like a rounding error.
fn top_models(ink: &Ink, report: &Report, count: usize) -> String {
    let tokens = |model: &crate::arkuse::window::ModelUsage| model.month.input + model.month.output;
    let total_afp = report.month.afp;
    let total_tokens: u64 = report.models.iter().map(tokens).sum();
    if report.models.is_empty() || (total_afp <= 0.0 && total_tokens == 0) {
        return String::new();
    }
    let mut out = format!(
        "\n{}TOP {} MODELS{} {} {} {} {}\n",
        ink.bold,
        count,
        ink.reset,
        ink.dim_on(format!("{:<15}", "by month AFP")),
        ink.dim_on(format!("{:>9}", "AFP")),
        ink.dim_on(format!("{:>8}", "SHARE")),
        ink.dim_on(format!("{:>10} {:>8}", "TOKENS", "SHARE")),
    );
    for model in report.models.iter().take(count) {
        let afp_cell = ink.cyan_on(format!(
            "{:>9} {:>8}",
            afp(model.month.afp),
            pct(model.month.afp, total_afp),
        ));
        out.push_str(&format!(
            "{:<28} {afp_cell} {:>10} {:>8}\n",
            model.id,
            compact(tokens(model)),
            pct(tokens(model) as f64, total_tokens as f64),
        ));
    }
    out
}

/// Whether the full legacy dashboard is in force. `--verbose` is shared by all
/// four binaries; each renderer keeps its own original layout for it. Tests
/// render the full layout through `render_verbose`; tests of the compact
/// default call `render_dashboard` directly.
static VERBOSE: AtomicBool = AtomicBool::new(cfg!(test));

/// Restore the full dashboard for this process (CLI `--verbose` only).
pub fn set_verbose(on: bool) {
    VERBOSE.store(on, Ordering::Relaxed);
}

/// `limit` rows to show; `usize::MAX` for all. The compact default is the
/// one-line-per-model dashboard; `--verbose` keeps the original frame.
pub fn render_text(
    report: &Report,
    db_path: &str,
    rows: usize,
    colour: bool,
    bar_width: usize,
) -> String {
    if VERBOSE.load(Ordering::Relaxed) {
        render_verbose(report, db_path, rows, colour, bar_width)
    } else {
        dashboard_frame(report, rows, colour, bar_width)
    }
}

/// The default dashboard, drawn through the shared frame: the control plane's
/// month leads in AFP, the shorter windows follow on one line, the period
/// aggregate sits under them, and one table carries each model's coefficient,
/// AFP and requests. The frame owns layout, percentage precision, the gauge and
/// wrapping; this file supplies only the rows.
pub fn render_dashboard(report: &Report, rows: usize, colour: bool) -> String {
    dashboard_frame(report, rows, colour, DEFAULT_BAR_WIDTH)
}

/// The same frame with the CLI's parsed gauge width (`--bar-width`).
fn dashboard_frame(report: &Report, rows: usize, colour: bool, bar_width: usize) -> String {
    crate::frame::render(
        &frame_of(report, rows),
        &crate::frame::RenderOptions {
            width: crate::ocuse::render::resolved_width(),
            colour,
            ascii: false,
            bar_width,
        },
    )
}

/// One countdown to a reset instant: no instant, an implausible one, or one
/// already past reads as absent, never as a guessed next boundary.
fn countdown(at_ms: Option<i64>, now_ms: i64) -> Option<String> {
    let at = at_ms.filter(|ms| *ms as f64 >= cmduse_core::wire::MIN_PLAUSIBLE_EPOCH_MS)?;
    let secs = (at - now_ms).max(0) / 1000;
    (secs > 0).then(|| duration(secs as u64))
}

/// The dashboard as a [`crate::frame::Frame`]: every row is a fact the source
/// gave, and the frame decides where it goes.
fn frame_of(report: &Report, rows: usize) -> crate::frame::Frame {
    use crate::frame::{Frame, ModelTable, PctSource, Unit, WindowRow};

    let catalog = ark::catalog();
    let plan = catalog.plan(&report.tier);
    let mut context: Vec<String> = Vec::new();
    if let Some(plan) = plan {
        context.push(plan.label.clone());
    }
    if !report.period_label.is_empty() {
        context.push(report.period_label.clone());
    }
    let mut frame = Frame {
        title: "Volcengine ARK".into(),
        plan: (!context.is_empty()).then(|| context.join(" · ")),
        // The period bounds are the server's own instants, so they print in the
        // offset the server cuts its windows in, never a local guess.
        period_end: report
            .period_end_ms
            .map(|ms| date_of((ms + report.offset_secs * 1000).div_euclid(86_400_000))),
        ..Frame::default()
    };
    let account = report.account.as_ref();

    // The month is the headline: it is the one budget a pro-rata figure and the
    // plan's whole quota belong to.
    let mut month = WindowRow {
        label: "Monthly".into(),
        unit: Unit::Afp,
        pct_source: PctSource::Local,
        bar: true,
        ..WindowRow::default()
    };
    match account.map(|account| &account.monthly) {
        Some(meter) => {
            month.used = meter.used;
            month.cap = Some(meter.quota);
            // The control plane serves a raw fraction; round once to the one
            // decimal its console shows before the verbatim server print.
            month.pct = Some((meter.percent * 10.0).round() / 10.0);
            month.pct_source = PctSource::Server;
            month.reset = countdown(meter.reset_ms(), report.now_ms);
        }
        None => {
            month.used = report.month.afp;
            let quota = report
                .window_quota(&catalog, catalog.windows.monthly)
                .filter(|quota| *quota > 0.0);
            month.cap = quota;
            month.pct = quota
                .filter(|_| report.month.requests > 0)
                .map(|quota| report.month.afp / quota * 100.0);
            month.bar = month.pct.is_some();
            match month.pct {
                // A reading exists: count down to the real period end.
                Some(_) => {
                    month.reset = report
                        .period_end_ms
                        .and_then(|end| countdown(Some(end), report.now_ms));
                }
                // No reading and no turns: the note is the whole fact. Nothing
                // has run in this window, so its reset has not started either,
                // and a countdown toward the boundary would claim a window the
                // source never measured. Say that instead of ticking.
                None if report.month.requests == 0 => {
                    month.note = Some("no usage yet · not started yet".into());
                }
                // Turns but no published quota: a real spend with no share to
                // divide by, still labelled as this store's estimate.
                None => {
                    month.note = Some(format!(
                        "{} AFP this month (local estimate)",
                        afp(report.month.afp)
                    ));
                    month.reset = report
                        .period_end_ms
                        .and_then(|end| countdown(Some(end), report.now_ms));
                }
            }
        }
    }
    frame.windows.push(month);

    // The shorter windows, each against its own quota. A window this store saw
    // no rows in prints a dash, never `0%`: an empty cut is not an empty window
    // on the plan, and only the control plane can say the latter.
    let empty = Totals::default();
    let mut short = vec![window_row(
        report,
        &catalog,
        "5h",
        account.map(|account| &account.five_hour),
        &report.five_hour,
        catalog.windows.five_hour,
    )];
    // Daily is part of this binary's brief (5h, day, wk, Monthly) whether or not
    // the control plane answered: a window with no reading prints `—`, never a
    // missing cell, because an absent cell reads as a window that does not exist.
    short.push(window_row(
        report,
        &catalog,
        "day",
        account.and_then(|account| account.daily.as_ref()),
        report.daily.as_ref().unwrap_or(&empty),
        catalog.windows.daily,
    ));
    short.push(window_row(
        report,
        &catalog,
        "wk",
        account.map(|account| &account.weekly),
        &report.weekly,
        catalog.windows.weekly,
    ));
    frame.windows.extend(short);

    frame.summary = Some(format!(
        "{} requests · {} AFP · {} tokens",
        compact(report.month.requests),
        afp(report.month.afp),
        compact(report.month.tokens()),
    ));

    let models: Vec<&crate::arkuse::window::ModelUsage> = report
        .models
        .iter()
        .filter(|model| model.month.afp > 0.0)
        .collect();
    let shown = models.len().min(rows);
    if !models.is_empty() {
        let mut table_rows: Vec<crate::frame::ModelRow> = models
            .iter()
            .take(shown)
            .map(|model| crate::frame::ModelRow {
                name: model.id.clone(),
                cells: vec![
                    format!("{:.2}", model.coef),
                    afp(model.month.afp),
                    compact(model.month.requests),
                ],
            })
            .collect();
        if models.len() > shown {
            table_rows.push(crate::frame::ModelRow {
                name: format!("… {} more", models.len() - shown),
                cells: Vec::new(),
            });
        }
        frame.table = Some(ModelTable {
            title: "Models".into(),
            columns: ["MODEL", "COEF", "AFP", "REQ"].map(str::to_string).to_vec(),
            rows: table_rows,
        });
    }
    frame.footnotes = dashboard_notes(report, plan, &catalog);
    frame
}

/// One short window: the control plane's meter when it answered, else this
/// store's cut against the plan's published share of its monthly AFP.
fn window_row(
    report: &Report,
    catalog: &ark::Catalog,
    label: &str,
    meter: Option<&crate::arkuse::api::Meter>,
    totals: &Totals,
    share: f64,
) -> crate::frame::WindowRow {
    use crate::frame::{PctSource, Unit, WindowRow};

    match meter {
        Some(meter) => WindowRow {
            label: label.into(),
            used: meter.used,
            cap: Some(meter.quota),
            unit: Unit::Afp,
            // ARK serves a raw fraction (`8.501914285714287`); round once to
            // the one decimal its console shows, then print it verbatim.
            pct: Some((meter.percent * 10.0).round() / 10.0),
            pct_source: PctSource::Server,
            reset: countdown(meter.reset_ms(), report.now_ms),
            note: None,
            bar: false,
            ..WindowRow::default()
        },
        None => {
            let quota = report
                .window_quota(catalog, share)
                .filter(|quota| *quota > 0.0);
            WindowRow {
                label: label.into(),
                used: totals.afp,
                cap: quota,
                unit: Unit::Afp,
                pct: quota
                    .filter(|_| totals.requests > 0)
                    .map(|quota| totals.afp / quota * 100.0),
                pct_source: PctSource::Local,
                reset: None,
                note: None,
                bar: false,
                ..WindowRow::default()
            }
        }
    }
}

/// The dim facts under the table, one fact per line: the plan's own line, then
/// what reconciles the two sources, then the formula that makes them differ.
fn dashboard_notes(
    report: &Report,
    plan: Option<&ark::Plan>,
    catalog: &ark::Catalog,
) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(plan) = plan {
        let windows = &catalog.windows;
        // Two facts, two footnotes. On one line the window split pushed the
        // plan line past the frame width, and a wrapped row opened with the
        // `·` separator. Each cell stays whole on its own row instead.
        out.push(format!(
            "plan: {} {} · {} AFP/mo · {}",
            plan.label,
            yuan(plan.price),
            afp(plan.afp),
            catalog.currency,
        ));
        out.push(format!(
            "windows 5h {:.0}% · day {:.0}% · wk {:.0}% · month {:.0}%",
            windows.five_hour * 100.0,
            windows.daily * 100.0,
            windows.weekly * 100.0,
            windows.monthly * 100.0,
        ));
    }
    if let Some(account) = &report.account {
        let mut parts: Vec<String> = Vec::new();
        if let Some(delta) = report.reconcile() {
            parts.push(format!("local vs meter {delta:+.1}%"));
        }
        if let Some(per) = report.afp_per_request() {
            parts.push(format!("{} AFP/request", afp(per)));
        }
        if let Some(burn) = report.burn_per_day() {
            parts.push(format!("{} AFP/day at this pace", afp(burn)));
        }
        if !parts.is_empty() {
            out.push(format!("{}: {}", account.profile, parts.join(" · ")));
        }
    }
    // Two facts, two rows: the formula is guaranteed to fit a 60-column frame
    // in bytes, where the combined line did not and re-wrapped mid-cell.
    out.push("AFP = (input + cache read + output) × coef / 10,000".into());
    out.push("1 AFP = ¥0.002".into());
    out.push(match report.account {
        Some(_) => "windows: ARK control plane (server); model rows: this store".into(),
        None => "windows: this store's rolling cuts (local)".into(),
    });
    if let Some(why) = &report.account_error {
        out.push(format!("usage API: {why}"));
    }
    out
}
/// The original full dashboard, kept for `--verbose` and pinned byte-for-byte
/// by `verbose_renders_yesterday_output_byte_for_byte`.
pub fn render_verbose(
    report: &Report,
    db_path: &str,
    rows: usize,
    colour: bool,
    bar_width: usize,
) -> String {
    let ink = Ink::new(colour).width(bar_width);
    let catalog = ark::catalog();
    let c = |text: String| ink.cyan_on(text);
    let mut out = String::new();
    let tier_label = catalog
        .plan(&report.tier)
        .map(|p| p.label.clone())
        .unwrap_or_else(|| report.tier.clone());
    // The extra local clients on the same plan, named beside the store: their
    // calls are in the AFP below, so the header has to say so.
    let extra: Vec<&str> = report
        .clients
        .iter()
        .map(String::as_str)
        .filter(|client| *client != crate::stores::OPENCODE)
        .collect();
    let extra = if extra.is_empty() {
        String::new()
    } else {
        format!(" + {}", extra.join(", "))
    };
    out.push_str(&format!(
        "{}Volcengine ARK usage{} — agent plan {}, from {}{}{}{}\n",
        ink.bold,
        ink.reset,
        tier_label,
        ink.dim,
        shorten(db_path),
        extra,
        ink.reset,
    ));
    let end = report
        .period_end_ms
        .map(|ms| {
            format!(
                " · ends {}",
                date_of((ms + report.offset_secs * 1000).div_euclid(86_400_000))
            )
        })
        .unwrap_or_default();
    let start = date_of((report.since_ms + report.offset_secs * 1000).div_euclid(86_400_000));
    // The period line states the one share the whole dashboard is about: how
    // much of the plan's monthly quota is gone. It is the control plane's own
    // number, so it prints as it arrived (`53`, never `53.0`) and is absent —
    // not estimated — when no account answered, because the local cut has no
    // quota of its own to divide by.
    let used = report
        .account
        .as_ref()
        .map(|account| format!(" · {}% of limit", c(given_pct(account.monthly.percent))))
        .unwrap_or_default();
    out.push_str(&format!(
        "period: {start}{end} · {} requests · {} AFP ({}) · {} in / {} out tokens{used}\n",
        c(compact(report.month.requests)),
        c(afp(report.month.afp)),
        c(yuan(catalog.yuan(report.month.afp))),
        c(compact(report.month.input)),
        c(compact(report.month.output)),
    ));
    if let Some(plan) = catalog.plan(&report.tier) {
        out.push_str(&format!(
            "{}plan: {} {} · {} AFP/mo · {} · {} windows{}",
            ink.dim,
            plan.label,
            yuan(plan.price),
            afp(plan.afp),
            catalog.currency,
            if report.account.is_some() {
                "metered by the control plane"
            } else {
                "local estimate"
            },
            ink.reset,
        ));
        out.push('\n');
    }

    match &report.account {
        Some(account) => {
            out.push_str(&format!(
                "\n{}AGENT PLAN{} {}\n",
                ink.bold,
                ink.reset,
                ink.dim_on(
                    "(account meters — what the Volcengine console reports; AFP beside them is this store's own estimate)"
                        .into()
                ),
            ));
            let monthly_dur = report
                .period_end_ms
                .map(|end| ((end - report.since_ms) / 1000).max(0) as u64);
            let daily_local = report.daily.clone().unwrap_or_default();
            let mut windows: Vec<(&str, &crate::arkuse::api::Meter, &Totals, Option<u64>, bool)> =
                vec![(
                    "5-hour",
                    &account.five_hour,
                    &report.five_hour,
                    Some(crate::arkuse::window::FIVE_HOUR_SECS as u64),
                    false,
                )];
            if let Some(daily) = &account.daily {
                windows.push((
                    "Daily",
                    daily,
                    &daily_local,
                    Some(crate::arkuse::window::DAY_SECS as u64),
                    false,
                ));
            }
            windows.push((
                "Weekly",
                &account.weekly,
                &report.weekly,
                Some(crate::arkuse::window::WEEKLY_SECS as u64),
                false,
            ));
            windows.push((
                "Monthly",
                &account.monthly,
                &report.month,
                monthly_dur,
                true,
            ));
            for (label, meter, used, dur, pro_rata) in windows {
                // A just-reset block answers without `reset_at` (measured
                // 2026-10-20: `{"label":"5h","total":10000,"percent":0}`), so
                // fall back to the store's own rolling boundary rather than
                // drop the countdown the row is asked for.
                let reset = meter_reset(meter, dur)
                    .or_else(|| dur.and_then(|dur| rolling(report, used, dur as i64)));
                out.push_str(&window_line(
                    &ink,
                    &RowSpec {
                        label,
                        used,
                        meter: Some(meter),
                        reset,
                        quota: None,
                        pro_rata,
                    },
                    report.now_ms,
                    &catalog,
                ));
            }
            // Reconciliation is the point of holding both sources: the meter is
            // account-wide, the store is this machine, so a gap is either another
            // client or an unmodelled item — worth printing, never hidden.
            let mut notes: Vec<String> = Vec::new();
            if let Some(delta) = report.reconcile() {
                notes.push(format!("local vs meter {:+.1}%", delta));
            }
            if let Some(per) = report.afp_per_request() {
                notes.push(format!("{} AFP/request", afp(per)));
            }
            if let Some(burn) = report.burn_per_day() {
                notes.push(format!("{} AFP/day at this pace", afp(burn)));
            }
            if !notes.is_empty() {
                out.push_str(&format!(
                    "{}    {} · {}{}\n",
                    ink.dim,
                    account.profile,
                    notes.join(" · "),
                    ink.reset,
                ));
            }
        }
        None => {
            out.push_str(&format!(
                "\n{}AGENT PLAN{} {}\n",
                ink.bold,
                ink.reset,
                ink.dim_on("(estimated locally: no control-plane answer, so AFP alone)".into()),
            ));
            if let Some(why) = &report.account_error {
                out.push_str(&format!("{}   usage API: {why}{}\n", ink.dim, ink.reset));
            }
            let monthly_dur = report
                .period_end_ms
                .map(|end| ((end - report.since_ms) / 1000).max(0) as u64);
            // No meter: the catalogue's published split stands in for the
            // quota, and the reset comes from the oldest row still inside the
            // rolling cut — never a fabricated `now + length`.
            let five_reset = rolling(
                report,
                &report.five_hour,
                crate::arkuse::window::FIVE_HOUR_SECS,
            );
            let week_reset = rolling(report, &report.weekly, crate::arkuse::window::WEEKLY_SECS);
            out.push_str(&window_line(
                &ink,
                &RowSpec {
                    label: "5-hour",
                    used: &report.five_hour,
                    meter: None,
                    reset: five_reset,
                    quota: report.window_quota(&catalog, catalog.windows.five_hour),
                    pro_rata: false,
                },
                report.now_ms,
                &catalog,
            ));
            out.push_str(&window_line(
                &ink,
                &RowSpec {
                    label: "Weekly",
                    used: &report.weekly,
                    meter: None,
                    reset: week_reset,
                    quota: report.window_quota(&catalog, catalog.windows.weekly),
                    pro_rata: false,
                },
                report.now_ms,
                &catalog,
            ));
            out.push_str(&window_line(
                &ink,
                &RowSpec {
                    label: "Monthly",
                    used: &report.month,
                    meter: None,
                    reset: report.period_end_ms.zip(monthly_dur),
                    quota: report.window_quota(&catalog, catalog.windows.monthly),
                    pro_rata: true,
                },
                report.now_ms,
                &catalog,
            ));
        }
    }

    out.push_str(&top_models(&ink, report, 3));
    // The header carries the row's own widths so the two cannot drift: every
    // label is right-aligned in the field its cell occupies, and the name field
    // is left-aligned to the model id.
    out.push_str(&format!(
        "\n{}{:<28} {:>5} {:>9} {:>7}{}\n",
        ink.bold, "MODEL", "COEF", "AFP", "REQ", ink.reset
    ));
    for model in report.models.iter().take(rows) {
        out.push_str(&model_row(&ink, model));
    }
    if report.models.len() > rows {
        out.push_str(&format!(
            "{}\n",
            ink.dim_on(format!("… {} more", report.models.len() - rows))
        ));
    }
    // The subtlety that makes local AFP disagree with the meter: composition.
    out.push_str(&format!(
        "\n{}\n",
        ink.dim_on(
            "AFP = (input + cache_read + output) × coefficient / 10,000; the coefficient is the plan's own and a promo halves it until its date."
                .into()
        ),
    ));
    if report.account.is_some() {
        out.push_str(&format!(
            "{}\n",
            ink.dim_on(
                "The windows are the account's own cuts (5h block, Monday week, subscription month); the model AFP is this machine inside them."
                    .into()
            )
        ));
    } else {
        out.push_str(&format!(
            "{}\n",
            ink.dim_on(
                "Windows are rolling 5h / 7d / calendar month cuts, local only — not the control plane's anchors."
                    .into()
            )
        ));
    }
    out
}

/// One watch frame: the dashboard, then an AFP-burst sparkline when the 5-hour
/// figure has moved since the previous refresh. No trailing newline — the caller
/// appends its own status line and `redraw_frame` (cmduse's) parks the cursor
/// there, which is what lets the countdown rewrite a single line per second.
pub fn watch_frame(
    report: &Report,
    db_path: &str,
    rows: usize,
    colour: bool,
    history: &[f64],
    interval_secs: u64,
    bar_width: usize,
) -> String {
    let ink = Ink::new(colour);
    let mut out = render_text(report, db_path, rows, colour, bar_width);
    if history.len() >= 2 && history.iter().any(|v| *v > 0.0) {
        out.push_str(&format!(
            "{}AFP bursts ({}s samples){} {}\n",
            ink.dim,
            interval_secs,
            ink.reset,
            crate::render::sparkline(history),
        ));
    }
    out.trim_end_matches('\n').to_string()
}

/// Minimal one-line dashboard for terminals too small for the full frame.
pub fn compact_line(report: &Report, history: &[f64], colour: bool) -> String {
    let ink = Ink::new(colour);
    let catalog = ark::catalog();
    let spark = if history.len() >= 2 && history.iter().any(|v| *v > 0.0) {
        format!(
            " {}{}{}",
            ink.dim,
            crate::render::sparkline(history),
            ink.reset
        )
    } else {
        String::new()
    };
    let window_share = match &report.account {
        Some(account) => format!(
            " · 5h {} · wk {} · mo {}",
            ink.cyan_on(format!("{}%", given_pct(account.five_hour.percent))),
            ink.cyan_on(format!("{}%", given_pct(account.weekly.percent))),
            ink.cyan_on(format!("{}%", given_pct(account.monthly.percent))),
        ),
        None => format!(" · 5h {}", ink.cyan_on(afp(report.five_hour.afp))),
    };
    format!(
        "{}ARK{} {} AFP ({}) month{window_share}{spark}",
        ink.bold,
        ink.reset,
        ink.cyan_on(afp(report.month.afp)),
        ink.cyan_on(yuan(catalog.yuan(report.month.afp))),
    )
}

/// arkuse's statusline: cmduse's `{key}` template engine
/// (`report_render::render_template`) resolved against this report's own
/// placeholders.
///
/// Placeholders (case-insensitive):
///   {plan} {tier} {period}                 tier id / period label
///   {month} {month_pct} {month_bar}
///   {five_hour} {five_hour_pct} {five_hour_bar}   (aliases {5h} {5h_pct} {5h_bar})
///   {weekly} {weekly_pct} {weekly_bar}            (aliases {wk} {wk_pct} {wk_bar})
///   {yuan} {yuan_month}                    this store's AFP in yuan
///   {models}                               top model by period AFP
pub fn statusline_template(
    report: &Report,
    plan_id: &str,
    tpl: &str,
    colours: bool,
    ascii: bool,
    bar_width: usize,
) -> String {
    let ink = Ink::new(colours);
    let catalog = ark::catalog();
    let account = report.account.as_ref();
    let quota_of = |share: f64| report.window_quota(&catalog, share);
    // The console's own percentage when it answered, else this store's AFP
    // against the plan's published split — but only for a window this machine's
    // cut actually saw rows in. A window with no reading prints `—`, never `0%`:
    // an empty cut is not an empty window on the plan.
    let pct_of =
        |meter: Option<&crate::arkuse::api::Meter>, totals: &Totals, share: f64| match meter {
            Some(meter) => Some(meter.percent),
            None if totals.requests > 0 => quota_of(share)
                .filter(|quota| *quota > 0.0)
                .map(|quota| totals.afp / quota * 100.0),
            None => None,
        };
    let share_of = |pct: Option<f64>| match pct {
        Some(pct) => format!("{}%", given_pct(pct)),
        None => "—".into(),
    };
    let share_bar = |pct: Option<f64>| match pct {
        Some(pct) => crate::report_render::bar(pct, bar_width, ascii, colours),
        None => String::new(),
    };
    // A window's boundary: the server's reset, else the oldest row still inside
    // the rolling cut plus the window's length.
    let reset_of =
        |meter: Option<&crate::arkuse::api::Meter>, totals: &Totals, dur: i64| match meter
            .and_then(|m| m.reset_ms())
        {
            Some(at) => Some((at, dur as u64)),
            None => report.rolling_reset(totals, dur).map(|at| (at, dur as u64)),
        };
    let eta_of = |reset: Option<(i64, u64)>, used: f64, quota: Option<f64>| -> Option<String> {
        let (at, dur) = reset?;
        let quota = quota?;
        let secs = cmduse_core::pace_eta(
            Some(at as f64),
            dur,
            used,
            quota,
            (report.now_ms / 1000).max(0) as u64,
        )?;
        Some(format!("on pace to hit cap in {}", duration(secs as u64)))
    };
    let h5_pct = pct_of(
        account.map(|a| &a.five_hour),
        &report.five_hour,
        catalog.windows.five_hour,
    );
    let wk_pct = pct_of(
        account.map(|a| &a.weekly),
        &report.weekly,
        catalog.windows.weekly,
    );
    let month_pct = pct_of(
        account.map(|a| &a.monthly),
        &report.month,
        catalog.windows.monthly,
    );
    let h5_eta = eta_of(
        reset_of(
            account.map(|a| &a.five_hour),
            &report.five_hour,
            crate::arkuse::window::FIVE_HOUR_SECS,
        ),
        report.five_hour.afp,
        quota_of(catalog.windows.five_hour),
    )
    .unwrap_or_default();
    let wk_eta = eta_of(
        reset_of(
            account.map(|a| &a.weekly),
            &report.weekly,
            crate::arkuse::window::WEEKLY_SECS,
        ),
        report.weekly.afp,
        quota_of(catalog.windows.weekly),
    )
    .unwrap_or_default();
    let cash = |value: f64| ink.cyan_on(afp(value));
    let top = report
        .models
        .first()
        .map(|m| m.id.clone())
        .unwrap_or_else(|| "—".into());
    let replacements: Vec<(&str, String)> = vec![
        ("plan", plan_id.to_string()),
        ("tier", plan_id.to_string()),
        ("period", report.period_label.clone()),
        ("month", cash(report.month.afp)),
        ("month_pct", share_of(month_pct)),
        ("month_bar", share_bar(month_pct)),
        ("five_hour", cash(report.five_hour.afp)),
        ("5h", cash(report.five_hour.afp)),
        ("five_hour_pct", share_of(h5_pct)),
        ("5h_pct", share_of(h5_pct)),
        ("five_hour_bar", share_bar(h5_pct)),
        ("5h_bar", share_bar(h5_pct)),
        ("5h_eta", h5_eta),
        ("weekly", cash(report.weekly.afp)),
        ("wk", cash(report.weekly.afp)),
        ("weekly_pct", share_of(wk_pct)),
        ("wk_pct", share_of(wk_pct)),
        ("weekly_bar", share_bar(wk_pct)),
        ("wk_bar", share_bar(wk_pct)),
        ("wk_eta", wk_eta),
        ("yuan", yuan(catalog.yuan(report.month.afp))),
        ("yuan_month", yuan(catalog.yuan(report.month.afp))),
        ("models", top),
    ];
    crate::report_render::render_template(tpl, |key| {
        let lower = key.to_ascii_lowercase();
        replacements
            .iter()
            .find(|(name, _)| *name == lower)
            .map(|(_, value)| value.clone())
            .unwrap_or_default()
    })
}

pub fn statusline_json(report: &Report, plan_id: &str) -> String {
    let catalog = ark::catalog();
    let quota_of = |share: f64| report.window_quota(&catalog, share);
    serde_json::json!({
        "plan": plan_id,
        "period": report.period_label,
        "source": "opencode",
        // The shared names a statusline consumer already reads; here they carry
        // AFP, because AFP is this plan's currency. The caps are the plan's
        // published split of its monthly AFP, so a consumer never has to hold a
        // table of its own.
        "monthSpent": report.month.afp,
        "monthCap": quota_of(catalog.windows.monthly),
        "fiveHourSpent": report.five_hour.afp,
        "fiveHourCap": quota_of(catalog.windows.five_hour),
        "weeklySpent": report.weekly.afp,
        "weeklyCap": quota_of(catalog.windows.weekly),
        "model": report.models.first().map(|m| m.id.clone()),
        // The aliases keep their cmduse meaning; AFP has no credit remainder,
        // so that one stays null rather than a fabricated zero.
        "fiveHourUsed": report.five_hour.afp,
        "weeklyUsed": report.weekly.afp,
        "monthlyRemaining": serde_json::Value::Null,
        // Unit-specific extras: AFP is this plan's currency and the control
        // plane's meters have no counterpart on the other three binaries.
        "afp": {
            "fiveHour": report.five_hour.afp,
            "weekly": report.weekly.afp,
            "monthly": report.month.afp,
            "yuan": catalog.yuan(report.month.afp),
        },
        "account": report.account.as_ref().map(usage_json),
        "accountError": report.account_error,
        "periodEnd": report.period_end_ms,
        // The same three states the dashboard JSON names: the console's own
        // reading, this store's division of it, or nothing measured at all.
        // A consumer computing its own percentage must not read `0` as a
        // measurement when no source answered.
        "meterSource": report.meter_basis(),
    })
    .to_string()
}

/// One meter as JSON, with the server's own figures preserved — the percentage
/// is the console's, not a recomputation.
/// One window as this store measures it: AFP, the plan's published quota, the
/// percentage against it, and the boundary its row counts down to.
///
/// `measured` is whether this machine's cut actually saw rows in the window. A
/// cut that saw none prints no `percent` — `null`, never `0` — because an empty
/// cut of this store is not an empty window on the plan; `basis` says which of
/// the three states produced the figure, so a consumer never reads a local
/// division as the console's meter and never reads "unmeasured" as "zero".
fn window_json(
    totals: &Totals,
    quota: Option<f64>,
    reset_ms: Option<i64>,
    measured: bool,
) -> serde_json::Value {
    let basis = if measured { "local" } else { "none" };
    serde_json::json!({
        "afp": totals.afp,
        "requests": totals.requests,
        "quota": quota,
        "basis": basis,
        "percent": match (measured, quota.filter(|quota| *quota > 0.0)) {
            (true, Some(quota)) => Some(totals.afp / quota * 100.0),
            _ => None,
        },
        "resetAt": reset_ms,
    })
}

fn meter_json(meter: &crate::arkuse::api::Meter) -> serde_json::Value {
    serde_json::json!({
        "used": meter.used,
        "total": meter.quota,
        "percent": meter.percent,
        "status": meter.status,
        "resetsAt": meter.resets_at,
        "resetAt": meter.reset_ms(),
    })
}

/// Every window the control plane answered, keeping the plan's own shape — a
/// text-only workload has no `daily` period, so that key is simply absent.
fn usage_json(usage: &crate::arkuse::api::Usage) -> serde_json::Value {
    serde_json::json!({
        "profile": usage.profile,
        "tier": usage.tier,
        "fiveHour": meter_json(&usage.five_hour),
        "daily": usage.daily.as_ref().map(meter_json),
        "weekly": meter_json(&usage.weekly),
        "monthly": meter_json(&usage.monthly),
    })
}

pub fn render_json(report: &Report) -> String {
    let catalog = ark::catalog();
    let totals = |t: &Totals| {
        serde_json::json!({
            "afp": t.afp,
            "requests": t.requests,
            "tokensIn": t.input,
            "tokensOut": t.output,
            "cacheRead": t.cache_read,
            "cacheWrite": t.cache_write,
        })
    };
    let models: serde_json::Map<String, serde_json::Value> = report
        .models
        .iter()
        .map(|m| {
            (
                m.id.clone(),
                serde_json::json!({
                    "coef": m.coef,
                    "month": totals(&m.month),
                    "fiveHour": totals(&m.five_hour),
                    "weekly": totals(&m.weekly),
                }),
            )
        })
        .collect();
    serde_json::json!({
        "source": "opencode",
        "scope": "local",
        // Every local client the figures came from — opencode's own store plus
        // any of `dsh` / `pi` that ran this plan's traffic. Additive.
        "clients": &report.clients,
        "plan": report.tier,
        "profile": report.profile,
        "generatedAt": report.now_ms,
        "periodStart": report.since_ms,
        // Period bounds in epoch ms, mirroring ocuse/cmduse (`periodStartAt`/
        // `periodEndAt`); `periodStart` stays for existing readers.
        "periodStartAt": report.since_ms,
        "periodEndAt": report.period_end_ms,
        "periodEnd": report.period_end_ms
            .map(|ms| date_of((ms + report.offset_secs * 1000).div_euclid(86_400_000))),
        "monthInferred": report.month_inferred,
        "summary": {
            "afp": report.month.afp,
            "yuan": ark::catalog().yuan(report.month.afp),
            "requests": report.month.requests,
            "tokensIn": report.month.input,
            "tokensOut": report.month.output,
            "cacheRead": report.month.cache_read,
        },
        "fiveHour": totals(&report.five_hour),
        "weekly": totals(&report.weekly),
        "monthly": totals(&report.month),
        "daily": report.daily.as_ref().map(totals),
        // This store's view of each window against the plan's published quota —
        // the same pair the dashboard prints, so a consumer without the account
        // answer still gets a percentage and a boundary. `measured` is whether
        // this machine's cut saw rows: a window it saw none of carries no
        // `percent` and `basis: "none"`, so an unmeasured window can never read
        // as a measured zero.
        "windows": {
            "fiveHour": window_json(
                &report.five_hour,
                report.window_quota(&catalog, catalog.windows.five_hour),
                report.rolling_reset(&report.five_hour, crate::arkuse::window::FIVE_HOUR_SECS),
                report.five_hour.requests > 0,
            ),
            "weekly": window_json(
                &report.weekly,
                report.window_quota(&catalog, catalog.windows.weekly),
                report.rolling_reset(&report.weekly, crate::arkuse::window::WEEKLY_SECS),
                report.weekly.requests > 0,
            ),
            "monthly": window_json(
                &report.month,
                report.window_quota(&catalog, catalog.windows.monthly),
                report.period_end_ms,
                report.month.requests > 0,
            ),
        },
        // Which source produced the window figures a dashboard shows: the
        // control plane's own meters (`account`), this store's cut of them
        // (`local`), or nothing at all (`none` — no meter answered and no turn
        // landed in any window). Same key name oduse uses, so a consumer never
        // branches per binary; a real zero and no reading are different facts
        // and must not have to be inferred from the number.
        "meterSource": report.meter_basis(),
        "account": report.account.as_ref().map(|account| {
            let mut body = serde_json::json!({
                "profile": account.profile,
                "tier": account.tier,
                "fiveHour": meter_json(&account.five_hour),
                "weekly": meter_json(&account.weekly),
                "monthly": meter_json(&account.monthly),
            });
            if let Some(daily) = &account.daily {
                body["daily"] = meter_json(daily);
            }
            body
        }),
        "accountError": report.account_error,
        "reconciledPct": report.reconcile(),
        "afpPerRequest": report.afp_per_request(),
        "models": models,
    })
    .to_string()
}

/// The tier catalogue: what each plan costs, what quota it grants, and how that
/// quota is split across the windows. The window figures are the plan's own
/// fractions of its monthly AFP — the same table the console shows per tier.
pub fn plans_text(colour: bool) -> String {
    let ink = Ink::new(colour);
    let catalog = ark::catalog();
    let mut out = format!(
        "{}{:<8} {:>9} {:>9} {:>10} {:>10} {:>10}{}\n",
        ink.bold, "TIER", "YUAN/MO", "AFP/MO", "5H AFP", "DAILY AFP", "WK AFP", ink.reset
    );
    for plan in &catalog.plans {
        out.push_str(&format!(
            "{:<8} {:>9} {:>9} {:>10} {:>10} {:>10}\n",
            plan.label,
            ink.cyan_on(yuan(plan.price)),
            ink.cyan_on(afp(plan.afp)),
            afp(plan.afp * catalog.windows.five_hour),
            afp(plan.afp * catalog.windows.daily),
            afp(plan.afp * catalog.windows.weekly),
        ));
        if let Some(promo) = &plan.promo {
            out.push_str(&format!(
                "{}{} for {} months, until {}{}\n",
                ink.dim,
                yuan(promo.price),
                promo.months.unwrap_or(1),
                promo.until,
                ink.reset,
            ));
        }
    }
    out.push_str(&format!(
        "\n{}1 AFP = ¥{:.3} at every tier · 1,000 AFP = {}{}\n",
        ink.dim,
        catalog.afp_yuan,
        yuan(catalog.yuan(1000.0)),
        ink.reset,
    ));
    if !catalog.enterprise.is_empty() {
        out.push_str(&format!(
            "\n{}ENTERPRISE{} {}\n",
            ink.bold,
            ink.reset,
            ink.dim_on(
                "(seat-based; AFP is metered per seat and the personal usage API does not expose it)"
                    .into()
            ),
        ));
        for plan in &catalog.enterprise {
            out.push_str(&format!(
                "  {:<22} {}\n",
                plan.label,
                ink.cyan_on(format!("{}/seat/mo", yuan(plan.price))),
            ));
        }
    }
    if let Some(note) = catalog.notes.get("windows") {
        out.push_str(&format!("\n{}{}{}\n", ink.dim, note, ink.reset));
    }
    out
}

pub fn plans_json() -> String {
    let catalog = ark::catalog();
    serde_json::json!({
        "source": catalog.source,
        "extractedAt": catalog.extracted_at,
        "currency": catalog.currency,
        "afpYuan": catalog.afp_yuan,
        "windows": {
            "fiveHour": catalog.windows.five_hour,
            "daily": catalog.windows.daily,
            "weekly": catalog.windows.weekly,
            "monthly": catalog.windows.monthly,
        },
        "plans": catalog.plans.iter().map(|p| serde_json::json!({
            "id": p.id,
            "label": p.label,
            "price": p.price,
            "listPrice": p.list_price,
            "afp": p.afp,
            "promo": p.promo.as_ref().map(|promo| serde_json::json!({
                "price": promo.price,
                "until": promo.until,
                "months": promo.months,
            })),
        })).collect::<Vec<_>>(),
        "enterprise": catalog.enterprise.iter().map(|p| serde_json::json!({
            "id": p.id,
            "label": p.label,
            "price": p.price,
        })).collect::<Vec<_>>(),
        "modelCount": catalog.models.len(),
    })
    .to_string()
}

/// `y` yuan per million tokens at a coefficient — the same quantity the docs
/// publish per model, so a reader can check a coefficient without arithmetic:
/// 1M tokens × coef / 10,000 = 100·coef AFP, and 1 AFP = ¥0.002.
fn yuan_per_million(coef: f64, afp_yuan: f64) -> f64 {
    1_000_000.0 * coef / 10_000.0 * afp_yuan
}

/// The model catalogue with its coefficient in force today. `gated` keeps only
/// what `plan_id` grants; the table always says which tier a model needs, because
/// the plan you hold changes what you can call.
pub fn models_text(plan_id: &str, gated: bool, colour: bool) -> String {
    let ink = Ink::new(colour);
    let catalog = ark::catalog();
    let now = crate::arkuse::window::now_ms();
    let mut out = format!(
        "{}{:<30} {:>6} {:>7} {:>10} {:>8} {:>8}{}\n",
        ink.bold, "MODEL", "KIND", "COEF", "YUAN/1M", "MIN", "GRANTED", ink.reset
    );
    for model in &catalog.models {
        let granted = catalog.grants(plan_id, &model.min_plan);
        if gated && !granted {
            continue;
        }
        let coef = ark::effective_coef(model, now);
        let promo = model.promo_coef.map(|_| {
            format!(
                " (promo until {})",
                model.promo_until.as_deref().unwrap_or("?")
            )
        });
        let coef_cell = ink.cyan_on(format!("{coef:.2}"));
        out.push_str(&format!(
            "{:<30} {:>6} {:>7} {:>10} {:>8} {:>8}",
            model.id,
            model.kind,
            coef_cell,
            format!("{:.2}", yuan_per_million(coef, catalog.afp_yuan)),
            model.min_plan,
            if granted { "yes" } else { "no" },
        ));
        if let Some(promo) = promo {
            out.push_str(&format!("{}{promo}{}", ink.dim, ink.reset));
        }
        out.push('\n');
    }
    out
}

/// One JSON object per line, mirroring `models_text` — the shape cmduse's own
/// `models --json` uses, so a consumer pipes either binary the same way.
pub fn models_json(plan_id: &str, gated: bool) -> String {
    let catalog = ark::catalog();
    let now = crate::arkuse::window::now_ms();
    let mut lines: Vec<String> = Vec::new();
    for model in &catalog.models {
        let granted = catalog.grants(plan_id, &model.min_plan);
        if gated && !granted {
            continue;
        }
        let coef = ark::effective_coef(model, now);
        lines.push(
            serde_json::json!({
                "id": model.id,
                "name": model.name,
                "kind": model.kind,
                "coef": coef,
                "baseCoef": model.coef,
                "promoCoef": model.promo_coef,
                "promoUntil": model.promo_until,
                "yuanPerMillion": yuan_per_million(coef, catalog.afp_yuan),
                "minPlan": model.min_plan,
                "granted": granted,
            })
            .to_string(),
        );
    }
    lines.join("\n")
}

/// One model's period record: what it cost in AFP, where that AFP sits in each
/// window, and how much of the period it accounts for.
pub fn model_text(report: &Report, id: &str, colour: bool) -> String {
    let ink = Ink::new(colour);
    let Some(model) = report.models.iter().find(|m| m.id == id) else {
        return format!("{id}: no usage in the period\n");
    };
    let row =
        |label: &str, value: String| format!("  {}{value}\n", ink.dim_on(format!("{label:<10}")));
    let mut out = format!(
        "{} {}\n",
        ink.bold_on(model.id.clone()),
        ink.dim_on(format!("({})", model.provider)),
    );
    out.push_str(&row(
        "coef",
        ink.cyan_on(format!(
            "{:.2} · {} per million tokens",
            model.coef,
            yuan(yuan_per_million(model.coef, ark::catalog().afp_yuan))
        )),
    ));
    out.push_str(&row(
        "month",
        ink.cyan_on(format!(
            "{} AFP ({}) · {} requests",
            afp(model.month.afp),
            yuan(ark::catalog().yuan(model.month.afp)),
            model.month.requests
        )),
    ));
    out.push_str(&row(
        "5-hour",
        ink.cyan_on(format!("{} AFP", afp(model.five_hour.afp))),
    ));
    out.push_str(&row(
        "weekly",
        ink.cyan_on(format!("{} AFP", afp(model.weekly.afp))),
    ));
    if report.month.afp > 0.0 {
        out.push_str(&row(
            "share",
            ink.dim_on(format!(
                "{:.1}% of the period's AFP",
                model.month.afp / report.month.afp * 100.0
            )),
        ));
    }
    out
}

/// Per-model report: `Json` mirrors cmduse's `model --json` envelope with AFP in
/// place of dollars; `Csv` is one row per model. `Table` is the caller's.
pub fn model_report(report: &Report, id: Option<&str>, fmt: Fmt) -> String {
    let models: Vec<&crate::arkuse::window::ModelUsage> = report
        .models
        .iter()
        .filter(|m| id.is_none_or(|want| m.id == want))
        .collect();
    match fmt {
        Fmt::Json => {
            let map: serde_json::Map<String, serde_json::Value> = models
                .iter()
                .map(|m| {
                    (
                        m.id.clone(),
                        serde_json::json!({
                            "coef": m.coef,
                            "requests": m.month.requests,
                            "tokensIn": m.month.input,
                            "tokensOut": m.month.output,
                            "cacheRead": m.month.cache_read,
                            "afp": m.month.afp,
                            "yuan": ark::catalog().yuan(m.month.afp),
                        }),
                    )
                })
                .collect();
            serde_json::json!({
                "scope": "local",
                "source": "opencode",
                // `sinceMs` is native here; `since` is the ISO spelling cmduse and
                // mpc use, so one name serves both readers.
                "sinceMs": report.since_ms,
                "since": cmduse_core::dates::iso_instant((report.since_ms.max(0) / 1000) as u64),
                "models": map,
            })
            .to_string()
        }
        Fmt::Csv => {
            let mut out = String::from("model,requests,tokens_in,tokens_out,cache_read,afp\n");
            for m in models {
                out.push_str(&format!(
                    "{},{},{},{},{},{:.2}\n",
                    crate::report_render::csv_field(&m.id),
                    m.month.requests,
                    m.month.input,
                    m.month.output,
                    m.month.cache_read,
                    m.month.afp,
                ));
            }
            out
        }
        Fmt::Table => String::new(),
    }
}

/// The period's per-model breakdown as a table — what `arkuse model` with no id
/// prints. Columns mirror the dashboard's model block so a reader can put the
/// two side by side.
pub fn models_period_text(report: &Report, limit: usize, colour: bool) -> String {
    let ink = Ink::new(colour);
    let mut out = format!(
        "{}{:<28} {:>5} {:>9} {:>7} {:>6}{}\n",
        ink.bold, "MODEL", "COEF", "AFP", "REQ", "SHARE", ink.reset
    );
    let total = report.month.afp;
    for model in report.models.iter().take(limit.min(report.models.len())) {
        let share = if total > 0.0 {
            ink.dim_on(format!("{:>5.1}%", model.month.afp / total * 100.0))
        } else {
            "     -".to_string()
        };
        out.push_str(&format!(
            "{:<28} {} {:>9} {:>7} {}\n",
            model.id,
            ink.cyan_on(format!("{:>5.2}", model.coef)),
            ink.cyan_on(format!("{:>9}", afp(model.month.afp))),
            ink.cyan_on(format!("{:>7}", compact(model.month.requests))),
            share,
        ));
    }
    if report.models.is_empty() {
        out.push_str(&format!(
            "{}\n",
            ink.dim_on("(no agent-plan usage in the period)".into())
        ));
    } else if total > 0.0 {
        if report.models.len() > limit {
            out.push_str(&format!(
                "{}\n",
                ink.dim_on(format!("… {} more", report.models.len() - limit))
            ));
        }
        out.push_str(&format!(
            "{:<28} {:>5} {:>9} {:>7} {:>6}\n",
            ink.bold_on("TOTAL".into()),
            "",
            afp(total),
            compact(report.month.requests),
            "100.0%",
        ));
    }
    out
}

/// The store's numeric fields, in the shape every machine format in this repo
/// uses, with AFP standing where the other binaries put dollars.
fn totals_json(
    afp: f64,
    requests: u64,
    input: u64,
    output: u64,
    cache_read: u64,
) -> serde_json::Value {
    serde_json::json!({
        "requests": requests,
        "tokensIn": input,
        "tokensOut": output,
        "cacheRead": cache_read,
        "afp": afp,
    })
}

/// One day/hour bucket. AFP is accumulated per row, because the coefficient is
/// a property of the model and of the day it ran (a promo can expire mid-window).
#[derive(Default, Clone, Copy)]
struct Bucket {
    afp: f64,
    requests: u64,
    input: u64,
    output: u64,
    cache_read: u64,
}

impl Bucket {
    fn add(&mut self, catalog: &ark::Catalog, row: &crate::arkuse::db::Row) {
        self.requests += 1;
        self.input += row.input;
        self.output += row.output;
        self.cache_read += row.cache_read;
        self.afp += catalog
            .afp(&row.model, row.at_ms, row.input, row.cache_read, row.output)
            .unwrap_or(0.0);
    }

    fn merge(&mut self, other: &Bucket) {
        self.afp += other.afp;
        self.requests += other.requests;
        self.input += other.input;
        self.output += other.output;
        self.cache_read += other.cache_read;
    }

    fn json(&self) -> serde_json::Value {
        totals_json(
            self.afp,
            self.requests,
            self.input,
            self.output,
            self.cache_read,
        )
    }
}

/// AFP per bucket (day or hour), oldest first — `arkuse daily` / `arkuse hourly`.
/// `rows` caps the `Table` form only (the newest buckets survive); `Json`/`Csv`
/// carry every bucket.
#[allow(clippy::too_many_arguments)]
pub fn bucket_text(
    rows: &[crate::arkuse::db::Row],
    catalog: &ark::Catalog,
    now_ms: i64,
    lookback_ms: i64,
    size_ms: i64,
    tz_secs: i64,
    colour: bool,
    fmt: Fmt,
    cap: usize,
) -> String {
    // Buckets are cut in the display timezone: shift, bucket, then label.
    let shift = tz_secs * 1000;
    let mut buckets: std::collections::BTreeMap<i64, Bucket> = Default::default();
    for row in rows {
        let bucket = (row.at_ms + shift).div_euclid(size_ms);
        buckets.entry(bucket).or_default().add(catalog, row);
    }
    let start = (now_ms + shift - lookback_ms).div_euclid(size_ms);
    let daily = size_ms >= crate::arkuse::window::DAY_SECS * 1000;
    let label = if daily { "day" } else { "hour" };
    let stamp = |bucket: i64| {
        if daily {
            date_of(bucket)
        } else {
            format!(
                "{} {:02}h",
                date_of(bucket.div_euclid(24)),
                bucket.rem_euclid(24)
            )
        }
    };
    let window: Vec<(i64, Bucket)> = buckets
        .range(start..)
        .map(|(bucket, b)| (*bucket, *b))
        .collect();

    match fmt {
        Fmt::Json => {
            let mut keyed = serde_json::Map::new();
            let mut total = Bucket::default();
            for (bucket, b) in &window {
                keyed.insert(stamp(*bucket), b.json());
                total.merge(b);
            }
            let key = if daily { "days" } else { "hours" };
            serde_json::json!({
                "scope": "local",
                "source": "opencode",
                "total": total.json(),
                key: keyed,
            })
            .to_string()
        }
        Fmt::Csv => {
            let mut out = format!("{label},requests,tokens_in,tokens_out,cache_read,afp\n");
            let mut total = Bucket::default();
            for (bucket, b) in &window {
                out.push_str(&format!(
                    "{},{},{},{},{},{:.2}\n",
                    crate::report_render::csv_field(&stamp(*bucket)),
                    b.requests,
                    b.input,
                    b.output,
                    b.cache_read,
                    b.afp,
                ));
                total.merge(b);
            }
            out.push_str(&format!(
                "total,{},{},{},{},{:.2}\n",
                total.requests, total.input, total.output, total.cache_read, total.afp,
            ));
            out
        }
        Fmt::Table => {
            let ink = Ink::new(colour);
            let mut out = format!(
                "{}{label:<12} AFP      requests   tokens{}\n",
                ink.bold, ink.reset
            );
            let shown = window.len().min(cap);
            for (bucket, b) in window.iter().skip(window.len() - shown) {
                out.push_str(&format!(
                    "{:<12} {} {} {}\n",
                    stamp(*bucket),
                    ink.cyan_on(format!("{:>9}", afp(b.afp))),
                    ink.cyan_on(format!("{:>12}", compact(b.requests))),
                    ink.cyan_on(format!("{:>9}", compact(b.input + b.output + b.cache_read))),
                ));
            }
            if out.lines().count() == 1 {
                out.push_str(&format!(
                    "{}\n",
                    ink.dim_on("(no agent-plan usage in the window)".into())
                ));
            }
            if window.len() > shown {
                out.push_str(&format!(
                    "{}\n",
                    ink.dim_on(format!("… {} more", window.len() - shown))
                ));
            }
            out
        }
    }
}

/// One session's accumulating totals: `(afp, requests, tokens_in, tokens_out,
/// cache_read, last_ms, distinct models)`.
type SessionTotals<'a> = (
    f64,
    u64,
    u64,
    u64,
    u64,
    i64,
    std::collections::BTreeSet<&'a str>,
);

/// AFP per session, newest first — the same columns as `ocuse session`, with AFP
/// in place of USD.
pub fn session_text(
    rows: &[crate::arkuse::db::Row],
    catalog: &ark::Catalog,
    limit: usize,
    colour: bool,
    fmt: Fmt,
) -> String {
    let mut by_session: std::collections::BTreeMap<&str, SessionTotals> = Default::default();
    for row in rows {
        let entry = by_session
            .entry(row.session.as_str())
            .or_insert_with(|| (0.0, 0, 0, 0, 0, 0, Default::default()));
        entry.0 += catalog
            .afp(&row.model, row.at_ms, row.input, row.cache_read, row.output)
            .unwrap_or(0.0);
        entry.1 += 1;
        entry.2 += row.input;
        entry.3 += row.output;
        entry.4 += row.cache_read;
        entry.5 = entry.5.max(row.at_ms);
        entry.6.insert(row.model.as_str());
    }
    let mut sessions: Vec<_> = by_session.into_iter().collect();
    sessions.sort_by_key(|(_, (_, _, _, _, _, last, _))| std::cmp::Reverse(*last));

    match fmt {
        Fmt::Json => {
            let mut keyed = serde_json::Map::new();
            for (id, (cost, requests, input, output, cache_read, last, models)) in &sessions {
                let mut body = totals_json(*cost, *requests, *input, *output, *cache_read);
                body["lastMs"] = serde_json::json!(*last);
                body["models"] = serde_json::json!(models.len());
                keyed.insert((*id).to_string(), body);
            }
            serde_json::json!({
                "scope": "local",
                "source": "opencode",
                "sessions": keyed.clone(),
                // cmduse spells this collection `projects`; both names carry the same
                // rows so a consumer reads either without branching.
                "projects": keyed,
            })
            .to_string()
        }
        Fmt::Csv => {
            let mut out = String::from("session,requests,tokens_in,tokens_out,cache_read,afp\n");
            for (id, (cost, requests, input, output, cache_read, _, _)) in &sessions {
                out.push_str(&format!(
                    "{},{},{},{},{},{:.2}\n",
                    crate::report_render::csv_field(id),
                    requests,
                    input,
                    output,
                    cache_read,
                    cost,
                ));
            }
            out
        }
        Fmt::Table => {
            let ink = Ink::new(colour);
            let mut out = format!(
                "{}session                          last        models   AFP       req{}\n",
                ink.bold, ink.reset
            );
            for (id, (cost, requests, _, _, _, last, models)) in sessions.iter().take(limit) {
                let short = id.rsplit('_').next().unwrap_or(*id);
                out.push_str(&format!(
                    "{:<32} {:<11} {:>6} {} {:>6}\n",
                    short,
                    ink.dim_on(format!("{:<11}", date_of(last.div_euclid(86_400_000)))),
                    models.len(),
                    ink.cyan_on(format!("{:>9}", afp(*cost))),
                    requests,
                ));
            }
            if sessions.len() > limit {
                out.push_str(&format!(
                    "{}\n",
                    ink.dim_on(format!("… {} more", sessions.len() - limit))
                ));
            }
            if out.lines().count() == 1 {
                out.push_str(&format!(
                    "{}\n",
                    ink.dim_on("(no sessions in the window)".into())
                ));
            }
            out
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arkuse::db::Row;

    fn report() -> Report {
        let now = 1_800_000_000_000;
        let rows = vec![Row {
            at_ms: now - 60_000,
            session: "ses_a".into(),
            provider: "agent-plan".into(),
            model: "deepseek-v4.1-flash".into(),
            input: 10_000,
            output: 2_000,
            ..Default::default()
        }];
        crate::arkuse::window::build(&rows, &ark::catalog(), ark::DEFAULT_PLAN, now, None, None)
    }

    #[test]
    fn arkuse_statusline_json_carries_the_shared_keys() {
        let json: serde_json::Value =
            serde_json::from_str(&statusline_json(&report(), ark::DEFAULT_PLAN)).unwrap();
        crate::report_render::assert_statusline_keys(&json);
        // Unit-specific extras stay; they name concepts no other family has.
        assert!(json.get("afp").is_some());
        assert!(json.get("account").is_some());
        assert!(json.get("accountError").is_some());
        // Which source produced the windows, on the machine view too.
        assert_eq!(json["meterSource"], "local");
    }

    /// The statusline names the same three states, so a consumer building its
    /// own line can never print a `0` it cannot tell from a real zero.
    #[test]
    fn statusline_json_distinguishes_a_reading_from_no_reading() {
        let empty = crate::arkuse::window::build(
            &[],
            &ark::catalog(),
            ark::DEFAULT_PLAN,
            1_800_000_000_000,
            None,
            None,
        );
        let none: serde_json::Value =
            serde_json::from_str(&statusline_json(&empty, ark::DEFAULT_PLAN)).unwrap();
        assert_eq!(none["meterSource"], "none");
        let server: serde_json::Value = serde_json::from_str(&statusline_json(
            &metered_account(&dashboard_account()),
            ark::DEFAULT_PLAN,
        ))
        .unwrap();
        assert_eq!(server["meterSource"], "server");
    }

    #[test]
    fn text_names_the_model_and_its_afp() {
        let text = render_text(&report(), "/tmp/opencode.db", 10, false, DEFAULT_BAR_WIDTH);
        assert!(text.contains("deepseek-v4.1-flash"), "{text}");
        assert!(text.contains("AFP"), "the plan's own unit: {text}");
        assert!(!text.contains('$'), "ARK never prices in dollars: {text}");
    }

    /// The right edge (1-based, inclusive) of every whitespace-separated cell.
    fn cell_ends(line: &str) -> Vec<usize> {
        let mut ends = Vec::new();
        let mut cursor = 0;
        for cell in line.split_whitespace() {
            let start = line[cursor..].find(cell).expect("cell in line") + cursor;
            cursor = start + cell.len();
            ends.push(cursor);
        }
        ends
    }

    /// The header labels sit in the columns their cells do: every numeric column
    /// is right-aligned, so its label must end where the value ends.
    #[test]
    fn the_model_table_header_aligns_with_its_rows() {
        let text = render_text(&report(), "/tmp/opencode.db", 10, false, DEFAULT_BAR_WIDTH);
        let mut lines = text.lines().skip_while(|line| !line.starts_with("MODEL "));
        let header = lines.next().expect("the table header");
        let row = lines
            .find(|line| line.starts_with("deepseek-v4.1-flash "))
            .expect("the model row");
        let header_ends = cell_ends(header);
        assert_eq!(
            header_ends[1..],
            cell_ends(row)[1..header_ends.len()],
            "header columns must end where their cells do:\n{header}\n{row}"
        );
    }

    #[test]
    fn bucket_rows_cap_the_table_and_never_the_machine_formats() {
        // `daily`/`hourly` share this renderer: newest buckets survive a cap, the
        // tail counts what was withheld, and JSON/CSV keep every bucket.
        let now = 1_800_000_000_000;
        let rows: Vec<Row> = (0..4)
            .map(|i| Row {
                at_ms: now - i as i64 * 86_400_000,
                session: format!("ses_{i}"),
                provider: "agent-plan".into(),
                model: "deepseek-v4.1-flash".into(),
                input: 1_000,
                ..Default::default()
            })
            .collect();
        let catalog = ark::catalog();
        let table = bucket_text(
            &rows,
            &catalog,
            now,
            7 * 86_400_000,
            86_400_000,
            0,
            false,
            Fmt::Table,
            2,
        );
        assert!(table.contains("… 2 more"), "{table}");
        assert_eq!(table.lines().count(), 4, "header + 2 + tail: {table}");
        let full = bucket_text(
            &rows,
            &catalog,
            now,
            7 * 86_400_000,
            86_400_000,
            0,
            false,
            Fmt::Table,
            usize::MAX,
        );
        assert!(!full.contains("more"), "nothing trimmed: {full}");
        let json: serde_json::Value = serde_json::from_str(&bucket_text(
            &rows,
            &catalog,
            now,
            7 * 86_400_000,
            86_400_000,
            0,
            false,
            Fmt::Json,
            2,
        ))
        .unwrap();
        assert_eq!(json["days"].as_object().unwrap().len(), 4);
        let csv = bucket_text(
            &rows,
            &catalog,
            now,
            7 * 86_400_000,
            86_400_000,
            0,
            false,
            Fmt::Csv,
            2,
        );
        assert_eq!(csv.lines().count(), 6, "header + 4 rows + total: {csv}");
    }

    #[test]
    fn the_tier_table_carries_every_personal_plan() {
        let text = plans_text(false);
        for plan in ark::catalog().plans {
            assert!(text.contains(&plan.label), "{} missing: {text}", plan.label);
        }
        let json: serde_json::Value = serde_json::from_str(&plans_json()).unwrap();
        assert_eq!(
            json["plans"].as_array().unwrap().len(),
            ark::catalog().plans.len()
        );
    }

    #[test]
    fn gated_models_are_filtered_by_the_tier() {
        let all = models_text("small", false, false);
        let gated = models_text("small", true, false);
        assert!(all.lines().count() >= gated.lines().count());
        assert!(all.contains("kimi-k3"), "{all}");
        assert!(!gated.contains("kimi-k3"), "{gated}");
    }

    /// A report measured against the control plane's own meters.
    fn metered(account: &crate::arkuse::api::Usage) -> Report {
        let now = 1_800_000_000_000;
        let rows = vec![Row {
            at_ms: now - 60_000,
            session: "ses_a".into(),
            provider: "agent-plan".into(),
            model: "deepseek-v4.1-flash".into(),
            input: 10_000,
            output: 2_000,
            ..Default::default()
        }];
        crate::arkuse::window::build(
            &rows,
            &ark::catalog(),
            ark::DEFAULT_PLAN,
            now,
            None,
            Some(account),
        )
    }

    fn meter(used: f64, quota: f64, reset: Option<&str>) -> crate::arkuse::api::Meter {
        let percent = if quota > 0.0 {
            used / quota * 100.0
        } else {
            0.0
        };
        crate::arkuse::api::Meter::from_parts("ok", percent, used, quota, reset, None)
    }

    /// The shape `cli.rs` assembles once the control plane answered: `build`
    /// cuts the windows from the meters, then the account itself rides on the
    /// report for the header and the AGENT PLAN rows.
    fn metered_account(account: &crate::arkuse::api::Usage) -> Report {
        let mut report = metered(account);
        report.account = Some(account.clone());
        report.period_end_ms = account.monthly.reset_ms();
        report
    }

    #[test]
    fn a_local_row_still_reads_used_over_quota_and_a_reset() {
        // Without the control plane the plan's published split stands in for the
        // quota, so the row is never AFP alone — the parity the user expects.
        let text = render_text(&report(), "/tmp/opencode.db", 10, false, DEFAULT_BAR_WIDTH);
        let five = text
            .lines()
            .find(|line| line.contains("5-hour"))
            .expect("a 5-hour row");
        assert!(
            five.contains("/ 10,000 AFP"),
            "the plan's own quota: {five}"
        );
        assert!(five.contains("% of limit (est.)"), "a percentage: {five}");
        let weekly = text
            .lines()
            .find(|line| line.contains("Weekly"))
            .expect("a weekly row");
        assert!(weekly.contains("resets"), "a countdown: {weekly}");
        assert!(weekly.contains("window "), "an elapsed share: {weekly}");
        let json: serde_json::Value = serde_json::from_str(&render_json(&report())).unwrap();
        assert_eq!(json["windows"]["fiveHour"]["quota"], 10_000.0);
        assert!(json["windows"]["weekly"]["resetAt"].is_i64());
    }

    /// The three states a consumer must be able to tell apart: the console's own
    /// reading, this store's division, and nothing measured at all. A `0` percent
    /// only ever appears in the first two, and `basis` names which.
    #[test]
    fn json_distinguishes_a_server_reading_a_local_estimate_and_no_reading() {
        let server: serde_json::Value =
            serde_json::from_str(&render_json(&metered_account(&dashboard_account()))).unwrap();
        assert_eq!(server["meterSource"], "server");
        assert_eq!(server["windows"]["fiveHour"]["basis"], "local");
        assert_eq!(server["account"]["monthly"]["percent"], 53.0);

        let local: serde_json::Value = serde_json::from_str(&render_json(&report())).unwrap();
        assert_eq!(local["meterSource"], "local");
        assert!(local["windows"]["fiveHour"]["percent"].is_f64());

        let empty = crate::arkuse::window::build(
            &[],
            &ark::catalog(),
            ark::DEFAULT_PLAN,
            1_800_000_000_000,
            None,
            None,
        );
        let none: serde_json::Value = serde_json::from_str(&render_json(&empty)).unwrap();
        assert_eq!(none["meterSource"], "none");
        assert_eq!(none["windows"]["fiveHour"]["basis"], "none");
        // Absent, never `0` — an unmeasured window is not an empty one.
        assert!(none["windows"]["fiveHour"]["percent"].is_null());
        assert!(none["windows"]["weekly"]["percent"].is_null());
        assert!(none["account"].is_null());
    }

    #[test]
    fn a_meter_without_its_reset_falls_back_to_the_stores_boundary() {
        // The measured shape: a just-reset 5-hour block answers 0% with no
        // `reset_at`, and the row still owes the countdown.
        let account = crate::arkuse::api::Usage {
            five_hour: meter(0.0, 10_000.0, None),
            daily: None,
            weekly: meter(2_975.67, 35_000.0, Some("2026-10-26T00:00:00+08:00")),
            monthly: meter(2_975.67, 100_000.0, Some("2026-11-19T23:59:59+08:00")),
            tier: Some("medium".into()),
            profile: "agent-plan_cn-beijing_medium".into(),
        };
        let text = render_text(
            &metered(&account),
            "/tmp/opencode.db",
            10,
            false,
            DEFAULT_BAR_WIDTH,
        );
        let five = text
            .lines()
            .find(|line| line.contains("5-hour"))
            .expect("a 5-hour row");
        assert!(
            five.contains("0% of limit"),
            "the server's own share: {five}"
        );
        assert!(five.contains("resets"), "a derived countdown: {five}");
    }

    /// The period line states the one share the whole dashboard is about — the
    /// control plane's own monthly percentage — and states nothing when no
    /// account answered (the local rows carry their own labelled estimate).
    #[test]
    fn period_line_carries_the_account_monthly_share() {
        // 53,000 of 100,000 AFP: the server's own figure, printed as a whole
        // percent — `53`, never `53.0`.
        let account = crate::arkuse::api::Usage {
            five_hour: meter(0.0, 10_000.0, None),
            daily: None,
            weekly: meter(2_975.67, 35_000.0, Some("2026-10-26T00:00:00+08:00")),
            monthly: meter(53_000.0, 100_000.0, Some("2026-11-19T23:59:59+08:00")),
            tier: Some("medium".into()),
            profile: "agent-plan_cn-beijing_medium".into(),
        };
        let with = render_text(
            &metered_account(&account),
            "/tmp/opencode.db",
            10,
            false,
            DEFAULT_BAR_WIDTH,
        );
        let header = with
            .lines()
            .find(|line| line.starts_with("period:"))
            .expect("the period line");
        assert!(header.contains("53% of limit"), "{header}");
        assert!(!header.contains("53.0"), "no invented decimal: {header}");

        let without = render_text(&report(), "/tmp/opencode.db", 10, false, DEFAULT_BAR_WIDTH);
        let header = without
            .lines()
            .find(|line| line.starts_with("period:"))
            .expect("the period line");
        assert!(
            !header.contains("of limit"),
            "no account, no share: {header}"
        );
    }

    /// The TOP 3 block splits the period between AFP and tokens, and both shares
    /// are of the whole — not of one model's own window.
    #[test]
    fn top_models_state_their_share_of_afp_and_tokens() {
        let text = render_text(&report(), "/tmp/opencode.db", 10, false, DEFAULT_BAR_WIDTH);
        let block = text
            .lines()
            .skip_while(|line| !line.starts_with("TOP 3 MODELS"))
            .take_while(|line| !line.starts_with("MODEL "))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(block.contains("deepseek-v4.1-flash"), "{block}");
        assert!(block.contains("AFP") && block.contains("TOKENS"), "{block}");
        // One model takes the whole period, so both shares are 100%.
        assert_eq!(block.matches("100.0%").count(), 2, "{block}");
        // The row under the table header ends on its requests: the share of
        // period AFP moved into the block above it.
        let row = text
            .lines()
            .skip_while(|line| !line.starts_with("MODEL "))
            .find(|line| line.starts_with("deepseek-v4.1-flash"))
            .expect("the model row");
        assert!(!row.trim_end().ends_with('%'), "no trailing share: {row}");
        assert!(row.trim_end().ends_with(char::is_numeric), "{row}");
    }

    #[test]
    fn the_bar_carries_the_share_so_the_body_does_not_repeat_it() {
        // The row used to read `28.5% ━━━━━━━ 9,976 / 35,000 AFP · 28.5% of
        // limit`: one figure, twice, because the gauge and the body each printed
        // it. The gauge owns the percentage; the body prints the quota pair.
        let text = render_text(&report(), "/tmp/opencode.db", 10, true, DEFAULT_BAR_WIDTH);
        let weekly = text
            .lines()
            .find(|line| line.contains("Weekly"))
            .expect("a weekly row");
        assert!(!weekly.contains("of limit"), "no repeated share: {weekly}");
        assert!(weekly.contains("/ 35,000 AFP"), "the pair: {weekly}");
        assert!(
            weekly.contains("(est.)"),
            "still marked an estimate: {weekly}"
        );
    }

    #[test]
    fn the_machine_formats_are_not_coloured() {
        let rows = vec![Row {
            at_ms: 1_800_000_000_000,
            session: "ses_a".into(),
            provider: "agent-plan".into(),
            model: "deepseek-v4.1-flash".into(),
            input: 1_000,
            ..Default::default()
        }];
        let catalog = ark::catalog();
        for fmt in [Fmt::Json, Fmt::Csv] {
            let daily = bucket_text(
                &rows,
                &catalog,
                1_800_000_000_000,
                86_400_000,
                86_400_000,
                0,
                true,
                fmt,
                usize::MAX,
            );
            assert!(!daily.contains('\u{1b}'), "{fmt:?} leaked colour: {daily}");
        }
        let report = report();
        let json = model_report(&report, None, Fmt::Json);
        assert!(!json.contains('\u{1b}'));
        assert!(json.contains("deepseek-v4.1-flash"));
        let csv = model_report(&report, None, Fmt::Csv);
        assert!(csv.starts_with("model,requests,tokens_in,tokens_out,cache_read,afp"));
    }

    #[test]
    fn json_carries_the_period_bounds() {
        let parsed: serde_json::Value = serde_json::from_str(&render_json(&report())).unwrap();
        assert_eq!(parsed["periodStart"], report().since_ms);
        assert_eq!(parsed["periodStartAt"], report().since_ms);
        assert_eq!(parsed["periodStartAt"], parsed["periodStart"]);
        assert!(parsed.get("generatedAt").is_some());
        assert_ne!(parsed["generatedAt"], 0);
        // `summary` is the period's own aggregate under the name cmduse and
        // ocuse use; its AFP/tokens mirror the `monthly` block.
        assert_eq!(parsed["summary"]["afp"], parsed["monthly"]["afp"]);
        assert_eq!(parsed["summary"]["requests"], parsed["monthly"]["requests"]);
        assert_eq!(parsed["summary"]["tokensIn"], parsed["monthly"]["tokensIn"]);
        assert_eq!(
            parsed["summary"]["tokensOut"],
            parsed["monthly"]["tokensOut"]
        );
        assert_eq!(
            parsed["summary"]["cacheRead"],
            parsed["monthly"]["cacheRead"]
        );
    }

    #[test]
    fn report_json_envelopes_are_the_shared_contract() {
        // Same constants cmduse and ocuse assert: one envelope per report.
        use crate::report_render::{
            REPORT_DAILY_KEYS, REPORT_HOURLY_KEYS, REPORT_MODEL_KEYS, REPORT_SESSION_KEYS,
        };
        let keys = |body: String| -> Vec<String> {
            let v: serde_json::Value = serde_json::from_str(&body).unwrap();
            v.as_object().unwrap().keys().cloned().collect()
        };
        let now = 1_800_000_000_000;
        let day = 86_400_000;
        assert_eq!(
            keys(bucket_text(
                &[],
                &crate::arkuse::ark::catalog(),
                now,
                2 * day,
                day,
                0,
                false,
                Fmt::Json,
                usize::MAX
            )),
            REPORT_DAILY_KEYS.to_vec()
        );
        assert_eq!(
            keys(bucket_text(
                &[],
                &crate::arkuse::ark::catalog(),
                now,
                2 * 3_600_000,
                3_600_000,
                0,
                false,
                Fmt::Json,
                usize::MAX
            )),
            REPORT_HOURLY_KEYS.to_vec()
        );
        assert_eq!(
            keys(model_report(&report(), None, Fmt::Json)),
            REPORT_MODEL_KEYS.to_vec()
        );
        assert_eq!(
            keys(session_text(
                &[],
                &crate::arkuse::ark::catalog(),
                5,
                false,
                Fmt::Json
            )),
            REPORT_SESSION_KEYS.to_vec()
        );
    }

    // --- Dashboard UX: the compact default ---------------------------------

    fn dashboard_account() -> crate::arkuse::api::Usage {
        crate::arkuse::api::Usage {
            five_hour: meter(0.0, 10_000.0, None),
            daily: None,
            // After the fixture's now (2027-01-15) so its countdown renders.
            weekly: meter(2_975.67, 35_000.0, Some("2027-02-02T00:00:00+08:00")),
            monthly: meter(53_000.0, 100_000.0, Some("2027-02-19T23:59:59+08:00")),
            tier: Some("medium".into()),
            profile: "agent-plan_cn-beijing_medium".into(),
        }
    }

    #[test]
    fn the_meter_leads_and_is_the_only_headline_percentage() {
        let text = render_dashboard(&metered_account(&dashboard_account()), 10, false);
        let lines: Vec<&str> = text.lines().collect();
        assert!(lines[0].starts_with("Volcengine ARK · "), "{text}");
        assert!(
            lines[1].starts_with("53% of 100,000 AFP used (53,000)"),
            "{text}"
        );
        assert!(lines[1].contains("resets in"), "{text}");
        assert!(lines[1].ends_with("· server"), "{text}");
        assert_eq!(text.matches(" AFP used (").count(), 1, "{text}");
    }

    #[test]
    fn the_default_dashboard_shows_five_hour_weekly_and_monthly_windows() {
        let text = render_dashboard(&metered_account(&dashboard_account()), 10, false);
        let windows = text
            .lines()
            .find(|line| line.starts_with("5h ") && line.contains(" · wk "))
            .expect("one compact windows line");
        for label in ["5h ", " · wk "] {
            assert!(windows.contains(label), "{label} missing from {windows}");
        }
        assert_eq!(windows.matches("(reset").count(), 1, "{windows}");
        assert!(!windows.contains("mo "), "month repeated: {windows}");
        // The daily cell is part of this binary's brief: with no daily meter it
        // prints a dash instead of disappearing.
        assert!(windows.contains(" · day "), "{windows}");
    }

    #[test]
    fn the_month_is_rendered_once_with_its_reset() {
        let text = render_dashboard(&metered_account(&dashboard_account()), 10, false);
        let month = text
            .lines()
            .find(|line| line.contains("AFP used ("))
            .expect("the month headline");
        assert!(month.starts_with("53% of 100,000 AFP used"), "{month}");
        assert!(month.contains("resets in"), "{month}");
        assert!(!text.contains("mo 53%"), "month printed twice: {text}");
    }

    /// No arkcli profile means no meter. With turns in this store the tier's
    /// published split still gives every shorter window a share, so they print
    /// against this store's AFP and the one dim `usage API:` line names why they
    /// are local.
    #[test]
    fn windows_are_derived_locally_when_the_profile_is_missing() {
        let mut report = report();
        report.account_error = Some("no agent-plan arkcli profile".into());
        let text = render_dashboard(&report, 10, false);
        let lines: Vec<&str> = text.lines().collect();
        assert!(lines[1].contains("AFP used (3)"), "{text}");
        assert!(lines[1].ends_with("· local"), "{text}");
        let windows = lines[2];
        assert!(windows.starts_with("5h "), "{text}");
        assert!(windows.contains(" · wk "), "{windows}");
        // The month is the headline above, so the line carries only the shorter
        // windows.
        assert!(!windows.contains("mo "), "{windows}");
        // The daily cell stays with a dash: no daily meter answered.
        assert!(windows.contains(" · day "), "{windows}");
        // 3 AFP of medium's 10,000 / 35,000: the split, not a bare AFP figure.
        assert!(
            windows.contains('%'),
            "a percentage, not AFP alone: {windows}"
        );
        assert!(
            text.contains("windows: this store's rolling cuts (local)"),
            "{text}"
        );
    }

    /// No profile and no turns: this store measured nothing in either window, so
    /// neither prints a percentage. `0%` would assert an empty window on the
    /// plan, which only the console can say, and the one `usage API:` line is
    /// the only reason given.
    #[test]
    fn an_unmeasured_window_prints_no_percentage() {
        let mut report = crate::arkuse::window::build(
            &[],
            &ark::catalog(),
            ark::DEFAULT_PLAN,
            1_800_000_000_000,
            None,
            None,
        );
        report.account_error = Some("no agent-plan arkcli profile".into());
        let text = render_dashboard(&report, 10, false);
        assert!(!text.contains("0.0%"), "{text}");
        // The store total keeps its own note; it is per-window percentages
        // that must not be invented.
        let headline = text.lines().nth(1).unwrap();
        assert!(headline.contains("no usage yet"), "{text}");
        // Nothing ran in the window, so its reset has not started: no countdown
        // toward a boundary the source never measured.
        assert!(!headline.contains("resets in"), "{text}");
        assert!(headline.contains("not started yet"), "{text}");
        assert_eq!(
            text.matches("usage API: no agent-plan arkcli profile")
                .count(),
            1,
            "one reason, not one per window: {text}"
        );
        let windows = text.lines().nth(2).expect("the windows line");
        assert_eq!(windows, "5h — · day — · wk —", "{windows}");
    }

    /// The source word appears once, as its own footnote line, and the existing
    /// `usage API:` reason is the only apology.
    #[test]
    fn a_locally_derived_window_is_labelled_an_estimate_once() {
        let mut report = report();
        report.account_error = Some("no agent-plan arkcli profile".into());
        let text = render_dashboard(&report, 10, false);
        assert_eq!(
            text.matches("windows: this store's rolling cuts (local)")
                .count(),
            1,
            "one source line: {text}"
        );
        let windows = text.lines().nth(2).expect("the windows line");
        assert!(!windows.contains("local estimate"), "{windows}");
        assert_eq!(
            text.matches("usage API: no agent-plan arkcli profile")
                .count(),
            1,
            "one reason, not two apologies: {text}"
        );
    }

    /// ARK's cuts are anchors — a 5h block, Monday 00:00, the subscription
    /// anniversary — so a locally derived figure has no server instant to show
    /// and prints none rather than guessing one.
    #[test]
    fn no_reset_is_invented_for_a_derived_window() {
        let mut report = report();
        report.account_error = Some("no agent-plan arkcli profile".into());
        let text = render_dashboard(&report, 10, false);
        let windows = text.lines().nth(2).expect("the windows line");
        assert!(!windows.contains("reset"), "{windows}");
        assert!(!windows.contains("resets"), "{windows}");
        assert!(!text.contains("(reset"), "{text}");
    }

    /// When arkcli answers the meters lead: real percentages, real resets, and
    /// no locally derived line beside them.
    #[test]
    fn server_meters_still_win_when_arkcli_answers() {
        let text = render_dashboard(&metered_account(&dashboard_account()), 10, false);
        assert!(text
            .lines()
            .nth(1)
            .unwrap()
            .starts_with("53% of 100,000 AFP used"));
        let windows = text.lines().nth(2).expect("the windows line");
        assert!(windows.contains("5h "), "{windows}");
        assert!(
            windows.contains("(reset "),
            "the server's own instant: {windows}"
        );
        assert!(!windows.contains("local estimate"), "{windows}");
        assert!(!text.contains("AFP this month (local estimate)"), "{text}");
    }

    #[test]
    fn the_daily_window_prints_its_reading_when_the_control_plane_publishes_it() {
        let mut account = dashboard_account();
        account.daily = Some(meter(500.0, 50_000.0, Some("2027-01-16T00:00:00+08:00")));
        let text = render_dashboard(&metered_account(&account), 10, false);
        let windows = text
            .lines()
            .find(|line| line.starts_with("5h "))
            .expect("the windows line");
        assert!(windows.contains(" · day 1% ("), "{windows}");
    }

    #[test]
    fn local_rows_sit_under_a_column_that_names_them() {
        let text = render_dashboard(&metered_account(&dashboard_account()), 10, false);
        assert!(text.contains("Models\n"), "{text}");
        let header = text
            .lines()
            .find(|line| line.trim_start().starts_with("MODEL"))
            .expect("the table header");
        assert_eq!(
            header.split_whitespace().collect::<Vec<_>>(),
            vec!["MODEL", "COEF", "AFP", "REQ"],
            "{header}"
        );
        let row = text
            .lines()
            .find(|line| line.trim_start().starts_with("deepseek"))
            .expect("the model row");
        let cells: Vec<&str> = row.split_whitespace().collect();
        assert_eq!(cells[0], "deepseek-v4.1-flash");
        assert_eq!(cells[1], "2.50", "the coefficient in force: {row}");
        assert_eq!(cells[2], "3", "its AFP: {row}");
        assert_eq!(cells[3], "1", "its requests: {row}");
        assert!(!text.contains("LIMIT"), "{text}");
        assert!(!text.contains("LOCAL"), "{text}");
    }

    /// The per-model table is the dashboard's density: one row per model with
    /// the coefficient in force, its AFP and its requests. Two models, so each
    /// column is proven against more than one lucky row.
    #[test]
    fn the_model_table_carries_every_model_with_its_coef_afp_and_requests() {
        let now = 1_800_000_000_000;
        let rows = vec![
            Row {
                at_ms: now - 60_000,
                session: "ses_a".into(),
                provider: "agent-plan".into(),
                model: "deepseek-v4.1-flash".into(),
                input: 10_000,
                output: 2_000,
                ..Default::default()
            },
            Row {
                at_ms: now - 30_000,
                session: "ses_b".into(),
                provider: "agent-plan".into(),
                model: "kimi-k3".into(),
                input: 5_000,
                output: 1_000,
                ..Default::default()
            },
        ];
        let report = crate::arkuse::window::build(
            &rows,
            &ark::catalog(),
            ark::DEFAULT_PLAN,
            now,
            None,
            None,
        );
        let text = render_dashboard(&report, 10, false);
        let header = text
            .lines()
            .find(|line| line.trim_start().starts_with("MODEL"))
            .expect("the table header");
        assert_eq!(
            header.split_whitespace().collect::<Vec<_>>(),
            vec!["MODEL", "COEF", "AFP", "REQ"],
            "{header}"
        );
        for (id, coef) in [("deepseek-v4.1-flash", "2.50"), ("kimi-k3", "10.00")] {
            let row = text
                .lines()
                .find(|line| line.trim_start().starts_with(id))
                .unwrap_or_else(|| panic!("{id} missing: {text}"));
            let cells: Vec<&str> = row.split_whitespace().collect();
            assert_eq!(cells[0], id, "{row}");
            assert_eq!(cells[1], coef, "the coefficient in force: {row}");
            assert!(cells[2].parse::<f64>().unwrap() > 0.0, "its AFP: {row}");
            assert_eq!(cells[3], "1", "its requests: {row}");
        }
    }

    /// The default keeps no sentence that only restates a row, and keeps the
    /// two the brief restores: the plan's own line and the AFP formula.
    #[test]
    fn no_explanatory_footnote_in_the_default_dashboard() {
        let text = render_dashboard(&metered_account(&dashboard_account()), 10, false);
        for gone in [
            "quota is not per model",
            "LIMIT and LOCAL",
            "usage outside this store",
            "allowance changed",
            "windows are rolling",
        ] {
            assert!(!text.contains(gone), "footnote: {gone} in {text}");
        }
        assert!(text.contains("plan: Medium"), "the plan line: {text}");
        assert!(
            text.contains("AFP = (input + cache read + output)"),
            "the formula: {text}"
        );
    }

    /// The frame never cuts a figure: a name too long for its column is
    /// ellipsised, and the numbers after it survive.
    #[test]
    fn a_long_model_id_is_not_clipped() {
        let mut report = report();
        let id = format!("{}-flash", "x".repeat(90));
        report.models[0].id = id.clone();
        let text = render_dashboard(&report, 10, false);
        let row = text
            .lines()
            .find(|line| line.trim_start().starts_with('x'))
            .expect("the model row");
        assert!(row.contains('…'), "the name is ellipsised: {row}");
        let cells: Vec<&str> = row.split_whitespace().collect();
        assert_eq!(
            &cells[cells.len() - 3..],
            &["2.50", "3", "1"],
            "the figures survive: {row}"
        );
    }

    /// `--verbose` keeps its own frame, including its `(est.)` labels: the
    /// derived windows line belongs to the compact default only. Pinned
    /// byte-for-byte in both the empty and the measured case, so a change to
    /// the compact path can never move it.
    #[test]
    fn verbose_is_unchanged() {
        let mut report = report();
        report.account_error = Some("no agent-plan arkcli profile".into());
        let full = render_verbose(&report, "/tmp/opencode.db", 10, false, DEFAULT_BAR_WIDTH);
        assert_eq!(full, GOLDEN_VERBOSE_NO_PROFILE, "the verbose layout moved");
        let windows = full
            .lines()
            .find(|line| line.trim_start().starts_with("5-hour"))
            .expect("the verbose 5-hour row");
        assert!(windows.contains("(est.)"), "{windows}");
        assert_eq!(full.matches("usage API:").count(), 1, "{full}");
    }

    #[test]
    fn verbose_renders_yesterday_output_byte_for_byte() {
        let full = render_verbose(&report(), "/tmp/opencode.db", 10, false, DEFAULT_BAR_WIDTH);
        assert_eq!(full, GOLDEN_VERBOSE, "the full layout moved");
    }

    // The full legacy frame pinned exactly. No catalogue or env-dependent
    // line appears in this fixture, so nothing needs normalising.
    const GOLDEN_VERBOSE_NO_PROFILE: &str = r#"Volcengine ARK usage — agent plan Medium, from /tmp/opencode.db
period: 2027-01-15 · 1 requests · 3 AFP (¥0.01) · 10.0K in / 2.0K out tokens
plan: Medium ¥200.00 · 100,000 AFP/mo · CNY · local estimate windows

AGENT PLAN (estimated locally: no control-plane answer, so AFP alone)
   usage API: no agent-plan arkcli profile
  5-hour   3 / 10,000 AFP · 0.0% of limit (est.) · ¥0.01 · 1 requests · resets 4h 59m · window 0.3% elapsed
  Weekly   3 / 35,000 AFP · 0.0% of limit (est.) · ¥0.01 · 1 requests · resets 6d 23h · window 0.0% elapsed
  Monthly  3 / 100,000 AFP · 0.0% of limit (est.) · ¥0.01 · 1 requests

TOP 3 MODELS by month AFP          AFP    SHARE     TOKENS    SHARE
deepseek-v4.1-flash                  3   100.0%      12.0K   100.0%

MODEL                         COEF       AFP     REQ
deepseek-v4.1-flash           2.50         3       1

AFP = (input + cache_read + output) × coefficient / 10,000; the coefficient is the plan's own and a promo halves it until its date.
Windows are rolling 5h / 7d / calendar month cuts, local only — not the control plane's anchors.
"#;

    const GOLDEN_VERBOSE: &str = r#"Volcengine ARK usage — agent plan Medium, from /tmp/opencode.db
period: 2027-01-15 · 1 requests · 3 AFP (¥0.01) · 10.0K in / 2.0K out tokens
plan: Medium ¥200.00 · 100,000 AFP/mo · CNY · local estimate windows

AGENT PLAN (estimated locally: no control-plane answer, so AFP alone)
  5-hour   3 / 10,000 AFP · 0.0% of limit (est.) · ¥0.01 · 1 requests · resets 4h 59m · window 0.3% elapsed
  Weekly   3 / 35,000 AFP · 0.0% of limit (est.) · ¥0.01 · 1 requests · resets 6d 23h · window 0.0% elapsed
  Monthly  3 / 100,000 AFP · 0.0% of limit (est.) · ¥0.01 · 1 requests

TOP 3 MODELS by month AFP          AFP    SHARE     TOKENS    SHARE
deepseek-v4.1-flash                  3   100.0%      12.0K   100.0%

MODEL                         COEF       AFP     REQ
deepseek-v4.1-flash           2.50         3       1

AFP = (input + cache_read + output) × coefficient / 10,000; the coefficient is the plan's own and a promo halves it until its date.
Windows are rolling 5h / 7d / calendar month cuts, local only — not the control plane's anchors.
"#;
}
