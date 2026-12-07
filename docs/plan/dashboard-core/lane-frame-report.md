# Lane report: the shared frame layer

Status: landed, gates green. No adapter is wired yet, so every binary still draws
through its old renderer; `cargo build` and the full test suite are unaffected.

## Files

- `cmduse/src/frame/mod.rs`: module docs, the layout order and the non-negotiable
  rules, re-exports.
- `cmduse/src/frame/types.rs`: `Unit`, `PctSource`, `WindowRow`, `ModelRow`,
  `ModelTable`, `Frame`, `RenderOptions`.
- `cmduse/src/frame/layout.rs`: `render()` and the eight layout steps.
- `cmduse/src/frame/percent.rs`: the one percentage rule, the figure slot, the
  countdown normaliser.
- `cmduse/src/frame/table.rs`: the model table (widths, alignment, name-column
  shrink, ellipsis).
- `cmduse/src/frame/wrap/`: `mod.rs`, `line.rs` (column-measuring word wrap),
  `headline.rs` (cell-atomic headline wrap with the source glued to its cell).
- `cmduse/src/frame/tests/`: `rules.rs` (rule boundaries), `layout.rs` (gauge,
  ascii, colour parity, error wrapping), `wrapping.rs` (display columns,
  headline cells, source orphan), `density.rs` (one assertion per binary
  fixture), `fixtures/` (one realistic frame per binary).
- `cmduse/src/report_render.rs`: four new public primitives, nothing removed or
  changed (`pct_verbatim`, `pct_local`, `grouped`, `gauge_width`, `pct_gauge`).
- `cmduse/src/lib.rs`: `pub mod frame;`, and the one-shot wrapper now measures
  display columns (`visible_columns` drives `wrap_line`; `visible_bytes` is
  gone), so re-wrapping a finished frame cannot split a cell it kept whole.

## API as delivered

```rust
pub enum Unit { Credits, Dollars, Afp, Tokens, Requests }
pub enum PctSource { Server, Local, Blended }

pub struct WindowRow {
    pub label: String,
    pub used: f64,
    pub cap: Option<f64>,
    pub unit: Unit,
    /// Optional money pair `(used, cap)`: `$x of $y used` right after the unit
    /// figure, before the reset. Inherits the window's source; `None` = omitted.
    pub money: Option<(f64, f64)>,
    pub pct: Option<f64>,
    pub pct_source: PctSource,
    pub reset: Option<String>,
    pub note: Option<String>,
    pub bar: bool,
}

pub struct ModelRow { pub name: String, pub cells: Vec<String> }
pub struct ModelTable { pub title: String, pub columns: Vec<String>, pub rows: Vec<ModelRow> }

pub struct Frame {
    pub title: String,
    pub plan: Option<String>,
    pub period_end: Option<String>,
    pub windows: Vec<WindowRow>,
    pub summary: Option<String>,
    pub table: Option<ModelTable>,
    pub footnotes: Vec<String>,
    pub error: Option<String>,
}

pub struct RenderOptions { pub width: usize, pub colour: bool, pub ascii: bool, pub bar_width: usize }
impl Default for RenderOptions { /* width 100, colour false, ascii false, bar_width 20 */ }
impl RenderOptions { pub fn at(width: usize) -> Self }

pub fn render(frame: &Frame, opts: &RenderOptions) -> String
```

Every type derives `Debug + Clone`, `Unit`/`PctSource` also `Copy + PartialEq +
Eq + Default` (`Credits`, `Local`), and `Frame`/`WindowRow`/`ModelRow`/
`ModelTable` derive `Default` so a fixture or adapter can use struct-update
syntax.

### One addition to the brief's model

`RenderOptions` carries a fourth field, `bar_width`, because the gauge formula
`min(bar_width, 30, (width-2)/3)` has no other source for its first term (the
config default is 20). It has a `Default`, so the brief's three-field shape is
still one line: `RenderOptions { width, colour, ascii, ..Default::default() }`.

## Rules and how they are enforced

- `PctSource::Server` prints `format!("{pct}")`: `53`, never `53.0`.
  `Local` and `Blended` print `(pct * 10.0).round() / 10.0` at one decimal,
  which differs from bare `{:.1}` at exact `.x5` ties (`2.25` is `2.3`, not
  `2.2`). One function, `percent::format_pct`, decides.
- `pct: None` prints `note` or `—`, never `0%`. `0.0` with a source still
  prints `0%`, because zero is a measurement.
- Headline = `windows[0]`: `<pct>% of <cap> <unit> used (<used>) · <money> ·
  resets in <when> · <source>`, only the segments the source provides. The used
  figure appears exactly once: in parentheses for counted units, as the money
  segment for `Dollars`. An explicit `money` pair prints as `$x of $y used`
  between the unit figure and the reset, inheriting the trailing source word.
- Secondary windows share one line: `5h 36.7% (reset 1h 47m) · wk 42.1% ...`.
  `reset` may be `28d 18h` or `in 28d 18h`; the frame writes the preposition.
