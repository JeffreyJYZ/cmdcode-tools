//! Headline wrapping: cells are atomic, the source rides with its cell.

use super::{columns, wrap};

/// Wrap a headline at cell boundaries. A headline is cells joined by ` · ` (a
/// percentage with its figure, a money pair, a reset, the source word), and a
/// cell never splits: when the next one does not fit it moves to the next row
/// whole, so `resets in 26d 3h` can never become `26d` / `3h`. The trailing
/// `source` cell is glued to the cell before it, so it is never alone on a row;
/// only when that pair cannot fit at all does the preceding cell word-wrap,
/// with the source still attached to its last piece. A cell wider than the
/// whole line is the one case that still word-wraps, since nothing else fits.
pub fn headline(line: &str, source: &str, width: Option<usize>) -> Vec<String> {
    let Some(width) = width.filter(|&w| w > 0) else {
        return vec![line.into()];
    };
    let mut cells: Vec<String> = line.split(" · ").map(str::to_string).collect();
    if cells.len() >= 2 && cells.last().map(String::as_str) == Some(source) {
        let src = cells.pop().unwrap_or_default();
        let prev = cells.pop().unwrap_or_default();
        let pair = format!("{prev} · {src}");
        if columns(&pair) <= width {
            cells.push(pair);
        } else {
            let room = width.saturating_sub(columns(&src) + 3).max(1);
            let mut pieces = wrap(&prev, Some(room));
            let last = pieces.pop().unwrap_or_default();
            pieces.push(format!("{last} · {src}"));
            cells.extend(pieces);
        }
    }
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    for cell in cells {
        if cur.is_empty() {
            cur = cell;
        } else if columns(&cur) + 3 + columns(&cell) <= width {
            cur.push_str(" · ");
            cur.push_str(&cell);
        } else {
            lines.push(std::mem::take(&mut cur));
            cur = cell;
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
        .into_iter()
        .flat_map(|l| wrap(&l, Some(width)))
        .collect()
}
