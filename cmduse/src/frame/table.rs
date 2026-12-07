//! The model table: one header row and one row per model.

use super::types::ModelTable;
use crate::render::{BOLD, RESET};

/// Render a model table: an optional title, the header row, then one row per
/// model. The name column is left-aligned and every supplied cell is
/// right-aligned; a column is as wide as its widest header or cell.
///
/// When the table is wider than the frame, the name column shrinks (names are
/// ellipsised) down to 8 columns before any figure is touched: a number cut in
/// half is wrong, a model name cut in half is still recognisable. Table rows
/// are returned unwrapped on purpose: wrapping one would break the columns.
pub fn render_table(table: &ModelTable, width: Option<usize>, colour: bool) -> Vec<String> {
    let cell_count = table
        .rows
        .iter()
        .map(|r| r.cells.len())
        .max()
        .unwrap_or(0)
        .max(table.columns.len().saturating_sub(1));
    let name_header = table.columns.first().map(String::as_str).unwrap_or("");
    let mut name_w = table
        .rows
        .iter()
        .map(|r| r.name.chars().count())
        .chain(std::iter::once(name_header.chars().count()))
        .max()
        .unwrap_or(0);
    let widths: Vec<usize> = (0..cell_count)
        .map(|i| {
            let header = table
                .columns
                .get(i + 1)
                .map(|c| c.chars().count())
                .unwrap_or(0);
            table
                .rows
                .iter()
                .map(|r| r.cells.get(i).map(|c| c.chars().count()).unwrap_or(0))
                .max()
                .unwrap_or(0)
                .max(header)
        })
        .collect();

    if let Some(width) = width.filter(|&w| w > 0) {
        let fixed: usize = 1 + widths.iter().map(|w| 1 + w).sum::<usize>();
        if fixed + name_w > width {
            name_w = width.saturating_sub(fixed).max(8);
        }
    }

    let mut out = Vec::new();
    if !table.title.is_empty() {
        out.push(paint(&table.title, colour, BOLD));
    }
    if !table.columns.is_empty() || cell_count > 0 {
        let mut line = format!("{name_header:<name_w$}");
        for (i, w) in widths.iter().enumerate() {
            let head = table.columns.get(i + 1).map(String::as_str).unwrap_or("");
            line.push_str(&format!(" {head:>w$}"));
        }
        out.push(paint(line.trim_end(), colour, BOLD));
    }
    for row in &table.rows {
        let name = fit_name(&row.name, name_w);
        let mut line = format!("{name:<name_w$}");
        for (i, w) in widths.iter().enumerate() {
            let cell = row.cells.get(i).map(String::as_str).unwrap_or("");
            line.push_str(&format!(" {cell:>w$}"));
        }
        out.push(line.trim_end().to_string());
    }
    out
}

/// A name padded to `w`, ellipsised when it does not fit (char-safe, so a
/// multibyte name is never split mid-glyph).
fn fit_name(name: &str, w: usize) -> String {
    if name.chars().count() <= w {
        return name.to_string();
    }
    if w == 0 {
        return String::new();
    }
    let kept: String = name.chars().take(w.saturating_sub(1)).collect();
    format!("{kept}…")
}

fn paint(text: &str, colour: bool, code: &str) -> String {
    if colour {
        format!("{code}{text}{RESET}")
    } else {
        text.to_string()
    }
}
