//! Whole-frame density: one assertion per binary fixture, plus a narrow-width
//! table check. The rule boundaries live in `layout.rs` and `rules.rs`.

use super::fixtures;
use crate::frame::{render, Frame, PctSource, RenderOptions, Unit, WindowRow};

#[test]
fn every_binary_fixture_keeps_its_own_density() {
    let opts = RenderOptions::at(80);
    let cmd = render(&fixtures::cmduse::frame(), &opts);
    assert!(
        cmd.contains("Command Code · GOAT · ends 2027-01-05"),
        "{cmd}"
    );
    assert!(
        cmd.contains("21.1% of $70.00 used · $14.75 · resets in 28d 18h · local"),
        "{cmd}"
    );
    assert!(
        cmd.contains("5h 36.7% (reset 1h 47m) · wk 42.1% (reset 4d 23h)"),
        "{cmd}"
    );
    assert!(cmd.contains("1,204 requests · $14.74"), "{cmd}");
    assert!(cmd.contains("Model spend (local)"), "{cmd}");
    assert!(cmd.contains("deepseek-v4.1-flash"), "{cmd}");

    let oc = render(&fixtures::ocuse::frame(), &opts);
    assert!(
        oc.contains("99% of the limit used · $87.15 · resets in 5d 22h · server"),
        "{oc}"
    );
    assert!(
        oc.contains("5h no usage yet (reset 4h 59m) · wk no usage yet (reset 6d 13h)"),
        "{oc}"
    );
    assert!(oc.contains("LIMIT") && oc.contains("REQ"), "{oc}");

    let ark = render(&fixtures::arkuse::frame(), &opts);
    assert!(
        ark.contains("53% of 100,000 AFP used (53,000) · resets in 24d 3h · server"),
        "{ark}"
    );
    assert!(
        ark.contains("5h 12% (reset 2h 10m) · Daily 9% (reset 3h) · wk 60% (reset 2d 8h)"),
        "{ark}"
    );
    assert!(ark.contains("AFP = (input + cache read + output)"), "{ark}");

    let od = render(&fixtures::oduse::frame(), &opts);
    assert!(
        od.contains("10.1% of 12,000 credits used (1,210) · resets in 9d 4h · local"),
        "{od}"
    );
    assert!(
        od.contains("5h 0.0% (reset 3h 54m) · wk 100.0% (reset 2h 54m)"),
        "{od}"
    );
    assert!(od.contains("vela"), "{od}");

    // The money pair makes the quse headline 88 columns, so read it at 100.
    let q = render(&fixtures::quse::frame(), &RenderOptions::at(100));
    assert!(
        q.contains(
            "29% of 45,000 credits used (13,053) · $32.63 of $112.50 used · resets in 26d · server"
        ),
        "{q}"
    );
    assert!(
        q.contains("5h none on this plan · wk none on this plan"),
        "{q}"
    );
    assert!(!q.contains("0%"), "a missing window printed as zero: {q}");
}

#[test]
fn a_wide_table_shrinks_its_name_column_before_any_figure() {
    let out = render(&fixtures::ocuse::frame(), &RenderOptions::at(40));
    for line in out.lines().filter(|l| l.contains("$87.15")) {
        assert!(line.chars().count() <= 40, "{line:?}");
        assert!(line.contains("$87.15"), "a figure was cut: {line:?}");
    }
}

#[test]
fn a_money_pair_rides_beside_the_credit_figure() {
    let priced = WindowRow {
        label: "Monthly".into(),
        used: 13_247.0,
        cap: Some(45_000.0),
        unit: Unit::Credits,
        money: Some((33.12, 112.50)),
        pct: Some(29.4),
        pct_source: PctSource::Server,
        reset: Some("26d 4h".into()),
        ..WindowRow::default()
    };
    let frame = |row: WindowRow| Frame {
        title: "Qwen Cloud".into(),
        windows: vec![row],
        ..Frame::default()
    };
    let with = render(&frame(priced.clone()), &RenderOptions::at(100));
    assert!(
        with.contains(
            "29.4% of 45,000 credits used (13,247) · $33.12 of $112.50 used · resets in 26d 4h · server"
        ),
        "{with}"
    );
    // The pair is additive: removing it leaves every other byte in place.
    let without = render(
        &frame(WindowRow {
            money: None,
            ..priced
        }),
        &RenderOptions::at(100),
    );
    assert_eq!(with.replace("$33.12 of $112.50 used · ", ""), without);
}
