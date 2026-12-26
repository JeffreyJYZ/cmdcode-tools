// `vuse`'s presentation: the dashboard frame, `--json`, the status line, and the
// two catalogues. It owns no measurement.
//
// The two inputs stay apart all the way to the last byte:
//
//   vuse::status  the server's own `usedPct` — the only measured figure, and the
//                 only percentage this module is allowed to print as a meter.
//   vuse::store   this machine's token counts — attribution, never a meter.
//
// That split is the whole design. A local percentage never sits beside the
// server's, because a store that read one machine cannot be a plan's quota and
// printing the two as peers invites reading the second as the first.
//
// Credits and dollars come from `cmduse_core::vuse`, which owns the rates; this
// module only formats them. `cache_write` stays `Option` on every path: the
// provider never reports one, so a `0` would be a fabricated measurement.
//
// Monthly is the only window. There is no 5-hour and no weekly block on this
// plan, so no renderer here invents one and the JSON carries those four keys as
// `null` — a consumer must see absence, not zero.
//
// Split by surface rather than by size (the `oduse` shape): the frame, the JSON,
// the status line and the catalogues each own a file, so a change to one cannot
// silently reformat another.
pub mod catalog;
mod dash;
mod ink;
mod json;
mod models;
mod status;
mod view;

// mod tests; // quse-specific render tests disabled; vuse render tests owned by coordinator

pub use catalog::{models_json, models_text, plans_json, plans_text};
pub use dash::dashboard;
pub use ink::Ink;
pub use json::dashboard_json;
pub use status::{statusline_json, statusline_template};
pub use view::{Local, View};

use std::sync::atomic::{AtomicBool, Ordering};

/// Gauge width when neither config nor `--bar-width` says otherwise — the same
/// default as the four siblings.
pub const DEFAULT_BAR_WIDTH: usize = 20;

/// Whether the full `--verbose` layout is in force.
///
/// `vuse` is new, so there is no yesterday's verbose frame to keep byte-identical
/// — rule 8 protects the three older binaries, and this one has no verbose path
/// to preserve. The flag exists so `--verbose` is a superset (every row, every
/// provenance line, no trimming) rather than a flag that is silently ignored.
static VERBOSE: AtomicBool = AtomicBool::new(cfg!(test));

/// Restore the full layout for this process (`--verbose` only).
pub fn set_verbose(on: bool) {
    VERBOSE.store(on, Ordering::Relaxed);
}

pub(crate) fn verbose() -> bool {
    VERBOSE.load(Ordering::Relaxed)
}

/// `YYYY-MM-DD` for a Unix day number, through the shared calendar so the four
/// binaries cannot drift.
pub fn date_of(day: i64) -> String {
    cmduse_core::dates::civil_from_days(day)
}
