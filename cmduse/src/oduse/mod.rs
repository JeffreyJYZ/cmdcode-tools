// The oduse half of the cmduse crate: OpenDesign (open-design.ai) usage.
//
// Same CLI shape as cmduse/ocuse/arkuse, one source and one optional meter:
// the Open Design desktop app's own SQLite store (read-only) for per-turn
// tokens, plus two window meters and two wallet routes.
//
// The meters are the account's **real** figures, not an estimate: the desktop
// app ships a `vela` CLI that already holds the signed-in account, and
// `vela billing preflight` answers the plan's 5-hour and 7-day blocks with the
// server's own `resetsAt` — no cookie, no pasting. The console's
// `billing/snapshot` route carries the same two windows for a user-supplied
// session cookie. Only when neither answers are the windows this machine's own
// cut of the store, and every surface labels that `local estimate`.
//
// The wallet is a balance rather than a window: the account API's balance, then
// the app's local daemon. It prints beside the meters, never replacing them.
//
// Usage events carry no cache tokens, which understates a cache-heavy turn; the
// docs say so once and the dashboard says `estimate` only for a local figure.
pub mod api_vela;
pub mod api_wallet;
pub mod args;
pub mod caps;
pub mod catalogue;
pub mod cli;
pub mod db;
pub mod events;
pub mod help;
pub mod mcp;
pub mod meter;
pub mod meter_resolve;
pub mod od;
pub mod opencode;
pub mod period;
pub mod price;
pub mod render;
pub mod snapshot;
pub mod snapshot_window;
pub mod sources;
pub mod vela_fetch;
pub mod vela_run;
pub mod wallet;
pub mod watch;
pub mod window;

pub use cli::run;
pub use render::{render_json, render_text, statusline_template};
pub use window::{build, Report, Totals, LOOKBACK_SECS};

#[cfg(test)]
mod tests;
