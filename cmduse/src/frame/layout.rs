//! The one layout: header, headline window, secondary windows, gauges,
//! summary, table, footnotes, error, in that order on every binary.

use super::percent::{countdown, figure, format_pct};
use super::table::render_table;
use super::types::{Frame, RenderOptions, Unit, WindowRow};
use super::wrap;
use crate::render::{BOLD, CYAN, DIM, RED, RESET};
use crate::report_render::{gauge_width, pct_gauge};

/// Draw one frame. `opts.width` wraps every prose line at display columns (a
/// command is never split mid-word) and bounds the gauge; table rows are left
/// unwrapped so their columns stay aligned. Colour off emits no SGR at all.
pub fn render(frame: &Frame, opts: &RenderOptions) -> String {
    let width = (opts.width > 0).then_some(opts.width);
    let mut lines: Vec<String> = Vec::new();

    push_prose(&mut lines, header(frame, opts.colour), width);
    if let Some(head) = frame.windows.first() {
        let (text, source) = headline(head);
        let wrapped = wrap::headline(&text, source.unwrap_or(""), width);
        lines.extend(wrapped.iter().map(|l| paint(l, opts.colour, CYAN)));
        let rest: Vec<String> = frame.windows.iter().skip(1).map(secondary).collect();
        if !rest.is_empty() {
            push_prose(
                &mut lines,
                paint(&rest.join(" · "), opts.colour, DIM),
                width,
            );
        }
        for row in &frame.windows {
            if let Some(gauge) = gauge(row, opts) {
                lines.push(gauge);
            }
        }
    }
    if let Some(summary) = &frame.summary {
        push_prose(&mut lines, summary.clone(), width);
    }
    if let Some(table) = &frame.table {
        lines.push(String::new());
        lines.extend(render_table(table, width, opts.colour));
    }
    for note in &frame.footnotes {
        push_prose(&mut lines, paint(note, opts.colour, DIM), width);
    }
    if let Some(error) = &frame.error {
        push_prose(&mut lines, error_line(error, opts.colour), width);
    }

    let mut out = String::new();
    for line in lines {
        out.push_str(&line);
        out.push('\n');
    }
    out
}

/// 1. `title · plan · ends <date>`.
fn header(frame: &Frame, colour: bool) -> String {
    let mut tail = Vec::new();
    if let Some(plan) = &frame.plan {
        tail.push(plan.clone());
    }
    if let Some(end) = &frame.period_end {
        tail.push(format!("ends {end}"));
    }
    let tail = if tail.is_empty() {
        String::new()
    } else {
        format!(" · {}", tail.join(" · "))
    };
    if colour {
        format!("{BOLD}{}{RESET}{DIM}{tail}{RESET}", frame.title)
    } else {
        format!("{}{tail}", frame.title)
    }
}

/// 2. The headline window: `<pct>% of <cap> <unit> used (<used>) · <money> ·
///    resets in <when> · <source>`, only the parts the source provides. No
///    label: the headline is the frame's own first window by construction.
///    `<used>` appears exactly once: in parentheses for a counted unit, as the
///    money segment for a dollar one. Returns the text and, when a reading
///    exists, the trailing source word the wrapper must not orphan.
fn headline(row: &WindowRow) -> (String, Option<&'static str>) {
    let mut parts = Vec::new();
    match row.pct {
        Some(pct) => {
            let pct = format_pct(pct, row.pct_source);
            let money = row.unit == Unit::Dollars;
            parts.push(match row.cap {
                Some(cap) if money => format!("{pct}% of {} used", row.unit.format(cap)),
                Some(cap) => format!(
                    "{pct}% of {} used ({})",
                    row.unit.format_with_unit(cap),
                    row.unit.format(row.used)
                ),
                None if money => format!("{pct}% of the limit used"),
                None => format!("{pct}% of the limit used ({})", row.unit.format(row.used)),
            });
            if let Some((used, cap)) = row.money {
                parts.push(format!(
                    "{} of {} used",
                    Unit::Dollars.format(used),
                    Unit::Dollars.format(cap)
                ));
            } else if money {
                parts.push(row.unit.format(row.used));
            }
            if let Some(reset) = &row.reset {
                parts.push(format!("resets in {}", countdown(reset)));
            }
            let source = row.pct_source.word();
            parts.push(source.into());
            (parts.join(" · "), Some(source))
        }
        None => {
            parts.push(row.note.clone().unwrap_or_else(|| "—".into()));
            if let Some((used, cap)) = row.money {
                parts.push(format!(
                    "{} of {} used",
                    Unit::Dollars.format(used),
                    Unit::Dollars.format(cap)
                ));
            }
            if let Some(reset) = &row.reset {
                parts.push(format!("resets in {}", countdown(reset)));
            }
            (parts.join(" · "), None)
        }
    }
}

/// 3. One secondary window: `5h 36.6% (reset 1h 48m)`.
fn secondary(row: &WindowRow) -> String {
    let mut s = format!("{} {}", row.label, figure(row));
    if let Some(reset) = &row.reset {
        s.push_str(&format!(" (reset {})", countdown(reset)));
    }
    s
}

/// 4. A gauge on its own indented row, for every row that asked for one and
///    has a reading. Dropped below 8 glyphs (see `gauge_width`).
fn gauge(row: &WindowRow, opts: &RenderOptions) -> Option<String> {
    if !row.bar {
        return None;
    }
    let pct = row.pct?;
    let width = gauge_width(opts.width, opts.bar_width)?;
    Some(format!(
        "  {}",
        pct_gauge(pct, width, opts.ascii, opts.colour)
    ))
}

/// 8. The error line, last and only when actionable.
fn error_line(error: &str, colour: bool) -> String {
    if colour {
        format!("{RED}error:{RESET} {error}")
    } else {
        format!("error: {error}")
    }
}

/// Wrap one prose line at the frame width. The frame's own wrapper counts
/// display columns and breaks at word boundaries only, so a command is moved
/// to the next row, never cut.
fn push_prose(out: &mut Vec<String>, line: String, width: Option<usize>) {
    out.extend(wrap::wrap(&line, width));
}

fn paint(text: &str, colour: bool, code: &str) -> String {
    if colour {
        format!("{code}{text}{RESET}")
    } else {
        text.to_string()
    }
}
