//! Layout boundaries: gauge width, indentation, ascii, colour parity,
//! wrapping, and one density check per binary fixture.

use super::fixtures;
use super::strip_sgr;
use crate::frame::{render, Frame, RenderOptions, WindowRow};
use crate::report_render::gauge_width;

#[test]
fn gauge_width_floor() {
    // min(bar_width, 30, (width-2)/3), dropped below 8 glyphs.
    assert_eq!(gauge_width(40, 20), Some(12));
    assert_eq!(gauge_width(60, 20), Some(19));
    assert_eq!(gauge_width(80, 20), Some(20));
    assert_eq!(gauge_width(100, 20), Some(20));
    assert_eq!(gauge_width(80, 100), Some(26));
    assert_eq!(gauge_width(120, 100), Some(30));
    assert_eq!(gauge_width(26, 20), Some(8));
    assert_eq!(gauge_width(25, 20), None);
    assert_eq!(gauge_width(80, 5), None);
}

#[test]
fn gauge_gets_its_own_indented_row() {
    let frame = Frame {
        windows: vec![WindowRow {
            pct: Some(50.0),
            cap: Some(100.0),
            bar: true,
            ..WindowRow::default()
        }],
        ..Frame::default()
    };
    let out = render(
        &frame,
        &RenderOptions {
            width: 80,
            ..RenderOptions::default()
        },
    );
    let gauge = out
        .lines()
        .find(|l| l.contains('━') || l.contains('╱'))
        .expect("gauge row");
    assert!(gauge.starts_with("  "), "{gauge:?}");
    assert_eq!(gauge.chars().filter(|c| *c == '━' || *c == '╱').count(), 20);
}

#[test]
fn gauge_is_dropped_when_not_asked_for_or_unreadable() {
    let no_bar = Frame {
        windows: vec![WindowRow {
            pct: Some(50.0),
            bar: false,
            ..WindowRow::default()
        }],
        ..Frame::default()
    };
    assert!(!render(&no_bar, &RenderOptions::at(80)).contains('━'));
    let no_pct = Frame {
        windows: vec![WindowRow {
            pct: None,
            bar: true,
            note: Some("no usage yet".into()),
            ..WindowRow::default()
        }],
        ..Frame::default()
    };
    assert!(!render(&no_pct, &RenderOptions::at(80)).contains('━'));
    let narrow = Frame {
        windows: vec![WindowRow {
            pct: Some(50.0),
            bar: true,
            ..WindowRow::default()
        }],
        ..Frame::default()
    };
    assert!(!render(&narrow, &RenderOptions::at(25)).contains('━'));
}

#[test]
fn ascii_gauge_uses_hash_and_dash() {
    let frame = Frame {
        windows: vec![WindowRow {
            pct: Some(30.0),
            bar: true,
            ..WindowRow::default()
        }],
        ..Frame::default()
    };
    let out = render(
        &frame,
        &RenderOptions {
            width: 60,
            ascii: true,
            ..RenderOptions::default()
        },
    );
    assert!(out.contains('#'), "{out}");
    assert!(out.contains('-'), "{out}");
    assert!(!out.contains('━') && !out.contains('╱'), "{out}");
}

#[test]
fn colour_off_is_plain_and_stripping_colour_restores_it() {
    for (name, frame) in fixtures::all() {
        let plain = render(&frame, &RenderOptions::at(80));
        assert!(!plain.contains('\x1b'), "{name}: plain output carries SGR");
        let coloured = render(
            &frame,
            &RenderOptions {
                width: 80,
                colour: true,
                ..RenderOptions::default()
            },
        );
        assert!(
            coloured.contains('\x1b'),
            "{name}: colour on emitted nothing"
        );
        assert_eq!(strip_sgr(&coloured), plain, "{name}: colour changed text");
    }
}

#[test]
fn a_long_actionable_line_wraps_but_never_clips() {
    let command = "arkcli auth login --profile prod-east-1";
    let error = format!("run `{command}` and retry, or set ARK_PROFILE to a valid profile");
    let frame = Frame {
        title: "Volcengine ARK".into(),
        error: Some(error.clone()),
        ..Frame::default()
    };
    let out = render(&frame, &RenderOptions::at(30));
    assert!(out.contains("error:"), "{out}");
    for token in error.split_whitespace() {
        assert!(
            out.lines()
                .any(|line| line.split_whitespace().any(|w| w == token)),
            "token {token:?} lost:\n{out}"
        );
    }
    for line in out.lines() {
        if line.chars().count() > 30 {
            // Only an indivisible word may overflow; a line is never cut.
            assert!(
                line.split_whitespace().any(|w| w.len() > 30),
                "line clipped instead of wrapped: {line:?}"
            );
        }
    }
}