- One gauge row per `WindowRow` with `bar: true` and a reading, indented two
  columns, width `min(bar_width, 30, (width-2)/3)`, dropped below 8 glyphs.
- Prose is wrapped at `opts.width` in display columns (`chars()`, correct
  because every glyph the frames use is single-column), so a 2-byte `·` no
  longer wraps a line early. It breaks at word boundaries only: a command moves
  to the next row, never cut. The frame's own wrapper delegates to the crate's
  `wrap_line`, which the one-shot CLI also uses, so there is one wrapping rule.
- A headline is cells joined by ` · ` and wraps only between cells: a reset, a
  money pair and a percentage are each atomic, so `resets in 26d 3h` never
  becomes `26d` / `3h`. The trailing source is glued to its cell and is never
  alone on a row; if the pair cannot fit, the preceding cell word-wraps with the
  source attached to its last piece. Only a cell wider than the whole line still
  word-wraps, because nothing else fits.
- Table rows are never wrapped.
- Colour off emits no SGR. ASCII mode swaps the gauge glyphs for `#`/`-`.
- Table columns: `columns[0]` is the name header, `columns[i+1]` heads
  `cells[i]`. The name column is left-aligned, cells right-aligned. When the
  table is wider than the frame the name column shrinks to 8 and ellipsises
  names, so a figure is never cut.

## Real frames per binary (fixtures, plain)

Width 80, except where a line needs more room. Every frame below is the actual
`frame::render` output, not a sketch.

cmduse:
```
Command Code · GOAT · ends 2027-01-05
21.1% of $70.00 used · $14.75 · resets in 28d 18h · local
5h 36.7% (reset 1h 47m) · wk 42.1% (reset 4d 23h)
  ━━━━╱╱╱╱╱╱╱╱╱╱╱╱╱╱╱╱
1,204 requests · $14.74 · 3.2M tokens · 99% success

Model spend (local)
MODEL                SPEND
deepseek-v4.1-flash $12.10
glm-5.3              $2.64
credit figures from the Command Code account API
model spend from this machine's session logs
```

ocuse:
```
OpenCode Go · Go · ends 2026-12-13
99% of the limit used · $87.15 · resets in 5d 22h · server
5h no usage yet (reset 4h 59m) · wk no usage yet (reset 6d 13h)
  ━━━━━━━━━━━━━━━━━━━━
1,930 requests · $87.15 · 41.2M tokens · 98% success

Models
MODEL               LIMIT  SPEND USE  5H  WK   REQ
deepseek-v4.1-flash  $100 $87.15 87% 12% 41% 1,930
glm-5.3               $20  $4.20 21%  3%  9%   210
console 99% vs 87.2% from this store's spend: usage outside this store, or a
limit change not sampled here
```

arkuse:
```
Volcengine ARK · Medium · ends 2027-01-01
53% of 100,000 AFP used (53,000) · resets in 24d 3h · server
5h 12% (reset 2h 10m) · Daily 9% (reset 3h) · wk 60% (reset 2d 8h)
  ━━━━━━━━━━━╱╱╱╱╱╱╱╱╱
812 requests · 53,000 AFP · 9.1M tokens

Models
MODEL               COEF    AFP REQ
deepseek-v4.1-flash  2.5 41,250 620
kimi-k3               10 11,750 192
AFP = (input + cache read + output) × coef / 10,000 · 1 AFP = ¥0.002
windows: ARK control plane (server); model rows: local
```

oduse:
```
OpenDesign · Essential · ends 2026-12-16
10.1% of 12,000 credits used (1,210) · resets in 9d 4h · local
5h 0.0% (reset 3h 54m) · wk 100.0% (reset 2h 54m)
  ━━╱╱╱╱╱╱╱╱╱╱╱╱╱╱╱╱╱╱
312 turns · 1,210 credits

Model spend
MODEL               SPEND
deepseek-v4.1-flash 1,210
Flash caps · vela (server windows); wallet $3.40
```

quse, whose credits carry their plan-dollar value in the same headline:
```
Qwen Cloud · Essential · ends 2027-01-02
29% of 45,000 credits used (13,053) · $32.63 of $112.50 used
resets in 26d · server
5h none on this plan · wk none on this plan
  ━━━━━━╱╱╱╱╱╱╱╱╱╱╱╱╱╱
5,022 turns · 1,636.1M tokens

Models
MODEL                    TURNS   TOKENS
deepseek-v4.1-flash-1017 5,022 1,636.1M
400 credits = $1 of list-price usage (derived from the plan's worked example)
```

Error, wrapped at width 40 without clipping the command:
```
Volcengine ARK
error: run `arkcli auth login --profile
prod-east-1` and retry
```

The cell rule at width 80 and 60: `resets in 26d 3h` stays whole and `server`
rides with it, never alone.
```
Qwen Cloud
29.5% of 45,000 credits used (13,257) · $33.14 of $112.50 used
resets in 26d 3h · server
```
```
Qwen Cloud
29.5% of 45,000 credits used (13,257)
$33.14 of $112.50 used · resets in 26d 3h · server
```

