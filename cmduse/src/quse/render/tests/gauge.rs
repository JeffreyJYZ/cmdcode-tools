// The gauge's own rules: it is a row, it fits the frame, and it never touches
// the meter line's figures. The bug these pin shipped with every test green —
// the bar was appended after `· server`, so at a normal width it wrapped into a
// glyph row under a line that read as truncated.
use super::fixtures::{meter, report, view};
use crate::quse::render::dash::gauge_row;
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
        let frame = dashboard(&v);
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
    let frame = dashboard(&coloured(&source, &report));
    let row = gauge_row(3.0, DEFAULT_BAR_WIDTH, Some(80), &Ink::new(true)).expect("a row");
    assert!(row.contains('━'), "{row}");
    assert!(!row.contains("server"), "{row}");
    assert!(row.starts_with("  "), "indented: {row}");
    // Whichever line carries the bar, it is never the meter line.
    for line in frame.lines() {
        if line.contains('━') {
            assert!(
                !plain_text(line).ends_with("· server"),
                "the bar is glued to the meter line: {line}"
            );
        }
    }
}

/// Whatever the frame width, the gauge row fits it — measured in display columns
/// at the three widths the brief names, with `-w 24` asked for.
#[test]
fn the_gauge_row_never_exceeds_the_frame_width() {
    let ink = Ink::new(true);
    for frame in [40usize, 60, 80] {
        let row = gauge_row(5.4, 24, Some(frame), &ink).expect("a row at this width");
        assert!(
            display_width(&row) <= frame,
            "frame {frame}: {} columns: {row}",
            display_width(&row)
        );
        // The row is also what the wrapper measures — bytes, not columns — so it
        // must survive `wrap_line` as one line.
        let wrapped = crate::wrap_line(&row, Some(frame));
        assert_eq!(wrapped.len(), 1, "frame {frame} wrapped: {wrapped:?}");
    }
}

/// Below the floor the row is dropped, never drawn as a stub.
#[test]
fn the_gauge_row_is_absent_below_the_floor() {
    let ink = Ink::new(true);
    for frame in [0usize, 4, 9, 10] {
        assert!(
            gauge_row(5.4, 24, Some(frame), &ink).is_none(),
            "frame {frame} must not draw a bar"
        );
    }
    // A bar asked for narrower than the floor is dropped too.
    assert!(gauge_row(5.4, 4, Some(80), &ink).is_none());
    // `None` is "no answer", never zero columns: the default frame still draws.
    assert!(gauge_row(5.4, 24, None, &ink).is_some());
}

/// A piped frame stays plain: no bar anywhere, and no `stty` call either.
#[test]
fn a_piped_frame_carries_no_gauge_at_all() {
    let source = Source::Cli(meter());
    let report = report();
    let frame = dashboard(&view(&source, &report));
    for glyph in GAUGE_GLYPHS {
        assert!(!frame.contains(glyph), "plain frame: {frame}");
    }
    assert!(!frame.contains('\x1b'), "no escape leaks: {frame}");
}

/// The bar is the only thing the fix adds: the percentages and the money read
/// exactly as they did before, in both modes.
#[test]
fn the_percentages_and_money_are_unchanged() {
    let source = Source::Cli(meter());
    let report = report();
    let plain = dashboard(&view(&source, &report));
    let coloured_frame = dashboard(&coloured(&source, &report));
    let plain_meter = plain.lines().nth(1).expect("a meter line");
    let coloured_meter = coloured_frame.lines().nth(1).expect("a meter line");
    assert_eq!(plain_text(coloured_meter), plain_meter);
    assert!(plain_meter.contains("3.0% of 45,000 credits used (1,360)"));
    assert!(plain_meter.contains("$3.40 of $112.50 used"));
}
