use super::{row, table};
use crate::frame::{Frame, PctSource, Unit, WindowRow};

fn server(label: &str, used: f64, cap: f64, pct: f64, reset: &str) -> WindowRow {
    WindowRow {
        pct: Some(pct),
        pct_source: PctSource::Server,
        reset: Some(reset.into()),
        ..row(label, used, Some(cap), Unit::Afp)
    }
}

pub fn frame() -> Frame {
    Frame {
        title: "Volcengine ARK".into(),
        plan: Some("Medium".into()),
        period_end: Some("2027-01-01".into()),
        windows: vec![
            WindowRow {
                bar: true,
                ..server("Monthly", 53_000.0, 100_000.0, 53.0, "24d 3h")
            },
            server("5h", 1_200.0, 10_000.0, 12.0, "2h 10m"),
            server("Daily", 4_500.0, 50_000.0, 9.0, "3h"),
            server("wk", 21_000.0, 35_000.0, 60.0, "2d 8h"),
        ],
        summary: Some("812 requests · 53,000 AFP · 9.1M tokens".into()),
        table: Some(table(
            "Models",
            &["MODEL", "COEF", "AFP", "REQ"],
            &[
                ("deepseek-v4.1-flash", &["2.5", "41,250", "620"]),
                ("kimi-k3", &["10", "11,750", "192"]),
            ],
        )),
        footnotes: vec![
            "AFP = (input + cache read + output) × coef / 10,000 · 1 AFP = ¥0.002".into(),
            "windows: ARK control plane (server); model rows: local".into(),
        ],
        error: None,
    }
}
