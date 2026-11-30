# Lane Z — the compact dashboard must keep the 5-hour and weekly windows

Repo `/Users/jyz/dev/cmdcode-tools`. The compact default just shipped (PR #52, in the tree). It removed the
5h/weekly meters along with the noise, and the user's verdict: **"ONLY THIS LESS INFO????? NO 5H WEEKLY????"**

The windows are the reason the tool exists — a monthly figure that says 91% while the 5-hour meter is at 3% is
the whole point. Removing them was over-trimming: they are *information*, not explanation.

## Shape

Keep everything the compact default already does (one authoritative figure, one row per spending model, no
footnotes, `--verbose` byte-identical, aligned columns, no fabricated causes) and **add one windows line**, in
the same compact register:

```
OpenCode Go · Go billing month, ends 2026-12-13
91% of limit used · resets in 13d 4h
5h 3% · wk 1% · each resets with its window
```

Decide the exact layout by what fits at 80 columns; the requirements are:

- **all three windows appear**, labelled so they cannot be confused: the 5-hour, the weekly, the monthly
- **each carries its own reset** where the source gives one (the server does: `rolling.resetsAt`,
  `weekly.resetsAt`, `monthly.resetsAt` are three different instants) — a bare percentage with no reset reads
  as a month figure
- **one line if it fits**, otherwise the minimum number of lines; never a block, never a bar, never a pace
  estimate
- the per-model table keeps `SPEND LIMIT LOCAL` as it is; do **not** add per-model 5h/wk columns — those were
  the noise, and the source publishes only account-level windows
- `--verbose` stays byte-identical (it already has the full treatment)

## Other three binaries

Same rule, per their sources: `cmduse` has 5h/weekly dollar caps in its plan, `arkuse`'s tiers have their own
windows, `oduse` has one 7-day window and no 5-hour. **Show the windows the source actually publishes and say
nothing about the ones it does not** — no "no weekly window for this plan" footnote.

## Tests

- `the_default_dashboard_shows_all_three_windows` (ocuse), and per binary one naming exactly its own windows.
- `each_window_carries_its_own_reset` — the three servers instants round-trip.
- `verbose_is_unchanged` — the golden test already there must still pass.
- `no_window_is_shown_that_the_source_does_not_publish` — oduse prints no 5-hour meter.

## Constraints

- Own `cmduse/src/ocuse/render.rs`, `cmduse/src/{cmduse,arkuse,oduse}/**` render paths, README, man page, and
  the docs path. Nothing else — `window.rs` and the maths are correct now, read them.
- `bun parity` must stay PASS.
- `rg`/`fd` with explicit paths; never `grep`/`find`/`sed`, never `-r` to `rg`.
- Gate, foreground: `cargo test`, `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`,
  `bun parity`.
- Uncommitted. No version bump, tag, publish, `AGENTS.md`, CI watch or PR watch.

Report to `docs/plan/dashboard-ux/lane-z.md`: the rendered default for all four, every test name, and the exact
columns you chose at 80 and 120.

## Lane Z report

### Rendered defaults (plain, fixture data, one windows line under the headline)

`cmduse`:
```text
Command Code · GOAT, ends 2026-09-27
$8.56 of $70.00 monthly credits used (account) · resets in 13d 5h
5h 19.9% (reset now) · wk 8.0% (reset 6d 7h) · mo 12.2% (reset 13d 5h)

MODEL SPEND (local sessions)
deepseek-v4.1-flash $81.22
glm-5.3 $0.36
account $9.25 vs $81.58 from this store's sessions — usage outside this store (another harness or machine)
```

`ocuse`:
```text
OpenCode Go · calendar month, ends 2027-02-15
29% of limit used · resets in 31d 0h
5h 5% (reset 4h 31m) · wk 59% (reset 2d 16h) · mo 29% (reset 31d 0h)

MODEL          SPEND LIMIT LOCAL
glm-5.3-flash $30.00   $60   50%
catalogue: baked seed, limits may be stale
```

`arkuse`:
```text
Volcengine ARK · calendar month, ends 2027-02-19
53% of limit used · resets in 35d 7h
5h 0% · wk 8.5% (reset now) · mo 53% (reset 35d 7h)

MODEL SPEND
deepseek-v4.1-flash 3 AFP
```

`oduse`:
```text
OpenDesign · calendar month, ends 2027-02-01
16.3% of 5-hour credits used · resets in 6h 21m
5h 16.3% (reset 6h 21m) · wk 0.0% · mo 0.0% (reset 16d 16h)

MODEL SPEND
deepseek-v4.1-flash $0.00
```

### Tests

New:
- `ocuse::render::tests::the_default_dashboard_shows_all_three_windows`
- `ocuse::render::tests::each_window_carries_its_own_reset`
- `render_tests::the_default_dashboard_shows_five_hour_weekly_and_monthly_windows` (cmduse)
- `arkuse::render::tests::the_default_dashboard_shows_five_hour_weekly_and_monthly_windows`
- `arkuse::render::tests::the_daily_window_appears_only_when_the_control_plane_publishes_it`
- `oduse::tests::render::the_default_dashboard_shows_its_published_windows`
- `oduse::tests::render::no_window_is_shown_that_the_source_does_not_publish`

Updated for the extra line/figures:
- `ocuse::render::tests::local_shares_sit_under_a_column_that_names_them` (five `%`: headline, three windows, one local row)
- `render_tests::no_local_rows_print_no_table_and_no_footnote` (three lines: header, headline, windows)

Golden `verbose_renders_yesterday_output_byte_for_byte` passes unchanged in all four binaries.

### Columns at 80 and 120

One windows line at both widths; no wrapping, block, bar or pace text. Cell shape is `label pct (reset T)`, joined with ` · `; a window without a published reset prints no parenthetical (arkuse 5h in the fixture, oduse's local rolling 7d).

- ocuse 68 cols — `5h 5% (reset 4h 31m) · wk 59% (reset 2d 16h) · mo 29% (reset 31d 0h)`
- cmduse 70 cols — `5h 19.9% (reset now) · wk 8.0% (reset 6d 7h) · mo 12.2% (reset 13d 5h)`
- arkuse 51 cols (74 with the published daily cell) — `5h 0% · wk 8.5% (reset now) · mo 53% (reset 35d 7h)`
- oduse 59 cols — `5h 16.3% (reset 6h 21m) · wk 0.0% · mo 0.0% (reset 16d 16h)`

ocuse keeps `MODEL SPEND LIMIT LOCAL`: MODEL left at col 0, SPEND right edge col 19, LIMIT col 25, LOCAL col 31. At 120 the same edges hold; no per-model 5h/wk columns are added. The other three keep the one-line `MODEL SPEND` label with no numeric columns.

### Gates

`cargo test`, `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings` all clean; `bun parity` PASS (4 binaries, 32 flags, 13 allowed differences). Uncommitted.
