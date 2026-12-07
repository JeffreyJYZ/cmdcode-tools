# Lane report: oduse dashboard pass

Status: landed in the working tree, two passes. Latest gate: `cargo test -p cmd-usage` exit 0 (610 passed, 0 failed), `cargo fmt --all -- --check` exit 0, `cargo clippy -p cmd-usage --all-targets -- -D warnings` clean.

## What changed

Owned path only: `cmduse/src/oduse/render/`.

- `dash.rs` (184 lines): the frame assembly. It was 332 lines, over the repo's 200-line cap, so it is now split by responsibility:
- `dash_rows.rs` (185): the window rows and the one period view (`month_row`, `short_row`, `period_view`, `month_is_server`, countdown/share helpers).
- `dash_notes.rs` (122): the footnotes and the source words.
- `dash_tests.rs` (186): frame-level invariants (money stated once, one footnote line, wallet line).
- `dash_words_tests.rs` (74): source-word invariants, including the JSON cross-check.
- `dash_period_tests.rs` (59): the period invariant (header and headline reset name one cut).
- `render/mod.rs`: registers the new modules.

Nothing outside the owned path changed. `json.rs` and `status.rs` (the machine emitters) are untouched.

## The five fixes

### 1. Headline word versus footer word

The frame was true but ambiguous: the month headline is this store's cut (`local`), while `windows: vela` described only the 5-hour and weekly cells. Each word now names its own figure:

- The footnote is scoped to the windows it covers whenever the month headline is not from the same route: `windows: vela (5h/wk)`. When the account also supplies the month, no scope is printed, since every row is the same route.
- The headline keeps the month row's own source: `local` for the store's cut, `server` for the account's month block.

`every_source_word_names_the_figure_it_sits_with` renders the frame and parses the headline word and the footnote word, then asserts both against the JSON `meterSource` and against each other: when the two words name different route families, the footnote must carry a scope. `a_held_reading_keeps_its_route_and_says_it_is_stale` pins `vela stale` while `meterSource` stays `vela`.

One vocabulary note: the display word for a local figure is `local estimate` (`Source::label()`), while the JSON value stays `local` (`Source::as_str()`), because `--json` is byte-identical. `a_local_reading_is_the_estimate_word_while_json_keeps_its_shipped_id` pins the pair so neither can drift alone.

### 2. The three `$12.10`s

- Headline: kept, it is the month meter.
- Table: kept, it is per-model attribution, a different measurement. When a server month leads the frame, the table is titled `Model spend · local` so it cannot read as the server total.
- Summary: the month total was a restatement of the headline, so it is dropped. The summary keeps the turn count, `11.1K turns`. Only when a server month leads does the store total stay, as a second measurement, labelled: `11.1K turns · $12.10 local`.

`a_restated_figure_is_dropped_and_a_second_measurement_is_labelled` asserts the summary carries no `$` in the store-month case, that `$12.10` appears exactly twice there, and that the server-month case labels both the summary and the table.

### 3. One footnote line

`windows: vela` and `Flash caps` are merged into one line with one source word:

```
windows: vela (5h/wk) · Flash caps
```

The cap class is a suffix of the same line, never its own line. The source word is derived from the same `Source` enum as `meterSource`, with `stale` appended when the snapshot was held. `the_caps_note_rides_the_source_line` asserts there is exactly one line containing `Flash caps`, that it starts with `windows: `, and that it carries `vela` exactly once.

### 4. The wallet line

The daemon is closed on this machine, so the proof runs the real binary against a stub daemon through `OD_DAEMON_URL` (one-shot Bun script, the stub is stopped before it exits; nothing is left running):

```
OpenDesign · Go · billing month · ends 2026-12-16
10.1% of $120.00 used · $12.10 · resets in 24d 10h · local
5h 0% (reset 58m) · wk 0% (reset 6d 23h)
  ━━╱╱╱╱╱╱╱╱╱╱╱╱╱╱╱╱╱╱
11.1K turns

Model spend
MODEL                SPEND
deepseek-v4.1-flash $12.10
windows: vela (5h/wk) · Flash caps
wallet: $12.34 · pro · jyz (daemon)
```

The stub answered `{"balanceUsd":12.34,"source":"vela","profile":"pro","user":"jyz","stale":false}` on `/api/integrations/vela/wallet`. The line is its own dim footnote row. `the_wallet_is_its_own_line_when_it_answered` pins it, and pins that a closed daemon prints nothing (not a zero).

### 5. Widths

`./target/debug/oduse -1 --width 60`:

```
OpenDesign · Go · billing month · ends 2026-12-16
10.1% of $120.00 used · $12.10 · resets in 24d 10h · local
5h 0% (reset 58m) · wk 0% (reset 6d 23h)
  ━━╱╱╱╱╱╱╱╱╱╱╱╱╱╱╱╱╱
11.1K turns

Model spend
MODEL                SPEND
deepseek-v4.1-flash $12.10
windows: vela (5h/wk) · Flash caps
```

`./target/debug/oduse -1 --width 120`:

```
OpenDesign · Go · billing month · ends 2026-12-16
10.1% of $120.00 used · $12.10 · resets in 24d 10h · local
5h 0% (reset 58m) · wk 0% (reset 6d 23h)
  ━━╱╱╱╱╱╱╱╱╱╱╱╱╱╱╱╱╱╱
11.1K turns

Model spend
MODEL                SPEND
deepseek-v4.1-flash $12.10
windows: vela (5h/wk) · Flash caps
```

