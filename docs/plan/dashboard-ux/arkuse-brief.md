# Brief — arkuse prints two `0.0%` windows it cannot measure

Repo `~/dev/cmdcode-tools`, branch `main`, uncommitted dashboard wave in the tree. Do not commit, push, tag or publish. Do not run `git add`.

## What is on screen

```
$ arkusedev -1
Volcengine ARK · calendar month, ends 2027-01-01
0 AFP this month (local estimate)
5h 0.0% · wk 0.0% (local estimate)

usage API: no agent-plan arkcli profile
```

There is no `arkcli` profile on this machine, so nothing measured the plan. The tool already knows this — it prints `usage API: no agent-plan arkcli profile` — and then renders two windows at `0.0%` anyway.

`0.0%` is a measurement. It says "this window is empty". The truth is "no source answered", and the real plan usage on this account happens on other machines that this local store never saw. Rendering `0.0%` for both windows is the same class of defect as an invented cap: a number nobody measured, printed where a measurement belongs.

It also contradicts the line above it — `0 AFP this month` with an explicit `(local estimate)`, next to two windows that carry no such qualifier per-window and read as facts.

## The rule

Already written in this repo: **every window the source publishes is shown with its own reset; a window with no source reading prints nothing, never `0%`.** `ocuse`, `cmduse` and `oduse` were all fixed against it this wave.

## What to change

In `cmduse/src/arkuse/render.rs` (the derived-window path) and its tests:

1. When the windows come from the **tier split with no `arkcli` reading** and the local store has **no turns**, do not render percentages. Render the windows as unmeasured — one short form, e.g. `5h — · wk —` with the existing reason, or omit the line and keep the single `no meter` reason. Pick whichever reads cleanest against the rest of the compact frame and state the choice in your report.
2. When the local store **does** have turns, the derived percentages stay — but they must carry the per-window qualifier, exactly as `oduse` does (`(local estimate)`), so the number is never mistaken for the plan's own meter.
3. When `arkcli` answers, nothing changes: those are real server readings and keep no estimate qualifier.
4. `--json` must distinguish the three states: server reading, local-derived, no reading at all. A consumer must never see a `0` it cannot tell from a real zero.
5. Delete any wording that asserts a measurement we did not take (`0 AFP this month (local estimate)` is fine for the store total; a `0.0%` window is not).

## Tests

- no profile + empty store → no percentage rendered, and the reason appears once;
- no profile + turns in the store → percentage rendered with the local-estimate qualifier;
- a server reading → percentage with no qualifier;
- `--json` distinguishes all three;
- `--verbose` stays byte-identical where the verbose path is unchanged (check what it prints today and pin it).

## Proof

Paste before and after for `./target/debug/arkusedev -1` and `./target/debug/arkusedev --json`, plus the gate lines (`cargo test -p cmd-usage --lib arkuse`, fmt, clippy). This machine has no arkcli profile, so the after-shot is the real no-reading state — that is the case being fixed.

## House rules

- `rg`, never `grep`/`find`. `fd`, never `find`. Explicit paths only; never scan from `~`, `/` or the repo root.
- Every build/test in the foreground, waited for inside the same call.
- DO NOT WASTE TURNS: batch independent calls, chain dependent steps, never yield between them.
- Never background a command you must read. Never watch CI.
- Work only in `cmduse/src/arkuse/`. Another lane owns `cmduse/src/oduse/tests/` and another owns `cmduse/src/ocuse/` — do not edit either, and gate with `cargo test -p cmd-usage --lib arkuse` rather than a full run while they work.
- Never run `git add`, `git commit`, `git push`, `git tag`, or any publish command.

## Deliverable

Write your report to `docs/plan/dashboard-ux/lane-arkuse-report.md`. Reply with a short summary and the new `-1` output.
