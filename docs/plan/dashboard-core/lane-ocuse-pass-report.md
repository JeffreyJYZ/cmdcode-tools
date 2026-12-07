# Lane report: ocuse dashboard pass

Status: done in the working tree. Only `cmduse/src/ocuse/render.rs` was edited.

## Files

- `cmduse/src/ocuse/render.rs`: `frame_of` (summary), `meter_row`, and tests
  (`the_frame_table_header_aligns_with_its_rows_at_every_width` added,
  `a_rolled_window_prints_the_served_zero` and
  `a_missing_reset_prints_no_countdown` updated).
- Not touched: `cmduse/src/frame/` (shared frame, another lane),
  `cmduse/src/ocuse/cli.rs`, `cmduse/src/lib.rs`, the other four binaries.

## The four issues

### 1. `$91.35` printed twice

The headline window is the month, and the frame prints its money segment
(`$91.35`) as part of the headline. The summary line repeated
`money(report.month.cost)`, the same number from the same field.

The summary now yields, because the headline is the frame's own first slot
and cannot drop its money segment without changing the shared layout:

```
118.7K requests · 539.7M in / 62.1M out tokens
```

Requests and tokens stay: they are the aggregate facts only this line
carries. The per-model SPEND cells in the table are components of the
period total, not a restatement of it. The reconciliation footnote still
quotes the console percentage against the store's, which is the one place
two figures must sit side by side to be compared.

### 2. Table alignment

Measured on the live frame, the table already satisfies the contract: the
name column is left-aligned, every numeric column is right-aligned, and
each header label ends on the same column as its cells, at widths 80 and
60. No production change was needed, so this pass adds the regression test
that pins it on the frame path (`render_dashboard` at 80 and 60, comparing
the right edge of every header cell with the right edge of the matching
cell in each model row). The earlier header/cell mismatch is not
reproducible in this tree.

### 3. `no usage yet` beside `5H $0.00`

The row said a window was empty in words while the table said the same in
money. A percent the server served is a measurement, zero included, so the
row now prints the verbatim `0%`:

```
5h 0% (reset 2h 14m) · wk 0% (reset 6d 10h)
```

This supersedes the earlier decision to print `no usage yet` for a rolled
window. That decision was made when `0%` sat beside a countdown that could
have been fabricated; the countdown is only printed from a real served
instant now, and the table in the same frame prints `$0.00`, so the word
version read as the two surfaces disagreeing.

The distinction is not lost: `--json` still reports
`state: "no-usage"` (rolled, nothing used) versus `state: "unknown"`.
A zero with no reset instant is the one unmeasured case, and it prints
`no reading` instead of a claimed `0%`.

### 4. Width verification

The frame at each width (live run, plain):

`--width 60`:

```
OpenCode Go · Go billing month · ends 2026-12-13
99% of the limit used · $91.35 · resets in 5d 20h · server
5h 0% (reset 2h 14m) · wk 0% (reset 6d 10h)
  ━━━━━━━━━━━━━━━━━━━
118.7K requests · 539.7M in / 62.1M out tokens

Models
MODEL               LIMIT  SPEND  USE    5H    WK   REQ
deepseek-v4.1-flash  $100 $87.15  87% $0.00 $0.00 42.1K
hy4-flash            $100  $3.74   4% $0.00 $0.00  3.4K
glm-5.3              $200  $0.36 0.2% $0.00 $0.00     1
glm-5.3-flash         $60  $0.10 0.2% $0.00 $0.00     7
console 99% vs 87.2% from this store's spend — usage outside
this store, or a limit change not sampled here
windows: the account meters
```

`--width 80`:

```
OpenCode Go · Go billing month · ends 2026-12-13
99% of the limit used · $91.35 · resets in 5d 20h · server
5h 0% (reset 2h 14m) · wk 0% (reset 6d 10h)
  ━━━━━━━━━━━━━━━━━━━━
118.7K requests · 539.7M in / 62.1M out tokens

Models
MODEL               LIMIT  SPEND  USE    5H    WK   REQ
deepseek-v4.1-flash  $100 $87.15  87% $0.00 $0.00 42.1K
hy4-flash            $100  $3.74   4% $0.00 $0.00  3.4K
glm-5.3              $200  $0.36 0.2% $0.00 $0.00     1
glm-5.3-flash         $60  $0.10 0.2% $0.00 $0.00     7
console 99% vs 87.2% from this store's spend — usage outside this store, or a
limit change not sampled here
windows: the account meters
```

`--width 120`:

