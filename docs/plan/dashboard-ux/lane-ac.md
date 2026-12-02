# Lane AC — `arkuse` with no `arkcli` profile prints no windows at all

Repo `/Users/jyz/dev/cmdcode-tools`, module `cmduse/src/arkuse/**`. Disjoint from the `oduse` lane working in
`cmduse/src/oduse/**` right now — do not touch those files.

## The gap

`arkuse -1` on this machine, where `arkcli` has no agent-plan profile:

```
Volcengine ARK · calendar month, ends 2026-12-01
35,803 AFP this month (local estimate)

MODEL SPEND
deepseek-v4.1-flash 35,803 AFP
usage API: no agent-plan arkcli profile
```

No 5-hour, no weekly. But `arkuse` has **two** sources by design: the plan's own meters through `arkcli`, and
the local store filtered to provider `agent-plan`. When the first is unavailable the second still knows the
spend, and the tier's window split is published in `core/ark.json` (monthly AFP per tier, split 10% / 50% /
35% / 100% for 5h / weekly / monthly / total). So the windows are computable locally and are being suppressed
for the same wrong reason `oduse` suppressed them: no server meter read as no measurement.

## Fix

1. **When `arkcli` answers**, windows come from it exactly as today — real percentages, real resets. No change.
2. **When it does not**, derive the windows from local AFP against the tier's documented split and print them
   marked as an estimate, once per line, in the compact register the other binaries use. Every window the tier
   publishes appears; none is invented.
3. **Say which source produced them** without a second apology line: the existing `usage API: …` line already
   names the missing profile, so the window line needs only `local estimate`.
4. **Never invent a reset.** ARK's windows are anchors (`5h` block, Monday 00:00, subscription anniversary) and
   a locally derived figure has no server instant to show. Print the window name and percentage; leave the
   reset off rather than guessing one.
5. **`--verbose` stays byte-identical**, including its existing `(est.)` labelling.
6. Parity: the default shape must match what `ocuse`, `cmduse` and `oduse` now print — one authoritative figure
   for the period, then one compact windows line, then the model rows.

## Tests

- `windows_are_derived_locally_when_the_profile_is_missing`
- `a_locally_derived_window_is_labelled_an_estimate_once`
- `no_reset_is_invented_for_a_derived_window`
- `server_meters_still_win_when_arkcli_answers`
- `verbose_is_unchanged`

## Constraints

- Own `cmduse/src/arkuse/**` (render, window, cli if a flag is unavoidable), its tests, `cmduse/README.md`,
  `cmduse/cmduse.1`, and `docs/plan/dashboard-ux/lane-ac.md`. **Nothing in `cmduse/src/oduse/**`** — another
  lane is editing it now. Nothing in `core/**`, `ocuse/**` or the CommandCode half.
- `cmduse-core` stays pure; the split maths belongs there only if it is not already.
- `bun parity` stays PASS. `rg`/`fd` with explicit paths; never `grep`/`find`/`sed`, never `-r` to `rg`.
- Gate, foreground: `cargo test`, `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`,
  `bun parity`.
- Uncommitted. No version bump, tag, publish, `AGENTS.md`, CI watch or PR watch — report and return.

Report with the live `arkuse -1` and `arkuse -1 --verbose` pasted verbatim, and the split constants you used.

## Done

Compact default now derives the shorter windows from local AFP when `arkcli` has no profile: one dim line
`5h P% · wk P% (local estimate)`, month stays the headline, no reset printed, `usage API:` the only reason.
Server meters unchanged. `--verbose` untouched (byte-identical golden still passes).

Split constants (`core/ark.json` → `windows`): `fiveHour 0.10`, `daily 0.50`, `weekly 0.35`, `monthly 1.0`.
Quota per window = tier `afp` × share (Medium 100,000 → 10,000 / 50,000 / 35,000 / 100,000).
