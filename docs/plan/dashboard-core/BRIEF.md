# Brief: one frame renderer for all five dashboards

Shared rules for the lanes. Lane-specific work and file ownership are in each dispatch prompt; this file is the contract they all build against.

## Goal

Five dashboards (`cmduse`, `ocuse`, `arkuse`, `oduse`, `quse`) draw the same shape through **one** renderer. Each binary supplies only what its source forces. Information density goes back to what it was before `068d2c9`: nothing was meant to be removed except duplicated explanation lines in `ocuse`.

## Where it lives

`cmduse/src/frame/` in the `cmd-usage` crate (all five bins share this crate). Presentation stays out of `cmduse-core`: it has no I/O and no terminal code, so it must not gain any.

`report_render.rs` keeps the low-level primitives (`bar`, `gauge`, colour, width math) and is owned by the frame lane; the adapter lanes consume it and do not edit it.

## The model

```rust
pub enum Unit { Credits, Dollars, Afp, Tokens, Requests }
pub enum PctSource { Server, Local, Blended }

pub struct WindowRow {
    pub label: String,        // "Monthly", "5h", "wk", "Daily"
    pub used: f64,
    pub cap: Option<f64>,     // None = a plan that publishes no cap
    pub unit: Unit,
    pub pct: Option<f64>,     // None = no reading at all
    pub pct_source: PctSource,
    pub reset: Option<String>,// preformatted "in 28d 18h"
    pub note: Option<String>, // "no usage yet", "—", "none on this plan (pay-as-you-go)"
    pub bar: bool,            // draw a gauge; only the frame decides where
}

pub struct ModelRow { pub name: String, pub cells: Vec<String> } // cells preformatted with the same unit rule
pub struct ModelTable { pub title: String, pub columns: Vec<String>, pub rows: Vec<ModelRow> }

pub struct Frame {
    pub title: String,            // "Command Code" | "OpenCode Go" | "Volcengine ARK" | "OpenDesign" | "Qwen Cloud"
    pub plan: Option<String>,     // "GOAT" | "Essential" | ...
    pub period_end: Option<String>,
    pub windows: Vec<WindowRow>,  // [0] is the headline window
    pub summary: Option<String>,  // preformatted "512 turns · $14.74 · 3.2M tokens" style line
    pub table: Option<ModelTable>,
    pub footnotes: Vec<String>,
    pub error: Option<String>,    // actionable only
}

pub fn render(frame: &Frame, opts: &RenderOptions) -> String
```

`RenderOptions` carries width, colour, ascii.

## Layout, identical on all five

1. `title · plan · ends <date>`
2. headline window: `<pct>% of <cap> <unit> used (<used>) · <money> · resets <when> · <source>` — only the parts the source provides
3. secondary windows on one line: `5h 36.6% (reset 1h 48m) · wk 42.1% (reset 4d 23h)`
4. gauge, its own indented row, `min(bar_width, 30, (width-2)/3)` glyphs, dropped below 8, colour only
5. summary line (period requests/turns, cost, tokens, success where known)
6. model table, columns supplied per binary
7. footnotes, one fact each
8. error line last, only when actionable

## Non-negotiable rules

- A server-supplied percentage prints **verbatim** (`53`, never `53.0`); a locally computed one is one decimal, multiply-rounded. `PctSource` decides, in one place.
- A window with no reading prints `—` or its `note`, never `0%`.
- Every figure names its source (`account`, `local`, `server`, `vela`, `local estimate`). A local estimate never sits beside a server figure as a peer without its label.
- Every percentage states its own window; a 5-hour figure never occupies the headline slot.
- No sentence may restate a figure already on screen. That is the only text this change removes, and it applies to `ocuse`'s explanation lines specifically.
- Truncation may clip prose, never an actionable command: a row naming a command to run must fit or wrap.
- Colour off produces byte-identical plain text; ascii mode uses `#`/`-`; `NO_COLOR` respected.
- Ink/mono helpers stay achromatic where they were.

## What each binary must supply (restores the pre-#52 density)

| binary | windows | summary | table | footnotes |
|---|---|---|---|---|
| cmduse | Monthly (credit pool), 5h, wk | requests, cost, tokens, success, credit share | per-model panel from local stores | source of the credit figures |
| ocuse | 5h, wk, Monthly | requests, cost, tokens, blended percent | MODEL / LIMIT / SPEND / USE / 5H / WK / REQ | reconciliation, window source |
| arkuse | 5h, Daily, wk, Monthly | requests, AFP, tokens | MODEL / COEF / AFP / REQ | AFP formula, window source, reconcile |
| oduse | 5h, wk, Monthly credits | turns, credits | MODEL / SPEND | wallet line, vela source |
| quse | Monthly only; 5h and wk are `None` | turns, tokens | MODEL / TURNS / TOKENS | credit rate basis |

Source-forced additions stay source-forced: cmduse's credit pool, ocuse's limit column, arkuse's AFP and Daily window, oduse's credits plus wallet, quse's single month with 5h/wk absent.

## Gate (each lane)

`cargo test`, `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, then run the real binary `-1 --width 80` and under `script -q /dev/null` for the TTY path (colour, gauge, wrapping), and `--json` to prove the machine surface is untouched.

Reproduce one real frame per binary in the report, before and after.

## Rules

- `rg` and `fd` with explicit paths; never `grep`, `find`, `sed`.
- Run every build and test in the foreground and wait for it inside the same call.
- Never commit, push, tag or publish; never launch a GUI app; never create a worktree.
- Do not change JSON shapes, aggregation, windows or pricing. This is a rendering change plus restored rows.