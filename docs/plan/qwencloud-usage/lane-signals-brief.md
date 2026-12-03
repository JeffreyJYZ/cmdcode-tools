# Brief J — Ctrl-C must exit 0 in all five readers

`cmduse` (and its siblings) exit non-zero when the user presses Ctrl-C to leave the watch loop. That is wrong: an interrupt is the *documented way* to stop a live dashboard, so it is a successful, accepted action and the shell should see success.

## Files you own

- `cmduse/src/signals.rs` (new, shared helper)
- `cmduse/src/lib.rs` — declare the module and, if that is where the process entry lives, install the handler
- `cmduse/src/bin/*.rs` — the five pairs (`cmduse`, `ocuse`, `arkuse`, `oduse`, `quse` + their `*dev` twins) if installation belongs there instead
- `cmduse/Cargo.toml` + `Cargo.lock` — **only** if a dependency is genuinely required (see below)

Do not edit anything under `cmduse/src/quse/`, `cmduse/src/oduse/`, `cmduse/src/ocuse/`, `cmduse/src/arkuse/` internals, or `opencode-plugin/` — other lanes and I are in those.

## The fix

Install a handler for **SIGINT** and **SIGTERM** at process start that terminates cleanly with status **0**. Requirements:

1. Restore the terminal before exiting if the watch loop changed it (cursor visibility, alternate screen) — a dashboard that dies mid-frame must not leave the cursor hidden. Check what the watch loop actually does (`cmduse/src/watch_tick.rs` and each binary's watch) and restore exactly that.
2. Exit 0 for an interrupt **at any point**, including before the loop starts, and for SIGTERM (a supervisor stopping the process is equally a normal stop).
3. Never treat the interrupt as an error path: no error line, no "aborted" message, nothing on stderr.
4. Do not swallow signals in `--json`/`-1` mode in a way that changes exit codes for real failures — a genuine error still exits non-zero.
5. A second Ctrl-C, if the handler is slow, must still kill the process rather than trapping it forever.

Prefer the smallest dependency that does this correctly (`ctrlc` is the usual choice and is tiny); if you can do it with a syscall and no new dependency, that is better, but correctness first. If you add a dependency, say which and why in the report.

## Tests

- a unit test for the shared helper's decision (which signals are treated as a clean stop);
- an integration test that spawns a built binary, sends SIGINT, and asserts exit status 0 — gate it behind the binary existing, or reuse the pattern the repo's other spawn tests use for `*dev` binaries, and state how you ran it;
- a test that a real failure still exits non-zero.

## Rules

- `rg`, never `grep`/`find`; `fd`, never `find`; explicit paths.
- Foreground only; never watch CI; never commit, push, tag or publish.
- Gate: `cargo test`, `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`.

## Report

`docs/plan/qwencloud-usage/lane-signals-report.md`; reply with the handler design, the dependency decision, and the spawned-binary SIGINT test result.