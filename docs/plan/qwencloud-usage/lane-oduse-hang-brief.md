# Brief K — `oduse --no-wallet -1` hangs; it used to answer in about a second

`oduse` is one of the five readers in this repo and it has regressed: a plain one-shot invocation no longer returns. This is a real defect, not test noise — a plugin test that spawns it now times out at 30 s even on an idle machine.

## Evidence

```
$ ./target/debug/odusedev --no-wallet -1
(timed out at 60s, no output at all — not even the header line)
```

The plugin's own spawn test fails the same way, alone:

```
(fail) real spawn: produced argv cannot start the watch loop > real oduse --no-wallet exits (not the watch loop) [30003.91ms]
0 pass, 1 fail
```

Earlier the same command answered in 0.4–4 s, so something added since then blocks before the first frame.

## Where to look

`cmduse/src/oduse/` is yours: `window/`, `meter_resolve.rs`, `vela_run.rs`, `vela_fetch.rs`, `status.rs`, `cli/`. The suspects, in the order I would check them:

1. **A child process with no timeout, or a timeout that is not enforced.** `vela` is the meter source; if the spawn waits on stdout to EOF and the child keeps a pipe open, the read never returns.
2. **`--no-wallet` no longer skipping the work it should** — check what the flag actually gates now.
3. **A store read that blocks on a lock** — the app's SQLite is WAL and often locked for a writer.
4. **A resolve path that retries in a loop** — e.g. a timeout retried without bound.

Do not guess: reproduce, then instrument. `time` the command, and if it needs a stack, `sample <pid> 2` is available on macOS.

## Requirements

- One-shot (`-1`, and `--json`) must always return. Bound every child process and every file/database operation.
- A slow or absent `vela` must degrade to the labelled local estimate **within the frame's own budget**, never hang; the watch loop's interval is the ceiling.
- `--no-wallet` must genuinely skip the wallet routes, and say so if that is not what it does today.
- Keep the honesty rules already in place: server percentage is the meter, local is attribution, `vela stale` on a held reading, no `0%` for an absent window.
- Add a regression test that fails if the one-shot path can exceed its budget (a fake slow child is enough — no network, no real binary).

## Rules

- `rg`, never `grep`/`find`; `fd`, never `find`; explicit paths.
- Foreground only; never watch CI; never commit, push, tag or publish.
- Another lane is adding signal handling across all five binaries and may touch `cmduse/Cargo.toml`, `cmduse/src/lib.rs` and `cmduse/src/bin/*` — do not edit those.
- Gate: `cargo test -p cmd-usage oduse`, `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, and paste `time ./target/debug/odusedev --no-wallet -1 | head -4`.

## Report

`docs/plan/qwencloud-usage/lane-oduse-hang-report.md`; reply with the root cause, the fix, and the measured before/after timing.