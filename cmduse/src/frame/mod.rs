//! The one dashboard frame all five binaries draw through.
//!
//! A binary fills a [`Frame`] with what its source publishes and calls
//! [`render`]; layout and formatting rules live here, once:
//!
//! 1. `title · plan · ends <date>`
//! 2. headline window (`windows[0]`)
//! 3. secondary windows on one line
//! 4. a gauge on its own indented row, per row that asked for one
//! 5. summary line
//! 6. model table
//! 7. footnotes, one fact each
//! 8. error line last, only when actionable
//!
//! Non-negotiable rules enforced here, not in the adapters:
//!
//! - A server percent prints verbatim (`53`, never `53.0`); a local or
//!   blended one is one decimal, multiply-rounded. [`PctSource`] decides.
//! - A window with no reading prints its note or `—`, never `0%`.
//! - Every percentage states its own window, and the headline slot belongs
//!   to `windows[0]`; a binary never puts a 5-hour figure there.
//! - Prose wraps at the frame width and a word is never split, so a command
//!   is moved to the next row instead of being truncated.
//! - Colour off emits no SGR: the plain text is byte-identical to the
//!   coloured text with its escapes stripped. ASCII mode swaps the gauge
//!   glyphs for `#`/`-`.

mod layout;
mod percent;
mod table;
mod types;
mod wrap;

pub use layout::render;
pub use types::{Frame, ModelRow, ModelTable, PctSource, RenderOptions, Unit, WindowRow};

#[cfg(test)]
mod tests;
