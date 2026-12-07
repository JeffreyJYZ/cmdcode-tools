use super::{row, table};
use crate::frame::{Frame, Unit, WindowRow};

pub fn frame() -> Frame {
    Frame {
        title: "Command Code".into(),
        plan: Some("GOAT".into()),
        period_end: Some("2027-01-05".into()),
        windows: vec![
            WindowRow {
                pct: Some(21.1),
                reset: Some("28d 18h".into()),
                bar: true,
                ..row("Monthly", 14.75, Some(70.0), Unit::Dollars)
            },
            WindowRow {
                pct: Some(36.7),
                reset: Some("1h 47m".into()),
                ..row("5h", 3.21, Some(8.75), Unit::Dollars)
            },
            WindowRow {
                pct: Some(42.1),
                reset: Some("4d 23h".into()),
                ..row("wk", 29.48, Some(70.0), Unit::Dollars)
            },
        ],
        summary: Some("1,204 requests · $14.74 · 3.2M tokens · 99% success".into()),
        table: Some(table(
            "Model spend (local)",
            &["MODEL", "SPEND"],
            &[
                ("deepseek-v4.1-flash", &["$12.10"]),
                ("glm-5.3", &["$2.64"]),
            ],
        )),
        footnotes: vec![
            "credit figures from the Command Code account API".into(),
            "model spend from this machine's session logs".into(),
        ],
        error: None,
    }
}
