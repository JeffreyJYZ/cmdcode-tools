// `vuse daily` / `hourly` / `session` / `model` — the four report subcommands.
//
// The envelopes are the family's (see `report_render`'s `REPORT_*_KEYS`): every
// binary in this crate emits the same keys, and the contract test in
// `tests.rs` asserts against those shared constants rather than a local copy.
// `source` is `"vercel-token-pass"`, because the local harness stores are where these
// rows came from.
//
// Two facts shape every line:
//
//   1. **Money is derived, never read.** The store writes `cost: 0` on every row
//      of this provider, so a report that summed the store's cost would print
//      $0.00 forever. Each turn is priced from `cmduse_core::vuse`'s published
//      sheet, and a model the sheet does not carry is left **unpriced** — no
//      dollar figure at all, named on a provenance line instead of being
//      silently priced at a sibling's rate or at zero.
//   2. **`cache_write` is `None`.** The provider never reports a cache write, so
//      a zero would be a fabricated measurement: every table prints `—` and the
//      JSON field is `null`, never `0`.
//
// Layout: `totals` is the accumulating figures, `turn` prices one model call and
// reads the stores, and one file per subcommand renders it.
mod bucket;
mod model;
mod session;
mod totals;
mod turn;

pub use bucket::bucket_text;
pub use model::model_report;
pub use session::session_text;

use crate::render::{compact, money, BOLD, RESET};
use crate::report_render::csv_field;

/// One word for where the rows came from, in the family's `source` slot.
const SOURCE: &str = "vercel-token-pass";

const DAY_MS: i64 = 86_400_000;

/// `YYYY-MM-DD` for a Unix day number, via the shared civil helper so no binary
/// drifts on the calendar.
fn date_of(day: i64) -> String {
    cmduse_core::dates::civil_from_days(day)
}

/// The tail a capped table ends with, and nothing when nothing was withheld.
/// The machine formats never reach here: they always carry every row.
fn more_tail(total: usize, shown: usize, dim: &str, reset: &str) -> String {
    if total <= shown {
        return String::new();
    }
    format!("{dim}… {} more{reset}\n", total - shown)
}

/// One CSV row, in the column order the header declares. `cache_write` prints
/// an empty field when unreported — never `0`.
fn csv_row(key: &str, t: &totals::Totals) -> String {
    format!(
        "{},{},{},{},{},{},{},{:.2},{:.2}\n",
        csv_field(key),
        t.turns,
        t.input,
        t.output,
        t.reasoning,
        t.cache_read,
        t.cache_write.map(|w| w.to_string()).unwrap_or_default(),
        t.usd,
        t.list_usd,
    )
}

/// The money column's header: estimated Token Pass allowance dollars.
pub(super) const MONEY_HEADER: &str = "Allowance";

/// The footnote every money-bearing table ends with, saying what the figure is.
pub(super) fn money_note(dim: &str, reset: &str) -> String {
    format!("{dim}{MONEY_FOOTNOTE}{reset}\n",)
}

const MONEY_FOOTNOTE: &str = "money is a local estimate: tokens priced at published Token Pass list prices and the plan multiplier";

/// One table row: the bucket label, then the four displayed columns.
fn table_row(key: &str, t: &totals::Totals, bold: bool) -> String {
    let (o, c) = if bold { (BOLD, RESET) } else { ("", "") };
    format!(
        " {o}{:<14}{c} {:>6} {:>10} {:>10} {:>10}\n",
        key,
        compact(t.turns),
        compact(t.input),
        compact(t.output),
        money(t.usd),
    )
}

#[cfg(test)]
mod tests;