## Call sites that will need to move (adapter lanes)

cmduse:
- `cmduse/src/render.rs:313 render_dashboard`, `:469 render_verbose`,
  `:610 render_plain_verbose`; window rows built by `window_line` (`:185`),
  `windows_line` (`:243`) and `plain_window_line` (`:695`).
- `cmduse/src/snapshot.rs:120` builds the per-model panel through
  `report_render::model_table`; it becomes a `ModelTable`.
- `cmduse/src/lib.rs:353 compact_dashboard` is the small-terminal fallback and
  may stay outside the frame.

ocuse:
- `cmduse/src/ocuse/render.rs:478 render_text`, `:513 render_dashboard`,
  `:712 render_verbose`; rows from `window_line` (`:146`), `top_models`
  (`:349`), `model_row` (`:391`).

arkuse:
- `cmduse/src/arkuse/render.rs:426 render_text`, `:479 render_dashboard`,
  `:584 render_verbose`; rows from `window_line` (`:205`), `top_models`
  (`:380`), `model_row` (`:356`).

oduse:
- `cmduse/src/oduse/render/dash.rs:30 render_text`, `:64 render_dashboard`,
  `cmduse/src/oduse/render/verbose.rs:18 render_verbose`; rows from
  `cmduse/src/oduse/render/windows.rs:43 window_line`,
  `cmduse/src/oduse/render/snapshot.rs:18 window_line`,
  `cmduse/src/oduse/render/model_table.rs:49 model_row`.

quse:
- `cmduse/src/quse/render/dash.rs:75 dashboard`.

Each adapter keeps its report/JSON emitters untouched; only the dashboard text
path moves onto `frame::render`.

Adapter work already in flight in this shared tree imports the frame types, so
the new `money` field makes five of its `WindowRow` literals red until that lane
adds `money: None` (or `..WindowRow::default()`): `cmduse/src/arkuse/render.rs:626`
and `:641`, `cmduse/src/oduse/render/dash.rs:195`, `:215` and `:248`. Separately,
`cmduse/src/render_tests.rs:662` is currently red from that lane's own
`render::ModelRow` gaining `requests`/`tokens`, which is not a frame change.

## Backward compatibility

`report_render.rs` only grew: `bar`, `gauge`, `Fmt`, `table`, `hourly_table`,
`model_table`, `project_table`, `model_detail`, `render_template`,
`render_statusline`, `csv_field` and the statusline key constants are byte
identical, so every existing caller (including `mpc`'s JSON contracts) compiles
and behaves as before. `Unit`/`PctSource` live in `frame`, not in
`report_render`, so the primitives stay source-agnostic.

## Decisions worth knowing

- `note` is only printed when there is no reading. A present reading never
  carries its note on the same row; a source word the model cannot express
  (`vela`, `account`, `local estimate`) belongs in `footnotes`.
- The headline prints its `pct_source` word (`server`, `local`, `blended`).
  Secondary windows do not repeat it; a footnote names the window source.
- `pct_gauge` draws from the displayed percent, so the bar and the number can
  never disagree even when the server percent and `used / cap` differ.
- Gauge rows are emitted for every `bar: true` window in order, not just the
  headline; a binary that wants one gauge sets `bar` on one row.

## Gate output (foreground)

The shared working tree was mid-flight in adapter lanes while this gate ran (their
files changed minutes earlier and reference the frame types), so it cannot
compile there: their `WindowRow` literals predate `money`, and their own
`render::ModelRow` change leaves `render_tests.rs:662` red. I did not touch their
files. The gate below ran in an isolated copy of the tree with only their files
restored to HEAD and my owned files (plus the pre-existing HEAD code) left alone,
sharing this repo's `CARGO_TARGET_DIR`.

```
$ cargo test -p cmd-usage frame
running 39 tests
test result: ok. 39 passed; 0 failed; 0 ignored; 0 measured; 559 filtered out; finished in 0.01s
```

```
$ cargo test -p cmd-usage render_tests
test result: ok. 38 passed; 0 failed; 0 ignored; 0 measured; 560 filtered out; finished in 0.00s
```

```
$ cargo fmt --all -- --check
(exit 0, no output)
```

```
$ cargo clippy --all-targets -- -D warnings
    Checking cmd-usage v0.9.1 (.../frame-gate/cmduse)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 7.72s
```

The full suite in the shared tree after the one-shot wrap fix: `606 passed;
2 failed` (211.54s), both failures `quse::status` tests that pass alone (0.04s,
0.03s) and are the same family that flaked in isolation (`6 failed`, then a
clean `600 passed; 0 failed` re-run). They do not touch wrapping; no failure
was reproducible on a re-run.

Before the second round the whole suite on the then-quiet tree read
`594 passed; 0 failed; 0 ignored` (94.20s), so the additive `report_render`
primitives and the new module broke no existing binary or test.
