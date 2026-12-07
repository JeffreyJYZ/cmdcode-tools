use super::{row, table};
use crate::frame::{Frame, PctSource, Unit, WindowRow};

pub fn frame() -> Frame {
    Frame {
        title: "Qwen Cloud".into(),
        plan: Some("Essential".into()),
        period_end: Some("2027-01-02".into()),
        windows: vec![
            WindowRow {
                pct: Some(29.0),
                pct_source: PctSource::Server,
                reset: Some("26d".into()),
                bar: true,
                money: Some((32.63, 112.50)),
                ..row("Monthly", 13_053.0, Some(45_000.0), Unit::Credits)
            },
            WindowRow {
                note: Some("none on this plan".into()),
                ..row("5h", 0.0, None, Unit::Credits)
            },
            WindowRow {
                note: Some("none on this plan".into()),
                ..row("wk", 0.0, None, Unit::Credits)
            },
        ],
        summary: Some("5,022 turns · 1,636.1M tokens".into()),
        table: Some(table(
            "Models",
            &["MODEL", "TURNS", "TOKENS"],
            &[("deepseek-v4.1-flash-1017", &["5,022", "1,636.1M"])],
        )),
        footnotes: vec![
            "400 credits = $1 of list-price usage (derived from the plan's worked example)".into(),
        ],
        error: None,
    }
}
