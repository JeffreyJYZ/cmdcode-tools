use super::{row, table};
use crate::frame::{Frame, Unit, WindowRow};

pub fn frame() -> Frame {
    Frame {
        title: "OpenDesign".into(),
        plan: Some("Essential".into()),
        period_end: Some("2026-12-16".into()),
        windows: vec![
            WindowRow {
                pct: Some(10.1),
                reset: Some("9d 4h".into()),
                bar: true,
                ..row("Monthly", 1_210.0, Some(12_000.0), Unit::Credits)
            },
            WindowRow {
                pct: Some(0.0),
                reset: Some("3h 54m".into()),
                ..row("5h", 0.0, Some(5_000.0), Unit::Credits)
            },
            WindowRow {
                pct: Some(100.0),
                reset: Some("2h 54m".into()),
                ..row("wk", 15_000.0, Some(15_000.0), Unit::Credits)
            },
        ],
        summary: Some("312 turns · 1,210 credits".into()),
        table: Some(table(
            "Model spend",
            &["MODEL", "SPEND"],
            &[("deepseek-v4.1-flash", &["1,210"])],
        )),
        footnotes: vec!["Flash caps · vela (server windows); wallet $3.40".into()],
        error: None,
    }
}
