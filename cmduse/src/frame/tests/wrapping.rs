//! Wrapping boundaries: display columns, headline cells, and the source word.

use crate::frame::{render, Frame, PctSource, RenderOptions, Unit, WindowRow};

#[test]
fn wrapping_counts_display_columns_not_bytes() {
    // `·` is 2 bytes but 1 column: 9 columns fit 10, 11 bytes do not.
    let line = "a · b · c";
    assert_eq!(crate::frame::wrap::columns(line), 9);
    assert_eq!(
        crate::frame::wrap::wrap(line, Some(10)),
        vec![line.to_string()]
    );
}

/// A window whose headline is long enough to wrap at 40, 60 and 80.
fn quse_window() -> WindowRow {
    WindowRow {
        label: "Monthly".into(),
        used: 13_257.0,
        cap: Some(45_000.0),
        unit: Unit::Credits,
        money: Some((33.14, 112.50)),
        pct: Some(29.5),
        pct_source: PctSource::Server,
        reset: Some("26d 3h".into()),
        ..WindowRow::default()
    }
}

#[test]
fn a_headline_wraps_only_between_cells() {
    let frame = Frame {
        title: "Qwen Cloud".into(),
        windows: vec![quse_window()],
        ..Frame::default()
    };
    for width in [40, 60, 80] {
        let out = render(&frame, &RenderOptions::at(width));
        let body: Vec<&str> = out.lines().skip(1).collect();
        for line in &body {
            assert!(
                line.chars().count() <= width,
                "width {width}: {line:?} overflows"
            );
            assert_ne!(line.trim(), "server", "width {width}: source alone:\n{out}");
        }
        // A cell is whole on one row: no `26d` / `3h` split, no cut pair.
        for cell in ["(13,257)", "$33.14 of $112.50 used", "resets in 26d 3h"] {
            assert!(
                body.iter().any(|l| l.contains(cell)),
                "width {width}: {cell:?} split:\n{out}"
            );
        }
        let last = body.last().expect("headline");
        assert!(last.contains("server"), "width {width}:\n{out}");
    }
}

#[test]
fn a_trailing_source_word_never_wraps_alone() {
    // 90 columns of headline: at 80 the source is the only word left over, and
    // a byte-counting wrap strands it the same way.
    let frame = Frame {
        title: "Qwen Cloud".into(),
        windows: vec![quse_window()],
        ..Frame::default()
    };
    for width in [40, 60, 80] {
        let out = render(&frame, &RenderOptions::at(width));
        let body: Vec<&str> = out.lines().skip(1).collect();
        let last = body.last().expect("headline");
        assert!(last.contains("server"), "width {width}:\n{out}");
        assert!(
            last.split_whitespace().count() > 1,
            "width {width}: source orphaned:\n{out}"
        );
        for line in body {
            assert!(
                line.chars().count() <= width,
                "width {width}: {line:?} overflows"
            );
        }
    }
}
