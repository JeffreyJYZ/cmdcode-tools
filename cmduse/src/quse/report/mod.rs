// `quse daily` / `hourly` / `session` / `model` — the four report subcommands.
//
// The envelopes are the family's (see `report_render`'s `REPORT_*_KEYS`): every
// binary in this crate emits the same keys, and the contract test in
// `tests.rs` asserts against those shared constants rather than a local copy.
// `source` is `"qwencloud"`, because the local harness stores are where these
// rows came from.
//
// Two facts shape every line:
//
//   1. **Money is derived, never read.** The store writes `cost: 0` on every row
//      of this provider, so a report that summed the store's cost would print
//      $0.00 forever. Each turn is priced from `cmduse_core::qwen`'s published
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
const SOURCE: &str = "qwencloud";

/// The peak block `core/qwen.json` publishes for `deepseek-v4.1-flash-1017`:
/// 08:00–22:00 in UTC+8 at the full rate, everything else halved. The offset is
/// fixed, so the test is plain arithmetic on the row's own instant — never the
/// machine's timezone, which would price the same turn differently on two hosts.
const PEAK_START_HOUR: i64 = 8;
const PEAK_END_HOUR: i64 = 22;
const PEAK_OFFSET_MS: i64 = 8 * 3_600_000;

const DAY_MS: i64 = 86_400_000;
const HOUR_MS: i64 = 3_600_000;

/// Was this instant inside the model's peak block? Only models with an
/// `off_peak_fraction` care; the others ignore the answer.
fn is_peak(at_ms: i64) -> bool {
    let hour = (at_ms + PEAK_OFFSET_MS).div_euclid(HOUR_MS).rem_euclid(24);
    (PEAK_START_HOUR..PEAK_END_HOUR).contains(&hour)
}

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
        "{},{},{},{},{},{},{},{:.2}\n",
        csv_field(key),
        t.turns,
        t.input,
        t.output,
        t.reasoning,
        t.cache_read,
        t.cache_write.map(|w| w.to_string()).unwrap_or_default(),
        t.usd,
    )
}

/// The money column's header. Not `Cost`: this figure is a local pricing of
/// tokens with cache reads billed at the input rate, because Qwen publishes no
/// cache rate — on a cache-heavy account it runs several times the server's own
/// usage value. `≤$` says "at most" in the column itself, so a reader scanning
/// the table cannot take it for money spent.
pub(super) const MONEY_HEADER: &str = "≤$";

/// The footnote every money-bearing table ends with, saying what the figure is
/// and why it is an upper bound. One line, printed once per table.
pub(super) fn money_note(dim: &str, reset: &str) -> String {
    format!("{dim}{MONEY_FOOTNOTE}{reset}\n",)
}

const MONEY_FOOTNOTE: &str = "money is an upper bound: local tokens priced with cache reads at the input rate, because Qwen publishes no cache rate";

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
