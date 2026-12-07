# Lane report: cmduse + quse adapters onto the shared frame

Status: done for this lane. Every test in its files passes, `clippy -D
warnings` is clean, and both binaries draw through `frame::render`. The shared
checkout still has sibling `arkuse`/`oduse` migrations in flight (25 failing
tests, fmt diffs in their files); no failure is in this lane's paths.

## Files

- `cmduse/src/render.rs`: `dashboard_frame` (a `Frame`) drawn by
  `frame::render`; the per-model panel; the source of every window.
- `cmduse/src/render_tests.rs`: the frame's rows, the source word, the cell
  fitting and the panel.
- `cmduse/src/snapshot.rs`: `ModelRow` now carries requests and tokens, and
  the rows are no longer truncated there (the renderer caps and totals them).
  This is the one gather-side edit: the full panel columns cannot reach the
  renderer any other way, and parsing the rendered legacy block would be worse.
- `cmduse/src/quse/render/dash.rs`: one `Frame`, one `render` call.
- `cmduse/src/quse/render/models.rs`: the model block is a `ModelTable`.
- `cmduse/src/quse/render/tests/`: the gauge, the register and the money rules.
- `cmduse/src/frame/table.rs` (earlier round): the table's one-space indent is
  generated there, so the alignment fix has no other home.

## What changed

### cmduse

- Monthly credit-pool headline: share, cap, used dollars, reset, source word
  `server` (the account API). The percentage is arithmetic on the API's own
  figures, pre-rounded because the frame prints a server figure verbatim; one
  constructor sets value and source so the word cannot describe another figure.
- Pool composition as a footnote; 5-hour and Weekly windows with their own
  resets; absent pair says `none on this plan (pay-as-you-go)`.
- Summary: requests, tokens in/out, success, fitted to the width as whole cells.
  The period cost and the credit share are not repeated beside the headline.
- Per-model panel from the local stores under `By model (local sessions)`:
  `MODEL / REQS / TOKENS / COST`, capped at `MODEL_ROWS`, plus a `TOTAL` row
  over every row. No account figure is repeated in the panel; its footnote
  names the local source.
- `--verbose` keeps the legacy layout byte-for-byte; `--json` untouched.

### quse

- Headline: the monthly window with its money pair
  (`29.5% of 45,000 credits used (13,257) · $33.14 of $112.50 used · resets … ·
  server`).
- Attribution: `5080 turns · 1658.0M tokens · local` — one source word, no
  dollars of its own.
- No 5-hour and no weekly row (the plan has neither); a grown window is still
  surfaced. Table `MODEL / TURNS / TOKENS`, credit-rate footnote, and the
  meter's reason under `usage:`.
- `--json` and `statusline --json` untouched.

## Frames

### cmduse, width 80

Before (`cmduse -1 --width 80`, installed 0.9.1 / HEAD):

```
Command Code · GOAT, ends 2027-01-05
$14.86 of $70.00 monthly credits used (account) · resets in 28d 18h
5h 37.4% (reset 1h 11m) · wk 42.4% (reset 4d 22h)
```

After (`./target/debug/cmduse -1 --width 80`):

```
Command Code · GOAT · ends 2027-01-05
22.2% of $70.00 used · $15.51 · resets in 28d 17h · server
5h 42.1% (reset 11m) · wk 44.3% (reset 4d 21h)
8.6K requests · 2505.6M in/7.8M out tokens · 100% success
credits $54.49 monthly · $0.09 purchased · $0.00 free
credit figures from the Command Code account API
```

The panel is absent from the live frame because this machine's stores hold no
rows in the current subscription period (`cmduse model --since
2026-12-05T00:00:00Z` is empty). The same renderer on the test fixture:

```
By model (local sessions)
MODEL               REQS TOKENS   COST
deepseek-v4.1-flash  120   3.2M $81.22
glm-5.3                3  36.0K  $0.36
TOTAL                123   3.2M $81.58
```

### quse, width 80

Before (`quse -1 --width 80`, installed 0.9.1 / HEAD):

```
QwenCloud · Essential · month ends 2027-01-02
29.3% of 45,000 credits used (13,207) · $33.02 of $112.50 used · resets in 26d
4h · server
5060 turns · 1650.4M tokens · local

MODEL TOKENS
MODEL                    TURNS  TOKENS
deepseek-v4.1-flash-1017  5060 1650.4M
```

After (`./target/debug/quse -1 --width 80`):

```
Qwen Cloud · Essential · ends 2027-01-02
29.5% of 45,000 credits used (13,257) · $33.14 of $112.50 used · resets in 26d
3h · server
5080 turns · 1658.0M tokens · local

Models
MODEL                    TURNS  TOKENS
deepseek-v4.1-flash-1017  5080 1658.0M
400 credits = $1 of list-price usage (derived from the plan's worked example)
```

TTY path (`script -q /dev/null … --width 80`, SGR stripped) draws the gauge on
its own row for both binaries.

## Machine surfaces unchanged

A recursive shape comparison (sorted key sets per object, array element shapes
united, values ignored) of `-1 --json` against HEAD's binaries reports **shape
identical** for cmduse and quse.

## Gate output (foreground)

`cargo test -p cmd-usage`:

```
EXIT 101
test result: FAILED. 573 passed; 25 failed; 0 ignored; 0 measured; 0 filtered out; finished in 145.94s
```

All 25 are `arkuse::*` (11) and `oduse::*` (14), the sibling lanes' in-flight
migrations. This lane's subsets:

```
$ cargo test -p cmd-usage --lib render_tests
test result: ok. 40 passed; 0 failed
$ cargo test -p cmd-usage --lib quse
test result: ok. 98 passed; 0 failed
$ cargo test -p cmd-usage --lib frame::
test result: ok. 22 passed; 0 failed
```

`cargo fmt --all -- --check`: diffs only in the sibling files
(`arkuse/render.rs`, `ocuse/render.rs`, `oduse/render/dash.rs`,
`oduse/tests/render.rs`).

`cargo clippy --all-targets -- -D warnings`: `EXIT 0`.
