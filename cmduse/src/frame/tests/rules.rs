//! Rule boundaries: percentage formatting, missing readings, unit formatting.

use crate::frame::percent::{countdown, figure, format_pct};
use crate::frame::{PctSource, Unit, WindowRow};

#[test]
fn server_percent_prints_verbatim() {
    assert_eq!(format_pct(53.0, PctSource::Server), "53");
    assert_eq!(format_pct(53.5, PctSource::Server), "53.5");
    assert_eq!(format_pct(99.0, PctSource::Server), "99");
    let row = WindowRow {
        pct: Some(53.0),
        pct_source: PctSource::Server,
        ..WindowRow::default()
    };
    assert_eq!(figure(&row), "53%");
    assert_ne!(figure(&row), "53.0%");
}

#[test]
fn local_percent_is_one_decimal_multiply_rounded() {
    assert_eq!(format_pct(36.66, PctSource::Local), "36.7");
    // 2.25 is exactly representable: half-away rounds to 2.3, `{:.1}` half-even
    // would print 2.2. The rule is multiply-round, never bare `{:.1}`.
    assert_eq!(format_pct(2.25, PctSource::Local), "2.3");
    assert_eq!(format_pct(36.66, PctSource::Blended), "36.7");
}

#[test]
fn missing_reading_is_a_dash_or_its_note_never_zero() {
    assert_eq!(figure(&WindowRow::default()), "—");
    let noted = WindowRow {
        note: Some("no usage yet".into()),
        ..WindowRow::default()
    };
    assert_eq!(figure(&noted), "no usage yet");
}

#[test]
fn units_format_cap_and_used_alike() {
    assert_eq!(Unit::Credits.format_with_unit(45_000.0), "45,000 credits");
    assert_eq!(Unit::Afp.format_with_unit(100_000.0), "100,000 AFP");
    assert_eq!(Unit::Dollars.format_with_unit(14.75), "$14.75");
    assert_eq!(Unit::Requests.format(1_204.0), "1,204");
    assert_eq!(crate::report_render::grouped(13_053.5), "13,053.5");
    assert_eq!(crate::report_render::grouped(999.0), "999");
}

#[test]
fn countdown_drops_a_duplicated_preposition() {
    assert_eq!(countdown("in 28d 18h"), "28d 18h");
    assert_eq!(countdown("28d 18h"), "28d 18h");
}
