# Brief — `resetAt: 0` declares a reset that never happened

Repo `~/dev/cmdcode-tools`, branch `main` at `62896fb`, 0.8.9 released. Do not commit, push, tag or publish. Do not run `git add`.

Work only in `core/` and `cmduse/src/api.rs` / `cmduse/src/render.rs` / `cmduse/src/render_tests.rs`. Nothing else is in flight right now, so your edits are yours alone.

## What is on screen, on the installed 0.8.9

```
$ cmduse -1
Command Code · GOAT, ends 2026-12-05
$68.72 of $70.00 monthly credits used (account) · resets in 2d 17h
5h 0.0% (reset now) · wk 24.3% (reset 1d 23h)
```

`--json` shows why:

```json
"fiveHour": {"cap":14,"exceeded":false,"resetAt":0,"used":0},
"weekly":  {"cap":35,"exceeded":false,"resetAt":1796385191420,"used":8.5088135664}
```

`resetAt: 0` is stable across runs (3/3) while weekly carries a real epoch. So the billing API returns **no 5-hour reset instant at all**, and `0` is its sentinel for that absence.

`cmduse/src/render.rs::reset_countdown` then does `(reset_ms? - now_ms).max(0) / 1000` and prints `"now"` when the difference clamps to zero. `Some(0)` is the epoch, so every run prints `reset now` — a reset that never happened, and one that contradicts the `$68.72 of $70.00` headline beside it. `rel_time` in `core/src/lib.rs` has the same shape (`resetting…` for a past instant).

This is the identical defect just fixed in `ocuse`: a window whose reset was never reported must not render as though it just rolled.

## The fix

Normalize at the wire boundary, not in each renderer. `core/src/wire.rs::Window::reset_at` is already `Option<f64>` with `#[serde(default)]`, so a real `null` produces `None` correctly — the problem is only the `0` sentinel. Either:

- a `deserialize_with` on that field that maps `0`, a negative value, or anything that is not a plausible epoch to `None`; or
- a small `normalize()` on `Window`/`WindowLimits` called once after parsing in `cmduse/src/api.rs`, mapping `reset_at == Some(0.0)` (and `<= 0.0`) to `None`.

Prefer whichever keeps the type honest for every consumer — `arkuse`/`ocuse`/`oduse` also read `core::wire`/their own windows, so a sentinel reaching `Some(0.0)` is a trap for all of them. Do not change what the JSON prints for a *real* instant.

Then make the absence legible rather than silently dropped:

- the frame prints the percentage with **no countdown** — `5h 0.0%`, never `(reset now)`;
- `--json` keeps `resetAt: null` (already the `None` shape) so a consumer sees absence rather than zero;
- `reset_countdown` must not invent `"now"` from a sentinel: with `None` it returns `None` (no parenthetical at all). Keep `"now"` for a genuinely sub-minute real instant — that is a true reading.

## Tests

- a window with `resetAt: 0` from the API renders no countdown, and `--json` carries `resetAt: null` (not `0`);
- a window with a real instant still renders its countdown, and still says `now` when genuinely under a minute away;
- a window with `resetAt: null` renders no countdown;
- `rel_time`/`pace_eta` behave for `None` as they do today;
- no path turns a missing instant into a pace ETA or an elapsed share.

## Proof

Paste `./target/debug/cmdusedev -1` and its `--json` `fiveHour` object before/after. The before is the `(reset now)` line above.

Gate: `cargo test -p cmd-usage`, `cargo test -p cmduse-core`, fmt, clippy `-D warnings`.

## House rules

- `rg`, never `grep`/`find`. `fd`, never `find`. Explicit paths only; never scan from `~`, `/` or the repo root.
- Every build/test in the foreground, waited for inside the same call.
- DO NOT WASTE TURNS: batch independent calls, chain dependent steps, never yield between them.
- Never background a command you must read. Never watch CI.
- Never run `git add`, `git commit`, `git push`, `git tag`, or any publish command.

## Deliverable

Write your report to `docs/plan/dashboard-ux/lane-cmduse-reset-report.md`. Reply with a short summary, the before/after output, and which layer you normalized at and why.