`script -q /dev/null ./target/debug/oduse -1 --width 80 | cat -v` (TTY path; `^[[36m` is the cyan headline, `^[[32m` the green gauge, `^[[2m` the dim rows. The leading `^D^H^H` is `script`'s own artifact, reproducible with `script -q /dev/null echo hi`, not oduse output):

```
^D^H^H^[[1mOpenDesign^[[0m^[[2m · Go · billing month · ends 2026-12-16^[[0m^M
^[[36m10.1% of $120.00 used · $12.10 · resets in 24d 10h · local^[[0m^M
^[[2m5h 0% (reset 58m) · wk 0% (reset 6d 23h)^[[0m^M
  ^[[32m�M-^TM-^A�M-^TM-^A^[[2m�M-^U��M-^U��M-^U��M-^U��M-^U��M-^U��M-^U��M-^U��M-^U��M-^U��M-^U��M-^U��M-^U��M-^U��M-^U��M-^U��M-^U��M-^U��M-^U�^[[0m^M
11.1K turns^M
^M
^[[1mModel spend^[[0m^M
^[[1mMODEL                SPEND^[[0m^M
deepseek-v4.1-flash $12.10^M
^[[2mwindows: vela (5h/wk) · Flash caps^[[0m^M
```

## Frame, before and after

Before (the frame handed to this lane):

```
OpenDesign · Go · billing month · ends 2026-12-16
10.1% of $120.00 used · $12.10 · resets in 24d 11h · local
5h 0% (reset 1h 44m) · wk 100% (reset 44m)
11.1K turns · $12.10

Model spend
MODEL                SPEND
deepseek-v4.1-flash $12.10
windows: vela
Flash caps
```

After (`./target/debug/oduse -1 --width 80`):

```
OpenDesign · Go · billing month · ends 2026-12-16
10.1% of $120.00 used · $12.10 · resets in 24d 10h · local
5h 0% (reset 59m) · wk 0% (reset 6d 23h)
  ━━╱╱╱╱╱╱╱╱╱╱╱╱╱╱╱╱╱╱
11.1K turns

Model spend
MODEL                SPEND
deepseek-v4.1-flash $12.10
windows: vela (5h/wk) · Flash caps
```

The 5-hour and weekly figures differ from the earlier paste because they are the live account windows and rolled between runs.

## Gate

| check | result |
|---|---|
| `cargo test -p cmd-usage` | exit 0, 609 passed, 0 failed |
| `cargo fmt --all -- --check` | exit 0 |
| `cargo clippy -p cmd-usage --all-targets -- -D warnings` | clean |

`--json` is untouched: the emitters (`render/json.rs`, `render/status.rs`) and every data module are unmodified, and the JSON envelope tests pass in the full run.

## Observations

- The header period and the headline reset used to describe different periods. Fixed in the second pass below.
- One full-suite run hit an unrelated `frame_parity` failure and a doctest rlib race while another session was building in the shared `target/`. Both passed alone and the next full run was green.

## Second pass: one frame, one period

The header took the account's period (`billing month · ends 2026-12-16`) while the headline's reset counted down this store's calendar month (`resets in 24d 10h`), so the frame named two periods and the reset had no visible owner.

Fix, all inside `cmduse/src/oduse/render/`:

- `dash_rows.rs` gained `PeriodView { label, end_ms, server }` and `period_view(report)`, the one resolver of the month figure's period. A started server month yields `billing month`, ended at the window's `resetsAt` (the summary period end only when the window carries no instant). Otherwise it yields the caller's period label and `report.period_end_ms`.
- The header reads that view for both its period word and its `ends` date, and `month_row` reads the same `end_ms` for the headline countdown. They are now one value, not two.
- The source word follows the same field: a server month prints `server` and a store cut prints `local` (`month_is_server` is `period_view(...).server`).
- When an account period exists on a different day than that cut, `dash_notes.rs` states it once in provenance, never in the header or the headline: `account billing month ends 2026-12-16 · month figure: calendar month`.

`the_header_period_and_the_headline_reset_cannot_name_different_periods` (in `dash_period_tests.rs`) parses the header's period word and `ends` date, the headline's `resets in` countdown and the period footnote, and asserts: the header ends at `report.period_end_ms`, the countdown equals that same instant, a differing account period is stated exactly once, and a started server month switches both to `billing month` with no period note.

### Width 80 after the fix

```
OpenDesign · Go · calendar month · ends 2027-01-01
10.1% of $120.00 used · $12.10 · resets in 24d 10h · local
5h 0% (reset 42m) · wk 0% (reset 6d 23h)
  ━━╱╱╱╱╱╱╱╱╱╱╱╱╱╱╱╱╱╱
11.1K turns

Model spend
MODEL                SPEND
deepseek-v4.1-flash $12.10
windows: vela (5h/wk) · Flash caps
account billing month ends 2026-12-16 · month figure: calendar month
```

The header's `ends 2027-01-01` and the headline's `resets in 24d 10h` are the same instant: the countdown is derived from `periodEndAt`, and the test pins that equality. The account's own billing period keeps its home in the provenance line, and the 5-hour and weekly server windows keep their own resets on their own line.

### `--json` period fields, same run

```
  "periodEnd": "2027-01-01",
  "periodEndAt": 1798761600000,
  "periodInferred": false,
  "periodStart": 1796083200000,
  "periodStartAt": 1796083200000,
    "periodEnd": "2026-12-16T13:21:22.000Z",
    "periodStart": "2026-11-16T13:21:22.000Z",
```

The first five are the report cut the frame now names in its header and reset. The two nested ones are `snapshot`, the account's billing period, which the frame now states in the footnote. The JSON is unchanged: it already carried both periods under distinct names, which is exactly why the frame had no business mixing them.

### Gate

| check | result |
|---|---|
| `cargo test -p cmd-usage` | exit 0, 610 passed, 0 failed |
| `cargo fmt --all -- --check` | exit 0 |
| `cargo clippy -p cmd-usage --all-targets -- -D warnings` | clean |

