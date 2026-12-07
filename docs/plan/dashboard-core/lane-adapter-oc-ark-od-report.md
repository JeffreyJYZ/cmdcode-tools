# Lane report: ocuse, arkuse and oduse adapters on the shared frame

Status: landed in the working tree. `cargo test -p cmd-usage` 599 passed / 0 failed, `cargo fmt --all -- --check` exit 0, `cargo clippy --all-targets -- -D warnings` finished with no warnings.

## Files

- `cmduse/src/ocuse/render.rs`: `render_dashboard` now builds one `Frame` and calls `frame::render`. `render_text` routes to it (or to `render_verbose` under `--verbose`). New: `resolved_width()` (the one width resolver), a local `countdown`, `frame_of`, `month_row`, `meter_row`, `local_row`, `dashboard_notes`.
- `cmduse/src/arkuse/render.rs`: same shape. New: `dashboard_frame`, `countdown`, `frame_of`, `window_row`, `dashboard_notes`.
- `cmduse/src/oduse/render/dash.rs`: rewritten around `frame_of` / `month_row` / `short_row` / `source_word` / `dashboard_notes`. The frame builder is the only dashboard path; `--verbose` still goes to `verbose.rs`.
- `cmduse/src/oduse/render/wallet.rs`: split into `wallet_parts` (one source), `wallet_line` (verbose, byte-identical text) and `wallet_note` (plain footnote for the frame).
- `cmduse/src/oduse/tests/render.rs` and `cmduse/src/oduse/tests/api_vela.rs`: assertions updated to the new compact frame. Disclosure: these two test files are outside the three render paths I was given, but they assert the compact dashboard I replaced and no other lane owns them; leaving them red would have made the lane's gate fail. `api_vela.rs` changed four assertions only (the headline cap, the source word, the cap class); nothing in their subjects changed.
- Not touched: `cmduse/src/render.rs`, `cmduse/src/render_tests.rs`, `cmduse/src/quse/render/`, `cmduse/src/frame/`, `report_render.rs`.

## What each adapter supplies

### ocuse

- Header: `OpenCode Go · <period label> · ends <date>` (no plan id reaches this renderer, so the period is the context slot, as the old compact header did).
- Windows: Monthly is the headline, carrying the blended share (`PctSource::Blended` when cap history was used, `Server` otherwise) with no cap, because Go grants limits per model and has no account pool. 5h and wk come from the account meters; a window served at 0% with a reset reads `no usage yet`, never `0%`. Without an account they are this store's rolling cuts against the biggest spender's published cap, with no reset.
- Summary: `N requests · $cost · in / out tokens`. The period line's fourth fact, the blended percentage, is the headline, so it is not repeated here (the brief's pruning rule).
- Table: `MODEL LIMIT SPEND USE 5H WK REQ`; the focused row keeps `cap_blend.spend`; a trimmed table ends with a `… N more` row.
- Footnotes: a sampled allowance change with its date, or the console-vs-store reconciliation with both figures and both candidates; `LIMIT EXCEEDED (<window>): <model>` per over-limit model; the baked-seed warning; the window source; the usage API reason.
- Deleted from the compact path: `window_part`, and the hand-built table (the cell tuple, `widest`, `emit`). Kept for `--verbose`, whose output is pinned byte-for-byte: `Ink`, `RowSpec`, `window_line`, `top_models`, `model_row`, `window_cell`, `compact_pct`, `cap_money`.

### arkuse

