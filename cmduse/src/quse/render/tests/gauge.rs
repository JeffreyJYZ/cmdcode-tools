// The gauge's own rules, read through the dashboard a human sees: it is a row,
// it fits the frame, and it never touches the meter line's figures. The bug
// these pin shipped with every test green — the bar was appended after
// `· server`, so at a normal width it wrapped into a glyph row under a line that
// read as truncated. The drawing itself now lives in `crate::frame`.
use super::fixtures::{meter, report, view};
use crate::quse::render::dash::dashboard_at;
use crate::quse::render::*;
use crate::quse::status::Source;

/// A view with colour on, which is the only mode that draws a bar.
fn coloured<'a>(source: &'a Source, report: &'a crate::quse::store::Report) -> View<'a> {
    let mut v = view(source, report);
    v.colour = true;
    v
}

/// SGR escapes out, so a line can be measured and compared as a human sees it.
fn plain_text(line: &str) -> String {
    let mut out = String::new();
    let mut cs = line.chars().peekable();
    while let Some(c) = cs.next() {
        if c == '\x1b' {
            for e in cs.by_ref() {
                if e.is_ascii_alphabetic() {
                    break;
                }
            }
            continue;
        }
        out.push(c);
    }
    out
}

/// Display width of a rendered line: escapes are zero width, every glyph here is
/// one column.
fn display_width(line: &str) -> usize {
    plain_text(line).chars().count()
}

const GAUGE_GLYPHS: [char; 2] = ['━', '╱'];

/// The meter line carries no gauge glyph, in colour and in plain mode: the source
/// word ends that line, and nothing may follow it.
#[test]
fn the_meter_line_carries_no_gauge_in_either_mode() {
    let source = Source::Cli(meter());
    let report = report();
    for colour in [false, true] {
        let mut v = view(&source, &report);
        v.colour = colour;
        // Wide enough that the headline is one line: the source word is its last
        // segment, and the gauge is never allowed to follow it.
        let frame = dashboard_at(&v, Some(120));
        let meter_line = frame.lines().nth(1).expect("a meter line");
        for glyph in GAUGE_GLYPHS {
            assert!(
                !meter_line.contains(glyph),
                "colour={colour} meter line: {meter_line}"
            );
        }
        assert!(
            plain_text(meter_line).ends_with("· server"),
            "the source word ends the line: {meter_line}"
        );
    }
}

/// The bar gets its own row, indented under the percentage, and never shares a
/// line with the source word.
#[test]
fn the_gauge_is_its_own_row_under_the_meter_line() {
    let source = Source::Cli(meter());
    let report = report();
    let frame = dashboard_at(&coloured(&source, &report), Some(80));
    let row = frame
        .lines()
        .find(|line| line.contains('━'))
        .expect("a gauge row");
    assert!(row.starts_with("  "), "indented: {row}");
    assert!(!plain_text(row).contains("server"), "{row}");
    // Whichever line carries the bar, it is never the meter line.
    let meter_line = frame.lines().nth(1).expect("a meter line");
    assert!(!meter_line.contains('━'), "{meter_line}");
}

/// Whatever the frame width, no line exceeds it — the gauge row included.
#[test]
fn the_frame_never_exceeds_its_width() {
    let source = Source::Cli(meter());
    let report = report();
    let v = coloured(&source, &report);
    for width in [40usize, 60, 80] {
        let frame = dashboard_at(&v, Some(width));
        for line in frame.lines() {
            assert!(
                display_width(line) <= width,
                "width {width}: {} columns: {line:?}",
                display_width(line)
            );
        }
    }
}

/// Below the floor the row is dropped, never drawn as a stub; and a frame
/// without colour never draws one at all.
#[test]
fn the_gauge_is_absent_below_the_floor_and_without_colour() {
    let source = Source::Cli(meter());
    let report = report();
    let v = coloured(&source, &report);
    // 20 columns leaves (20 - 2) / 3 = 6 glyphs, below the 8-glyph floor.
    let narrow = dashboard_at(&v, Some(20));
    for glyph in GAUGE_GLYPHS {
        assert!(!narrow.contains(glyph), "frame 20 drew a stub: {narrow}");
    }
    // A piped frame stays plain: no bar anywhere.
    let plain = dashboard_at(&view(&source, &report), Some(80));
    for glyph in GAUGE_GLYPHS {
        assert!(!plain.contains(glyph), "plain frame: {plain}");
    }
    assert!(!plain.contains('\x1b'), "no escape leaks: {plain}");
}

/// The bar is the only thing colour adds: the percentages read exactly as they
/// do in plain mode.
#[test]
fn the_percentages_are_unchanged_by_colour() {
    let source = Source::Cli(meter());
    let report = report();
    let plain = dashboard_at(&view(&source, &report), Some(80));
    let coloured_frame = dashboard_at(&coloured(&source, &report), Some(80));
    let plain_meter = plain.lines().nth(1).expect("a meter line");
    let coloured_meter = coloured_frame.lines().nth(1).expect("a meter line");
    assert_eq!(plain_text(coloured_meter), plain_meter);
    assert!(
        plain_meter.contains("3% of 45,000 credits used (1,360)"),
        "{plain_meter}"
    );
}
