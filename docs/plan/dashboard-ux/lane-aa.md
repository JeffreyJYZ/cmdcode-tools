# Lane AA — the windows line has to be honest and must not repeat the headline

Repo `/Users/jyz/dev/cmdcode-tools`. The compact dashboard plus windows line is in the tree (PR #52 + the
uncommitted windows work). Real output, just measured:

```
=== ocusedev
91% of limit used · resets in 13d 4h
5h 13% (reset 1h 22m) · wk 5% (reset 6d 19h) · mo 91% (reset 13d 4h)     <- mo duplicates the headline

=== arkusedev
35,803 AFP this month (local estimate)                                   <- windows line absent entirely
usage API: no agent-plan arkcli profile

=== odusedev
$12.68 credits this month (local estimate)
5h 0% · wk 0% · mo 10.6% (reset 19h 18h)                                 <- 5h/wk invented, no resets on two of three
```

## Fix 1 — the month appears twice

`91% of limit used · resets in 13d 4h` followed by `mo 91% (reset 13d 4h)` is the same figure, the same reset,
twice — exactly the duplication this change exists to remove. Pick one home:

- **preferred:** the headline is the month window (it is the period the dashboard is about); the windows line
  carries only the shorter windows (`5h … · wk …`), renamed `windows` in the header if that reads better.
- The month keeps exactly one rendering, either form, with its reset.

## Fix 2 — `oduse` fabricates two meters

OpenDesign publishes a 7-day window and no per-window usage API; its 5h/7d cuts are local, and this run has no
spend in either. Printing `5h 0% · wk 0%` with no reset is a meter that looks measured and is not.

- **A window with no source reading prints nothing.** Not `0%`, not `—`.
- If a window is a local estimate, it says so once (**one** marker for the line, not a word per window), the same
  way the headline already says `(local estimate)`.
- A window with no reset instant prints without a reset rather than inventing one; only the server-supplied
  instants appear as `(reset …)`.

## Fix 3 — `arkuse` prints no windows, and the report claimed one

The lane's report quotes `arkuse: 5h 0% · wk 8.5% (reset now) · mo 53% (reset 35d 7h)` — from a fixture. The
live binary prints none because there is no `arkcli` profile on this machine, so it has no meters at all.
Decide and state: with no profile, is the honest output "no windows line" (keep it) or a single dim line naming
the missing profile (the existing `usage API: …` line already does that)? Do not add a second apology line.
**Then quote the live run, not the fixture**, and correct the report.

## Tests

- `the_month_is_rendered_once_with_its_reset`
- `a_window_without_a_reading_prints_nothing` (oduse with empty 5h/wk)
- `a_local_window_says_it_is_local_once`
- `arkuse_prints_no_windows_without_a_profile`
- the four verbose goldens must still pass byte-for-byte.

## Constraints

- Own the same files as the windows work: `cmduse/src/render.rs`, `render_tests.rs`, `ocuse/render.rs`,
  `arkuse/render.rs`, `oduse/render/dash.rs`, `oduse/tests/render.rs`, README, man page, your docs path.
- Do **not** restore bars, pace lines, `$X by now`, `TOP 3 MODELS`, or any footnote — those stay gone; only the
  meters come back, and only honest ones.
- `bun parity` stays PASS. `rg`/`fd` with explicit paths; never `grep`/`find`/`sed`, never `-r` to `rg`.
- Gate, foreground: `cargo test`, `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`,
  `bun parity`. Uncommitted, no CI or PR watch.

## Report

All three fixes are in. The month owns the headline with its reset on all four binaries; the line below carries only the shorter windows. `oduse` prints a short window only when the source gave a reading, gives the whole line one `(local estimate)` marker, and attaches a reset only when the source supplied one. `arkuse` with no profile keeps no windows line: the existing dim `usage API: no agent-plan arkcli profile` line already names the missing profile, so a second apology would repeat it. The earlier `5h 0% · wk 8.5% (reset now) · mo 53% (reset 35d 7h)` quote came from a fixture, not this machine; it is wrong and is corrected by the live render below. `docs/plan/dashboard-ux/lane-z.md` is not in this lane's file list, so it was left untouched.

New tests: `the_month_is_rendered_once_with_its_reset` (cmduse, ocuse, arkuse, oduse), `a_window_without_a_reading_prints_nothing`, `a_local_window_says_it_is_local_once`, `arkuse_prints_no_windows_without_a_profile`. All four verbose goldens still pass byte-for-byte.

Gate, foreground, all green: `cargo test` (425 lib tests plus core/doc tests), `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `bun parity` (PASS, 4 binaries, 32 flags). Changes are uncommitted. No CI or PR watch.

Live renders, `target/debug/<bin> -1`, verbatim:

=== cmdusedev
```
Command Code · GOAT, ends 2026-12-05
$61.52 of $70.00 monthly credits used (account) · resets in 5d 0h
5h 7.6% (reset 2h 48m) · wk 3.8% (reset 4d 7h)
```

=== ocusedev
```
OpenCode Go · Go billing month, ends 2026-12-13
91% of limit used · resets in 13d 4h
5h 13% (reset 1h 11m) · wk 5% (reset 6d 19h)

MODEL                SPEND LIMIT LOCAL
deepseek-v4.1-flash $82.79  $100   83%
glm-5.3              $0.36  $200  0.2%
glm-5.3-flash        $0.10   $60  0.2%
console 91% vs 82.8% from this store's spend — usage outside this store, or a limit change not
sampled here
```

=== arkusedev
```
Volcengine ARK · calendar month, ends 2026-12-01
35,803 AFP this month (local estimate)

MODEL SPEND
deepseek-v4.1-flash 35,803 AFP
usage API: no agent-plan arkcli profile
```

=== odusedev
```
OpenDesign · calendar month, ends 2026-12-01
$12.68 credits this month (local estimate)

MODEL SPEND
deepseek-v4.1-flash $12.62
deepseek-v4.1-flash-eco $0.06
```

Report to `docs/plan/dashboard-ux/lane-aa.md` with the four **live** renders pasted verbatim.
