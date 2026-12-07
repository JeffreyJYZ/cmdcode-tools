//! One realistic frame per binary, built from the figures each source
//! actually publishes (see `docs/plan/dashboard-core/recon.md`).

pub(super) mod arkuse;
pub(super) mod cmduse;
pub(super) mod ocuse;
pub(super) mod oduse;
pub(super) mod quse;

use crate::frame::{Frame, ModelRow, ModelTable, Unit, WindowRow};

/// A window with only the fields a source-forced row may start from.
fn row(label: &str, used: f64, cap: Option<f64>, unit: Unit) -> WindowRow {
    WindowRow {
        label: label.into(),
        used,
        cap,
        unit,
        ..WindowRow::default()
    }
}

fn table(title: &str, columns: &[&str], rows: &[(&str, &[&str])]) -> ModelTable {
    ModelTable {
        title: title.into(),
        columns: columns.iter().map(|c| c.to_string()).collect(),
        rows: rows
            .iter()
            .map(|(name, cells)| ModelRow {
                name: name.to_string(),
                cells: cells.iter().map(|c| c.to_string()).collect(),
            })
            .collect(),
    }
}

/// Every binary's frame, named, so a cross-cutting rule is asserted once.
pub fn all() -> Vec<(&'static str, Frame)> {
    vec![
        ("cmduse", cmduse::frame()),
        ("ocuse", ocuse::frame()),
        ("arkuse", arkuse::frame()),
        ("oduse", oduse::frame()),
        ("quse", quse::frame()),
    ]
}
