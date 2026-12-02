# Brief — the `5h 0% (reset 5h 0m)` window on ocuse

Repo `~/dev/cmdcode-tools`, branch `main`, uncommitted dashboard wave in the tree. Do not commit, push, tag or publish. Do not run `git add`. Work only inside `cmduse/src/ocuse/` — another lane owns `cmduse/src/oduse/tests/`, and `cmduse/src/arkuse/` is off limits.

## What is on screen

```
$ ocusedev -1
OpenCode Go · Go billing month, ends 2026-12-13
98% of limit used · resets in 10d 23h
5h 0% (reset 5h 0m) · wk 20% (reset 4d 14h)
```

`wk` reads sensibly. `5h 0% (reset 5h 0m)` does not: a reset that is exactly the full window length away means the window has just rolled over and has had no usage since — *or* it means the reset instant was missing and something formatted a zero duration into `5h 0m`. Those are different facts and the line prints them identically.

`5h 0m` is also self-contradictory with `0%` used: if the window just started, "resets in 5h 0m" is right but the number is uninformative; if the instant is absent, the number is invented.

## What to determine

Trace where the 5h window's `remaining` / `resetsAt` come from in `cmduse/src/ocuse/window.rs` (and whatever builds the frame in `render.rs`). Determine which of these is true, with evidence — quote the code path and, if a real `opencode.db` is readable, the turn timestamps that prove it:

1. **Real rollover.** The 5h block genuinely started at the last roll and has zero spend in it. Then the render is honest but useless: it should read as a window with no usage yet (`not started`, or the block's start time), never `reset 5h 0m` which looks like a countdown to a reset that just happened.
2. **Missing instant formatted as zero.** Some `unwrap_or_default()` / `unwrap_or(0)` on the reset instant becomes "0 seconds from now", and `duration(0)` plus a fixed window length prints `5h 0m`. Then it is the invented-value defect and must be fixed at the source, not the formatter.
3. **Neither** — the reset is computed as `windowStart + 5h` where `windowStart` is *now* because the block boundaries are rounded to the query instant. That manufactures a reset exactly one window away on every run, which is the same invented value wearing a computation.

## The rule to enforce

The repo rule is: every window the source publishes is shown with its own reset; **a window with no source reading prints nothing, never `0%`**, and a value that was never measured is never rendered as a measurement.

So the fix depends on the finding:
- real rollover → say the window has started and has no usage yet (keep it visible, since it is real information);
- missing or manufactured instant → do not print the percentage, or print the window without a reset countdown;
- never print `reset 0m`, `reset 5h 0m`-from-a-zero, or any countdown derived from a fabricated instant.

Floor the display the way the rest of the tree does: a countdown under a minute reads `now` only when the instant is real and one minute away or less — never as the default for a missing value.

## Tests

- A window with a real zero-spend block renders as not-started / no-usage, and the frame and `--json` agree.
- A missing reset instant renders no countdown rather than `0m`.
- A `--json` consumer can tell "window rolled, nothing used" from "no instant available" — a distinct field or value, not a shared `0`.
- `--verbose` output stays byte-identical.

## Proof

Run `./target/debug/ocusedev -1` and its `--json` before and after, and paste both. Run it twice at least a minute apart if the block is close to rolling, so the before/after is not the same second.

## House rules

- `rg`, never `grep`/`find`. `fd`, never `find`. Explicit paths only; never scan from `~`, `/` or the repo root.
- Every build/test in the foreground, waited for inside the same call.
- DO NOT WASTE TURNS: batch independent calls, chain dependent steps, never yield between them.
- Never background a command you must read. Never watch CI.
- Never run `git add`, `git commit`, `git push`, `git tag`, or any publish command.

## Deliverable

Write your report to `docs/plan/dashboard-ux/lane-ocuse5h-report.md`: which of the three it was, the code path that proves it, the fix, the before/after output, and the gate lines (`cargo test -p cmd-usage --lib`, fmt, clippy). Reply with a short summary naming the finding.
