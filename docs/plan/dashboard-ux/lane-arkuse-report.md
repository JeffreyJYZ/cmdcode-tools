# Lane report — arkuse no longer prints `0.0%` for a window it never measured

Brief: `docs/plan/dashboard-ux/arkuse-brief.md`. Scope touched: `cmduse/src/arkuse/render.rs`,
`cmduse/src/arkuse/window.rs`, plus the docs that describe them (`cmduse/README.md`,
`cmduse/cmduse.1`). Nothing committed, nothing staged, no other lane's files touched.

## The defect

`0.0%` is a measurement. With no `arkcli` profile the tool already knew nothing measured the
plan — it printed `usage API: no agent-plan arkcli profile` — and then rendered two windows at
`0.0%`, contradicting the `(local estimate)` qualifier on the line above it.

## What changed

1. **A window with no rows in this store prints no percentage.** The compact derived line prints
   `—` for a window whose cut saw nothing, so the frame reads `5h — · wk —` and the one
   `usage API:` line is the only reason given. Kept as **dashes rather than dropping the line**
   (the brief's two options): the `—` is the same glyph the statusline already uses for
   "unavailable", and keeping the line holds the frame's height steady, so a window count never
   shifts the model block between states.
2. **A derived window with rows keeps its percentage and carries the per-window qualifier.** The
   one `(local estimate)` marker rides the whole line (never per cell), exactly as `oduse` does,
   and only when at least one cell is a real division.
3. **`arkcli` answering is untouched** — the server branch prints its own percentages and resets
   with no estimate qualifier.
4. **`--json` distinguishes all three states.**
   - top-level `meterSource`: `server` | `local` | `none` (the same key name `oduse` uses, so a
     consumer never branches per binary);
   - per window, `basis`: `local` | `none`, with `percent: null` when nothing was measured — a
     consumer can no longer read an unmeasured window as a measured zero;
   - `statusline --json` carries the same `meterSource`.
5. **No wording asserts a measurement we did not take.** The store total keeps
   `0 AFP this month (local estimate)` (allowed by the brief); the U+2014 cells replace the
   invented percentages; `--verbose` is unchanged.

`meter_basis()` lives on `Report` in `window.rs` (a fact about the report, not about rendering),
and both JSON emitters read it, so the human frame and the machine frame cannot disagree.

## Choice inside the brief's option 1

Dashes over omitting the line. Reasons above, in short: `—` is the repo's existing word for
"no reading", and a stable line count keeps the frame from jumping between the two states.

## Proof

Before (`./target/debug/arkusedev -1`):

```
Volcengine ARK · calendar month, ends 2027-01-01
0 AFP this month (local estimate)
5h 0.0% · wk 0.0% (local estimate)

usage API: no agent-plan arkcli profile
```

After:

```
Volcengine ARK · calendar month, ends 2027-01-01
0 AFP this month (local estimate)
5h — · wk —

usage API: no agent-plan arkcli profile
```

Before (`./target/debug/arkusedev --json`, windows only):

```json
"windows":{"fiveHour":{"afp":0.0,"percent":0.0,"quota":10000.0,"requests":0,"resetAt":null},
"monthly":{"afp":0.0,"percent":0.0,"quota":100000.0,"requests":0,"resetAt":1798761600000},
"weekly":{"afp":0.0,"percent":0.0,"quota":35000.0,"requests":0,"resetAt":null}}
```

After:

```json
"meterSource":"none",
"windows":{"fiveHour":{"afp":0.0,"basis":"none","percent":null,"quota":10000.0,"requests":0,"resetAt":null},
"monthly":{"afp":0.0,"basis":"none","percent":null,"quota":100000.0,"requests":0,"resetAt":1798761600000},
"weekly":{"afp":0.0,"basis":"none","percent":null,"quota":35000.0,"requests":0,"resetAt":null}}
```

`./target/debug/arkusedev statusline -p` — `calendar month 0 · 5h 0 · wk 0` (local AFP, unchanged
concept), `statusline --json` gained `"meterSource":"none"`.

This machine has no `arkcli` profile, so the after-shots are the real no-reading state — the case
being fixed.

## Tests

- `an_unmeasured_window_prints_no_percentage` (new) — no profile + empty store: no `%` anywhere,
  no `0.0%`, the windows line is exactly `5h — · wk —`, the reason appears once.
- `windows_are_derived_locally_when_the_profile_is_missing` — no profile + turns: percentages, and
  the line carries `(local estimate)`.
- `server_meters_still_win_when_arkcli_answers` — server reading: percentages with resets and no
  estimate qualifier.
- `json_distinguishes_a_server_reading_a_local_estimate_and_no_reading` (new) — asserts `server` /
  `local` / `none`, `basis`, and `percent: null` in the no-reading case.
- `statusline_json_distinguishes_a_reading_from_no_reading` (new) — same three states on the
  statusline surface.
- `verbose_is_unchanged` — now pins the whole verbose frame byte-for-byte for the no-profile case
  (`GOLDEN_VERBOSE_NO_PROFILE`, captured from the pre-change binary) beside the existing
  `verbose_renders_yesterday_output_byte_for_byte`.

## Gates

```
cargo test -p cmd-usage --lib arkuse
test result: ok. 68 passed; 0 failed; 0 ignored

cargo clippy -p cmd-usage --all-targets -- -D warnings
Finished `dev` profile [unoptimized + debuginfo] target(s)

cargo fmt --all -- --check
clean

bun test test/sidebar-ark.test.ts   (opencode-plugin)
9 pass, 0 fail
```

`cargo fmt` reports three pre-existing diffs in `cmduse/src/ocuse/render.rs` owned by another lane;
`arkuse` files are clean.

## Notes / follow-ups for the coordinator

- The plugin's `ark.ts` already degrades correctly: `localRows` shows AFP alone when a window has
  no numeric `percent`, and `percent: null` now reaches it. No plugin change was needed; the
  sidebar test still passes.
- `cmduse/README.md` and `cmduse/cmduse.1` are updated in the same change (the docs-move-with-code
  rule), including the new `meterSource` / `basis` contract.
