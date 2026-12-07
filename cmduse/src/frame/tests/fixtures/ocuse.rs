use super::{row, table};
use crate::frame::{Frame, PctSource, Unit, WindowRow};

pub fn frame() -> Frame {
    Frame {
        title: "OpenCode Go".into(),
        plan: Some("Go".into()),
        period_end: Some("2026-12-13".into()),
        windows: vec![
            WindowRow {
                pct: Some(99.0),
                pct_source: PctSource::Server,
                reset: Some("5d 22h".into()),
                bar: true,
                ..row("Monthly", 87.15, None, Unit::Dollars)
            },
            WindowRow {
                note: Some("no usage yet".into()),
                reset: Some("4h 59m".into()),
                ..row("5h", 0.0, None, Unit::Dollars)
            },
            WindowRow {
                note: Some("no usage yet".into()),
                reset: Some("6d 13h".into()),
                ..row("wk", 0.0, None, Unit::Dollars)
            },
        ],
        summary: Some("1,930 requests · $87.15 · 41.2M tokens · 98% success".into()),
        table: Some(table(
            "Models",
            &["MODEL", "LIMIT", "SPEND", "USE", "5H", "WK", "REQ"],
            &[
                (
                    "deepseek-v4.1-flash",
                    &["$100", "$87.15", "87%", "12%", "41%", "1,930"],
                ),
                ("glm-5.3", &["$20", "$4.20", "21%", "3%", "9%", "210"]),
            ],
        )),
        footnotes: vec![
            "console 99% vs 87.2% from this store's spend: usage outside this store, or a limit change not sampled here".into(),
        ],
        error: None,
    }
}