```
OpenCode Go · Go billing month · ends 2026-12-13
99% of the limit used · $91.35 · resets in 5d 20h · server
5h 0% (reset 2h 14m) · wk 0% (reset 6d 10h)
  ━━━━━━━━━━━━━━━━━━━━
118.7K requests · 539.7M in / 62.1M out tokens

Models
MODEL               LIMIT  SPEND  USE    5H    WK   REQ
deepseek-v4.1-flash  $100 $87.15  87% $0.00 $0.00 42.1K
hy4-flash            $100  $3.74   4% $0.00 $0.00  3.4K
glm-5.3              $200  $0.36 0.2% $0.00 $0.00     1
glm-5.3-flash         $60  $0.10 0.2% $0.00 $0.00     7
console 99% vs 87.2% from this store's spend — usage outside this store, or a limit change not sampled here
windows: the account meters
```

TTY path, `script -q /dev/null target/debug/ocuse -1 --width 80`, with ESC
written as `^[` and the gauge glyphs kept as text (`^M` is the pty's carriage
return; the leading tty size-query bytes are omitted):

```
^[[1mOpenCode Go^[[0m^[[2m · Go billing month · ends 2026-12-13^[[0m^M
^[[36m99% of the limit used · $91.35 · resets in 5d 20h · server^[[0m^M
^[[2m5h 0% (reset 2h 14m) · wk 0% (reset 6d 10h)^[[0m^M
  ^[[31m━━━━━━━━━━━━━━━━━━━━^[[2m^[[0m^M
118.7K requests · 539.7M in / 62.1M out tokens^M
^M
^[[1mModels^[[0m^M
^[[1mMODEL               LIMIT  SPEND  USE    5H    WK   REQ^[[0m^M
deepseek-v4.1-flash  $100 $87.15  87% $0.00 $0.00 42.1K^M
hy4-flash            $100  $3.74   4% $0.00 $0.00  3.4K^M
glm-5.3              $200  $0.36 0.2% $0.00 $0.00     1^M
glm-5.3-flash         $60  $0.10 0.2% $0.00 $0.00     7^M
^[[2mconsole 99% vs 87.2% from this store's spend — usage outside this store, or a^[[0m^M
^[[2mlimit change not sampled here^[[0m^M
^[[2mwindows: the account meters^[[0m^M
```

Note on width 60: an earlier capture in this pass was re-wrapped by the
one-shot wrapper, which budgeted UTF-8 bytes and split `6d 11h` across two
lines. The shared `wrap_line` in `cmduse/src/lib.rs` was moved from a byte
budget to display columns by another lane while this pass ran, so the frame
now survives the outer wrap intact. That change is in `lib.rs`, not in this
lane's file.

## Machine surface (`--json`)

`render_json` was not touched; the diff only changes `frame_of`,
`meter_row` and tests. A live run:

```
$ target/debug/ocuse -1 --json | (parse)
valid json, summary: {"cost":91.34597121800026,"requests":118718,"tokens":26968110772}
account.monthly.percent: 99   rolling.state: no-usage
```

## Gate (foreground)

This lane's module:

```
$ cargo test -p cmd-usage --lib ocuse::render::tests
running 61 tests
test result: ok. 61 passed; 0 failed; 0 ignored; 0 measured; 547 filtered out; finished in 0.10s
```

Full crate, run twice:

```
$ cargo test -p cmd-usage
test result: FAILED. 607 passed; 1 failed  (first run)
  quse::status::tests::exit_two_is_not_logged_in_even_as_a_reason
test result: FAILED. 606 passed; 2 failed  (second run)
  quse::status::tests::exit_two_is_not_logged_in_even_as_a_reason
  oduse::tests::workspace::the_resolved_id_reaches_the_snapshot_and_the_json
```

Both failures are outside this lane and both pass alone, each with
`608 filtered out` and `1 passed` on a scoped run. The quse one is the
known flake the previous ocuse lane also recorded; oduse is being rewritten
by another lane in this shared tree right now. No ocuse test failed.

Formatting, the owned file:

```
$ rustfmt --check --edition 2021 cmduse/src/ocuse/render.rs
(exit 0, no output)
```

`cargo fmt --all -- --check` reports diffs only in other lanes' in-flight
files (`cmduse/src/main_tests.rs`, `cmduse/src/oduse/render/dash_tests.rs`)
and none in `cmduse/src/ocuse/render.rs`.

Clippy:

```
$ cargo clippy -p cmd-usage --all-targets -- -D warnings
    Checking cmd-usage v0.9.1 (/Users/jyz/dev/cmdcode-tools/cmduse)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 5.92s
```

Nothing was staged, committed, pushed, tagged or published.
