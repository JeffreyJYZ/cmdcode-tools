# Lane AB — `oduse` compact default must show its 5-hour, weekly and monthly windows

Repo `/Users/jyz/dev/cmdcode-tools`, package `cmduse/`, module `cmduse/src/oduse/**`. Uncommitted work from
the dashboard wave is in the tree; build on it.

## The defect

The compact default for `oduse` prints **no windows line**, while `oduse --verbose` prints all three:

```
DESIGN Go $220.00/month · $55.00/week · $18.00/5h · 10 concurrent (per model: Flash $120.00/mo; Eco $220.00/mo)
  windows: local estimate — no session cookie
  5-hour   $2.52 · 25.2% of $10.00 (Flash caps; Eco would be $18.00) · rolling 5h
  Weekly   $6.28 · 20.9% of $30.00 (Flash caps; Eco would be $55.00) · rolling 7d
  Monthly  $6.28 · 5.2% of $120.00 (Flash caps; Eco would be $220.00) · ends 2027-01-01
```

The windows were dropped because the block is a **local estimate** — `oduse` has no per-window usage API and
the wallet daemon is not running. That reasoning is wrong: the spend is real (priced from `core/od.json` rates
against the app's own token counts) and the caps are published. "No server meter" is not "no measurement", and
a local estimate is exactly what the `LOCAL` column already declares.

## Fix

0. **Correction to this brief (2026-12-02):** OpenDesign **does** publish the
   window caps — `oduse plans` prints monthly and weekly for every plan, and a
   5-hour cap on **Go alone**:
   ```
   PLAN    MONTHLY   WEEKLY   5-HOUR
   Go      $220.00   $55.00   $18.00
   Plus    $310.00   $74.00        —
   Pro     $480.00   $90.00        —
   Max     $900.00  $150.00        —
   ```
   What is missing is a *usage endpoint* for those windows, never the caps. So
   the compact default is per plan: **Go → 5h, wk, mo**; **Plus/Pro/Max → wk,
   mo only**, with no 5-hour cell at all (not a `—`, not a footnote).

1. **Bring the windows back into the compact default**, in the same one-line register the other binaries
   use, and mark the line as a local estimate **once** (not once per window):

   ```
   OpenDesign · calendar month, ends 2027-01-01
   5.2% of month used · 5h 25.2% · wk 20.9% · monthly 5.2% (local estimate)
   ```

   The exact layout is yours to choose at 80 and 120 columns; the requirements are: every window the plan
   publishes appears, each with its own percentage, and the line says `local estimate` once.

2. **Per-model-class caps**: this plan's caps depend on the model class (`Flash` 10/30/120 vs Eco 18/55/220).
   The default line must use the class that matches the models actually used; `--verbose` keeps the full
   "Eco would be $18.00" comparison.

3. **Never invent a reset.** These windows roll from the observation window, not from a server instant, so a
   `(reset …)` only appears when a real instant exists. `--verbose` already says `rolling 5h` / `rolling 7d` —
   reuse that vocabulary.

4. **`--verbose` stays byte-identical.**

## Tests

- `the_compact_default_shows_every_published_window` (oduse: 5h, wk, mo on Go;
  wk + mo and no 5h on Plus/Pro/Max)
- `a_local_estimate_is_declared_once_per_line`
- `the_window_line_uses_the_cap_class_of_the_models_used`
- `no_reset_is_invented_for_a_rolling_window`
- `verbose_is_unchanged`

## Constraints

- Own `cmduse/src/oduse/render/**`, its tests, `cmduse/README.md`, `cmduse/cmduse.1`, and
  `docs/plan/dashboard-ux/lane-ab.md`. Nothing in `ocuse/**`, `arkuse/**`, `cmduse/**` (the CommandCode half)
  or `core/**`.
- `bun parity` stays PASS. `rg`/`fd` with explicit paths; never `grep`/`find`/`sed`, never `-r` to `rg`.
- Gate, foreground: `cargo test`, `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`,
  `bun parity`.
- Uncommitted. No version bump, tag, publish, `AGENTS.md`, CI watch or PR watch — report and return.

Report with the live `oduse -1` and `oduse -1 --verbose` output pasted verbatim.