- Header: `Volcengine ARK · <tier label> · <period> · ends <date in the server offset>`.
- Windows: Monthly is the headline, with the meter's quota, reset and percentage (ARK serves a raw fraction such as `8.501914285714287`, so it is rounded once to one decimal before the verbatim server print). Without a control-plane answer the row divides this store's AFP by the plan's published monthly quota and counts down to the real period end. 5h and wk follow the same rule; Daily appears only when the control plane published it or this store has daily rows. An unmeasured local window prints `—`, never `0%`.
- Summary: `N requests · AFP · tokens`.
- Table: `MODEL COEF AFP REQ`.
- Footnotes: the plan line (label, price, AFP/month, currency, window shares), the reconciliation when the meter answered (`<profile>: local vs meter ±x% · AFP/request · AFP/day at this pace`), the AFP formula and `1 AFP = ¥0.002`, the window source, the usage API reason.
- Deleted: `local_windows_line`. Kept for `--verbose`: `RowSpec`, `window_line`, `top_models`, `model_row`, `afp`, `yuan`, `given_pct`.

### oduse

- Header: `OpenDesign · <plan label> · <billing month | period label> · ends <date>`; the server period end wins when the snapshot carries one.
- Windows: Monthly is the headline, from the server month's own credits when it answered (share divided locally at one decimal, reset from the server) or this store's month against the cap class its models draw on. 5h and wk appear only when the plan publishes that cap or the server answered; a window with no reading prints a dash. A plan that does not publish a 5-hour cap gets no 5h cell at all.
- Summary: `N turns · credits`.
- Table: `MODEL SPEND`, with `—` for a model the catalogue cannot price and a `… N more` row.
- Footnotes: one source word derived from the same `window_meter` the JSON uses (`vela`, `vela stale`, `snapshot`, `snapshot stale`, `local estimate`), the wallet only when it answered, the unpriced turn count, the cap class when it is not the plan's own, the store notes, the usage API reason.
- Deleted from the compact path: `pct_label`, `pct_of`, the snapshot/server reset closures and the marker assembly. `windows.rs`'s `RowSpec`/`window_line` and `snapshot.rs`'s `window_line` remain because `verbose.rs` still draws them under the byte-pinned `--verbose` layout.

## Decisions worth knowing

- oduse windows print dollars, not raw plan credits. The server serves raw credits (1 credit = $0.0001) while the local store's `credits` are list-price dollars × multiplier; one unit cannot hold both without a hidden ×10,000. The old dashboard, the plan caps and the JSON summary are all dollar-denominated, so the frame does too.
- The ARK control plane's raw fraction is rounded once, at adapter level, to the one decimal its console shows. `PctSource::Server` still decides the format; this only keeps `8.501914285714287%` off the screen.
- Width is resolved in one place, `ocuse::render::resolved_width()` (`--width` → tty → `COLUMNS` → 100), reused by arkuse and oduse because the shared CLI stores `--width` in the ocuse static.
- `--json` emitters were not touched. The machine surface is unchanged by construction, and the snippets below are a visual check.

## Real frames, before and after

Before is the installed 0.9.1 output quoted in `docs/plan/dashboard-core/recon.md`; after is this build, `-1 --width 80`.

### ocuse

Before:
```
OpenCode Go · Go billing month, ends 2026-12-13
99% of limit used · resets in 5d 22h
5h no usage yet (reset 4h 59m) · wk no usage yet (reset 6d 13h)

MODEL                SPEND LIMIT LOCAL
deepseek-v4.1-flash $87.15  $100   87%
...
console 99% vs 87.2% from this store's spend — usage outside this store, or a
limit change not sampled here
```

After:
```
OpenCode Go · Go billing month · ends 2026-12-13
99% of the limit used · $91.35 · resets in 5d 20h · server
5h no usage yet (reset 2h 49m) · wk no usage yet (reset 6d 11h)
  ━━━━━━━━━━━━━━━━━━━━
118.2K requests · $91.35 · 533.9M in / 61.7M out tokens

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

### arkuse

Before:
```
Volcengine ARK · calendar month, ends 2027-01-01
0 AFP this month (local estimate)
5h — · wk —

