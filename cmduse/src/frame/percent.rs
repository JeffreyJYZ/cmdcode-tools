//! The one percentage rule, and the figure slot every window prints through.

use super::types::{PctSource, WindowRow};
use crate::report_render::{pct_local, pct_verbatim};

/// The one percentage rule. A server-supplied percent prints verbatim (`53`,
/// never `53.0`); a locally computed or blended one is one decimal,
/// multiply-rounded (`36.7`). `PctSource` decides here and nowhere else.
pub fn format_pct(pct: f64, source: PctSource) -> String {
    match source {
        PctSource::Server => pct_verbatim(pct),
        PctSource::Local | PctSource::Blended => pct_local(pct),
    }
}

/// The figure slot of a window: `36.6%`, or the note/`—` when the source gave
/// no reading. A missing reading is never `0%`: zero is a measurement, and
/// printing it for silence claims an empty window.
pub fn figure(row: &WindowRow) -> String {
    match row.pct {
        Some(pct) => format!("{}%", format_pct(pct, row.pct_source)),
        None => row.note.clone().unwrap_or_else(|| "—".into()),
    }
}

/// A countdown without its preposition: `reset` is display text such as
/// `28d 18h` or `in 28d 18h`, and the caller writes `resets in …` /
/// `(reset …)` so the two halves never read `resets in in 28d`.
pub fn countdown(reset: &str) -> &str {
    reset.strip_prefix("in ").unwrap_or(reset)
}
