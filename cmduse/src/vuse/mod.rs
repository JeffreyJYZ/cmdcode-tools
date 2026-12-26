// The Vercel Token Pass Token Plan half (`vuse`): the server's monthly meter through
// the `vercel-token-pass` CLI, plus local token attribution from opencode's store and
// the `pi`/`dsh` logs. Credit and dollar math lives in `cmduse_core::vuse`.
//
// Monthly is the only window — the weekly quota was removed 2026-09-22 and
// there has never been a 5-hour one — so nothing here models a second window.
pub mod args;
pub mod cli;
pub mod credentials;
pub mod help;
pub mod mcp;
pub mod render;
pub mod report;
pub mod status;
pub mod store;
pub mod window;

// `--db` reaches every vuse reader through `$OPENCODE_DB`, which
// `store::default_path` already prefers. Nothing else needs a second path
// variable: `store.rs` is stable in this lane, and the flag is exported into the
// environment (set once, before the first read) by `cli::run`. A reader that
// wants the store must call `store::default_path()`, never a hardcoded XDG join,
// or `--db` skips it.

/// The entry point both bins call: `vuse` and its `vusedev` twin share it, so a
/// local build never shadows the installed binary.
pub fn run() {
    cli::run(cli::Tool::Vuse);
}