usage API: no agent-plan arkcli profile
```

After:
```
Volcengine ARK · Medium · calendar month · ends 2027-01-01
no usage yet · resets in 24d 11h
5h — · wk —
0 requests · 0 AFP · 0 tokens
plan: Medium ¥200.00 · 100,000 AFP/mo · CNY · windows 5h 10% · day 50% ·
wk 35%
· month 100%
AFP = (input + cache read + output) × coef / 10,000 · 1 AFP = ¥0.002
windows: this store's rolling cuts (local)
usage API: no agent-plan arkcli profile
```

### oduse

Before:
```
OpenDesign · billing month, ends 2026-12-16
$12.10 of $120.00 monthly credits used · 10.1%
5h 0% (reset 3h 54m) · wk 100% (reset 2h 54m) (Flash caps · vela)

MODEL SPEND
deepseek-v4.1-flash $12.10
```

After:
```
OpenDesign · Go · billing month · ends 2026-12-16
10.1% of $120.00 used · $12.10 · resets in 24d 11h · local
5h 0% (reset 1h 44m) · wk 100% (reset 44m)
  ━━╱╱╱╱╱╱╱╱╱╱╱╱╱╱╱╱╱╱
11.1K turns · $12.10

Model spend
MODEL                SPEND
deepseek-v4.1-flash $12.10
windows: vela
Flash caps
```

The TTY path (`script -q /dev/null <bin> -1 --width 80`) renders the same text with SGR and the gauge, for example `^[[36m10.1% of $120.00 used · $12.10 · resets in 24d 11h · local^[[0m` and `  ^[[32m━━^[[2m╱╱…^[[0m`.

## Machine surface (`--json | head -c 400`)

ocuse:
```
{
  "account": {
    "monthly": {
      "currentCap": 100.0,
      "currentCapPercent": 87.2,
      "note": "console 99% vs 87.2% from this store's spend — usage outside this store, or a limit change not sampled here",
      "percent": 99.0,
      "percentSource": "server",
      "resetsAt": 1797153275000,
      "serverPercent": 99.0,
      "state": "usage",
      "status": "ok"
    },
    "roll
```

arkuse:
```
{"account":null,"accountError":"no agent-plan arkcli profile","afpPerRequest":null,"clients":["opencode","pi","dsh"],"daily":null,"fiveHour":{"afp":0.0,"cacheRead":0,"cacheWrite":0,"requests":0,"tokensIn":0,"tokensOut":0},"generatedAt":1796647065784,"meterSource":"none","models":{},"monthInferred":false,"monthly":{"afp":0.0,"cacheRead":0,"cacheWrite":0,"requests":0,"tokensIn":0,"tokensOut":0},"per
```

oduse:
```
{
  "capPicks": {
    "fiveHour": {
      "id": "eco",
      "label": "Eco",
      "planDefaultMonthlyUsd": null
    },
    "monthly": {
      "id": "flash",
      "label": "Flash",
      "planDefaultMonthlyUsd": 220.0
    },
    "weekly": {
      "id": "flash",
      "label": "Flash",
      "planDefaultMonthlyUsd": 55.0
    }
  },
  "caps": {
    "capOverrides": [
      {
        "fiveHourUsd": 1
```

## Gate (foreground)

```
$ cargo test -p cmd-usage
test result: ok. 599 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 83.72s

$ cargo fmt --all -- --check
(exit 0, no output)

$ cargo clippy --all-targets -- -D warnings
    Checking cmd-usage v0.9.1 (/Users/jyz/dev/cmdcode-tools/cmduse)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 6.77s
```

## Notes

- One earlier full-suite run saw `quse::status::tests::exit_two_is_not_logged_in_even_as_a_reason` fail; it passed alone and passed on the next full run, and it is not in this lane's paths.
- `cmduse/src/render.rs`'s `windows_line` became unused once both ocuse and arkuse moved off it; the owner of that file removed it in the shared tree, so no dead-code warning remains.
- The shared `frame` gained a `money` pair field and a `wrap/` module while this lane was running (another session). Every row literal here uses `..WindowRow::default()` so a new defaulted field cannot break these adapters again.
