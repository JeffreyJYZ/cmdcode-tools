# Lane J report — Ctrl-C exits 0 in all five readers

## Handler design

`cmduse/src/signals.rs`, new shared module, `pub fn install()` called once at the top of every reader's `run()` — that is after the process entry, before argument parsing, so an interrupt during startup is covered too. Because `cmduse::run()` installs it, the `cmduse` and `cmdusedev` bins need no edit; the other eight bins (`ocuse`/`arkuse`/`oduse`/`quse` plus their `*dev` twins) get one `cmd_usage::signals::install()` line in `main()`.

Design, in order of what the handler does:

1. **SIGINT and SIGTERM are clean stops.** SIGTERM is included because a supervisor stopping the process is equally a normal stop. The set is one `pub const CLEAN_STOP: [i32; 2] = [2, 15]` with `is_clean_stop(sig)` as the pure decision, so the policy is testable without raising a signal.
2. **Restore the terminal first.** A live frame parks the cursor on a last line drawn *without* a trailing newline and can leave SGR open, so the restore is `\r\x1b[0m\n`: rewind to column 0, reset attributes, end the parked line. I checked what the watch loops actually do (`lib.rs::redraw_frame`, plus the ocuse/arkuse/oduse/quse equivalents) and **no frame hides the cursor and none uses the alternate screen** — there is no `\x1b[?25l` or `1049` anywhere in `cmduse/src` — so the restore deliberately does not emit `\x1b[?25h`. Emitting a show-cursor for a cursor never hidden would be a lie about state, and a unit test asserts it stays absent.
3. **`_exit(0)` immediately, after resetting the signal to `SIG_DFL`.** The handler does not set a flag for the loop to poll: that would leave a second Ctrl-C with nothing to act on while the loop finished its frame. Resetting first means a second Ctrl-C takes the default action and kills the process outright, which is requirement 5. Only async-signal-safe calls are used — `signal(2)`, `write(2)`, `_exit(2)`.
4. **Nothing on stderr and no error line**, because the handler prints nothing at all: the only bytes it writes are the restore sequence to stdout.
5. **Real failures are untouched.** The handler is not on any error path — an argument error still calls `std::process::exit(2)` (or `exit(1)` for a runtime error) and never raises a signal, so exit codes for genuine failures are unchanged. The integration test pins this.

## Dependency decision

**No new dependency.** `ctrlc` would have added a crate plus a handler thread to perform two libc calls, so the three C functions are declared in a small private `mod sys` (`signal`, `write`, `_exit`) and linked by name. The signal numbers are literals `2` and `15`, which are SIGINT/SIGTERM on every unix (Linux, macOS, the BSDs). Non-unix builds get a no-op `install()` via `#[cfg(not(unix))]`, so the crate still compiles where those constants do not apply. `cmduse/Cargo.toml` and `Cargo.lock` are **not** modified.

One trap worth recording: a naïve `extern "C" { fn write(fd: i32, buf: *const u8, …) }` triggers `suspicious_runtime_symbol_definitions` (the real symbol takes `*const c_void`). The declarations use `#[link_name]` under different Rust names and cast the buffer pointer, which satisfies the lint honestly instead of silencing it.

## Tests

**Unit** (`cmduse/src/signals.rs::tests`, 3 tests):
- `ctrl_c_and_sigterm_are_clean_stops` — 2 and 15 accepted;
- `other_signals_are_not_treated_as_a_successful_stop` — SIGHUP/SIGQUIT/SIGKILL/SIGSEGV rejected, so none can exit 0;
- `the_restore_rewinds_resets_and_ends_the_line` — the restore sequence's exact bytes, including that it does **not** claim to show a cursor it never hid.

**Integration** (`cmduse/tests/signals.rs`, 7 tests) — spawns the binary `cargo` built for the test target through `CARGO_BIN_EXE_<name>`, so no installed copy is needed and nothing is gated on the machine having one. Six cases cover the five readers: `cmduse` on SIGINT **and** SIGTERM, then `ocuse`/`arkuse`/`oduse`/`quse` on SIGINT. Each asserts exit code `0` and empty stderr.

The long-lived mode is `mcp`, not a watch loop: it needs no terminal, no store and no credentials, it blocks on stdin so it stays alive exactly as a watch loop does, and it answers a request only after `install()` has run. That makes the reply a **readiness handshake** instead of a sleep. This mattered: my first version slept 400 ms after spawn and three binaries (ocuse/arkuse/oduse) failed with the *signal's own* exit code — `unix_wait_status(2)`/`(15)` — because the kill landed before the handler was installed, and oduse/ocuse additionally exit 1 at startup with no store, so `--json -i 60` was not a live process at all. Reading the MCP answer removed both races.

Seventh test: `a_real_failure_still_exits_non_zero` — an unknown flag must not exit 0.

**Result:** all 7 integration tests pass. Run with:

```
cargo test -p cmd-usage --test signals
```

## Gate

```
cargo test                       # 565 lib + 41 core + 6 + 7 integration, 0 failed
cargo fmt --all -- --check       # clean
cargo clippy --all-targets -- -D warnings   # clean
```

## Files touched

- `cmduse/src/signals.rs` (new)
- `cmduse/src/lib.rs` — `pub mod signals;` + `signals::install()` at the top of `run()`
- `cmduse/src/bin/{ocuse,ocusedev,arkuse,arkusedev,oduse,odusedev,quse,qusedev}.rs` — one install line each
- `cmduse/tests/signals.rs` (new)

Not touched: `cmduse/src/{quse,oduse,ocuse,arkuse}/` internals, `opencode-plugin/`, `cmduse/Cargo.toml`, `Cargo.lock`. Nothing committed, pushed, tagged or published.

One note for whoever lands this: `cmduse/src/cli.rs`, `config.rs`, `report_render.rs`, `Cargo.toml` and the README/man page show as modified in `git status` but that is the qwen lane's work, not mine.
