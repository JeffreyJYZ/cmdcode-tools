//! Headline cell packing on top of the crate's one line wrapper.
//!
//! `wrap_line` (crate root) measures display columns and never splits a word,
//! which is exactly what the frames need: every glyph they use (`·`, `━`, `╱`,
//! `—`, `…`) is one column, and a line that already fits passes through
//! untouched. This module adds only the headline rule: cells joined by ` · `
//! are atomic, and the source word never stands alone.

mod headline;

pub use headline::headline;

/// Visible display columns in `line`, as the wrapper counts them.
pub fn columns(line: &str) -> usize {
    crate::visible_columns(line)
}

/// Wrap at `width` display columns with the crate's shared wrapper.
pub fn wrap(line: &str, width: Option<usize>) -> Vec<String> {
    crate::wrap_line(line, width)
}
