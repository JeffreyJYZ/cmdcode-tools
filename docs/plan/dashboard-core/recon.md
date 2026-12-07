# Recon: what the dashboards lost, and where the renderers duplicate

Read-only inventory. All "before" state from `git show cdda454:cmduse/src/...`; "after" from the working tree plus the installed binaries (`cmduse/ocuse/arkuse/oduse/quse 0.9.1`) run with `-1 --width 80`.

## 1. Field inventory, per binary

### cmduse (Command Code)

Source: `cmduse/src/render.rs` `render()` (before cdda454 lines 235-373; after `n()`).

Before (`cdda454`) dashboard printed:
- Header: plan name + status, period end date (`render` L245-254).
- Credits: monthly/purchased/free with monthly cap (`L257-276`).
- Usage windows: Monthly window_line with pro-rata "by now"; 5-hour + Weekly window_line; or "none on this plan" (`L278-343`).
- This billing period: requests, cost, tokens in/out, success %, credit share (`L345-366`).
- Per-model panel from local stores (`L368-370`).

After (HEAD `render.rs` `n()` L313-...): measured run `cmduse -1 --width 80`:
```
Command Code · GOAT, ends 2027-01-05
$14.75 of $70.00 monthly credits used (account) · resets in 28d 18h
5h 36.7% (reset 1h 47m) · wk 42.1% (reset 4d 23h)
```
Kept: header, credits share, 5h/wk/monthly windows. Dropped: "This billing period" requests/cost/tokens/success line, credit share line, per-model panel on dashboard (cmduse still has `model` subcommand). Moved: monthly window merged into the credit share line.

### ocuse (OpenCode Go)

Before (`ocuse/render.rs` `render_text` L413-724 at cdda454): header with clients; period line with requests/cost/tokens and blended/server percent; catalogue provenance; GO block with 5-hour/Weekly/Monthly window rows (server account or local); today's limit line; allowance-change notes; model table (MODEL/LIMIT/SPEND/USE/5H/WK/REQ); footnotes (ZEN pay-as-you-go, window source).

After: `ocuse -1 --width 80`:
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
Kept: header, 5h/wk/monthly, model table. Dropped: period requests/cost/tokens line, catalogue provenance line, today's-limit line, allowance-change notes, ZEN footnote, window-source footnote, blended percent line. Added: console-vs-local reconciliation line.

### arkuse (Volcengine ARK)

Before (`arkuse/render.rs` `render_text` L413-694 at cdda454): header with clients; period line requests/AFP/tokens; plan line (label, price, AFP/mo, currency, windows, metered/local); AGENT PLAN block with 5h/Daily/Weekly/Monthly window rows + reconcile notes (local vs meter, AFP/request, AFP/day); model table (MODEL/COEF/AFP/REQ); footnotes (AFP formula, window source).

After: `arkuse -1 --width 80`:
```
Volcengine ARK · calendar month, ends 2027-01-01
0 AFP this month (local estimate)
5h — · wk —

usage API: no agent-plan arkcli profile
```
Kept: header, local AFP, 5h/wk (now `—`), usage API reason. Dropped: period requests/tokens line, plan line, Daily window row, model table, reconcile notes, AFP/request/day, footnotes. Note: before had 4 windows (5h/Daily/Weekly/Monthly); after has 2 (5h/wk) because no account answer.

### oduse (OpenDesign)

Before: `oduse/render/dash.rs` at cdda454 did not exist (oduse added in #54 `8be934f`). Treat before as "not present"; after is the only state. After: `oduse -1 --width 80`:
```
OpenDesign · billing month, ends 2026-12-16
$12.10 of $120.00 monthly credits used · 10.1%
5h 0% (reset 3h 54m) · wk 100% (reset 2h 54m) (Flash caps · vela)

MODEL SPEND
deepseek-v4.1-flash $12.10
```
Kept: header, monthly credits, 5h/wk, model table, source word "(Flash caps · vela)".

### quse (Qwen Cloud)

Before: not present before #57. After: `quse -1 --width 80`:
```
QwenCloud · Essential · month ends 2027-01-02
29.0% of 45,000 credits used (13,053) · $32.63 of $112.50 used · resets in 26d
5h · server
5022 turns · 1636.1M tokens · local

MODEL TOKENS
MODEL                    TURNS  TOKENS
deepseek-v4.1-flash-1017  5022 1636.1M
```
Kept: header, monthly credits, 5h/server, local turns/tokens, model table.

## 2. What a reader lost

Acting-relevant losses (not cosmetic):
- cmduse: period summary line (requests/cost/tokens/success/credit share) — the "how much did I spend this period" figure no longer on the dashboard; monthly window now folded into the credit share line.
- ocuse: period requests/cost/tokens line; today's-limit line and allowance-change notes that explained a cap move; ZEN pay-as-you-go footnote; window-source footnote.
- arkuse: model table (MODEL/COEF/AFP/REQ) gone from dashboard; reconcile notes (local vs meter, AFP/request, AFP/day); plan line (price, AFP/mo, windows, metered/local); Daily window row; AFP formula footnote.
- oduse/quse: n/a (new), but both ship a minimal model table (SPEND / TOKENS only) with no limit column.

## 3. Renderer map

Dashboard draw functions:
- cmduse: `cmduse/src/render.rs` `n()` (L313), `window_line`/`ln` (L179), `bar`/`gauge` (L47/33), `plain_window_line`/`plain_ln` (L461). Model panel injected via `s.models`.
- ocuse: `ocuse/render.rs` `n()` (L478), `ln()` (L513 area, RowSpec), `window_caps()` (L634 area), `top_models`/`model_row`.
- arkuse: `arkuse/render.rs` `n()` (L426), `ln()` (L479 area), `window_caps` via `window_quota`, `top_models`/`model_row`.
- oduse: `oduse/render/dash.rs` `n()` (L?), `oduse/render/windows.rs` `ln()` + `RowSpec`, `snapshot.rs` `ln()`.
- quse: `quse/render/dash.rs` `n dashboard()`, `quse/render/view.rs`.

Duplicated blocks (measured with rg):
- `RowSpec` struct defined in 3 binaries: ocuse, arkuse, oduse (`rg -rn "struct RowSpec" cmduse/src` → 3).
- `ln`/window_line functions: 5 definitions (cmduse render.rs, ocuse render.rs, arkuse render.rs, oduse windows.rs, oduse snapshot.rs) (`rg -rn "pub fn .*ln\(" cmduse/src` → 5+).
- `bar`/`gauge`: cmduse render.rs defines `bar` and `gauge`; ocuse/arkuse/oduse define their own `bar`/gauge inside ink modules (not counted here).
- `top_models`/`model_row`: defined in ocuse and arkuse (`rg -rn "fn top_models|fn model_row" cmduse/src` → 4).

Genuinely different: arkuse carries `catalog: &ark::Catalog` and `quota`/`meter` fields in RowSpec; ocuse carries `status`, `display_cap`/`pace_cap`; oduse carries `Window`/`Plan`; cmduse's `ln` takes a `&Window` directly. Source-forced differences, not copy-paste accidents.

## 4. Proposed shared shape

One core renderer in `cmduse_core` (or a shared `render` module) taking a neutral frame model:

```
Frame {
  title: String,          // "Command Code" / "OpenCode Go" / ...
  subtitle: String,       // plan name + status
  period_end: Option<String>,
  source_word: String,    // "account" / "local estimate" / "vela" / "server"
  windows: Vec<WindowRow> {
    label: String,        // "Monthly", "5-hour", "Weekly", "Daily"
    used: f64, cap: f64, unit: Unit,   // credits | dollars | AFP | credits
    pct: Option<f64>,     // server-supplied percent prints verbatim
    reset: Option<String>,
    status: Option<String>, // "no usage yet", "—", ...
    pro_rata: bool,
    pace_eta: Option<String>,
    elapsed_pct: Option<f64>,
  },
  credit_pool: Option<CreditPool> {  // cmduse only
    monthly, purchased, free, cap
  },
  model_table: Option<ModelTable> {
    columns: Vec<Column>, // source-forced per binary
    rows: Vec<ModelRow> { name, cells: Vec<Cell> },
  },
  period_summary: Option<PeriodSummary> { requests, cost, tokens_in, tokens_out, success_rate },
  footnotes: Vec<String>, // each binary supplies its own wording
  error: Option<String>,
}
```

Per-binary required fields:
- cmduse: credit_pool (monthly/purchased/free/cap), windows (Monthly/5h/Weekly), period_summary, model panel (optional, from local stores).
- ocuse: windows (5h/Weekly/Monthly) with server percent + local spend, model table columns LIMIT/SPEND/USE/5H/WK/REQ, reconciliation footnote.
- arkuse: windows (5h/Daily/Weekly/Monthly) in AFP with quota from catalog, model table columns COEF/AFP/REQ, reconcile notes.
- oduse: windows (5h/Weekly + Monthly credits), model table SPEND, wallet balance, source word "(Flash caps · vela)".
- quse: one monthly window (5h/weekly are null/server), model table TURNS/TOKENS, local turns/tokens line.

Source-forced additions: cmduse credit pool; ocuse per-model limit column; arkuse AFP windows + Daily; oduse credits+wallet; quse single month.

Places where a shared row must print a different word per binary, carried by the model:
- Window status when no meter: cmduse "none on this plan (pay-as-you-go)"; ocuse "estimated locally: ..."; arkuse "estimated locally: no control-plane answer"; oduse "(Flash caps · vela)"; quse "5h · server" / "server". Carry as `status: Option<String>` per WindowRow plus a `source_word` on the frame (and per window if needed).
- Percent formatting: server-supplied percent prints verbatim (arkuse `53` not `53.0`); local percent uses one decimal. Carry `pct_source: "server"|"local"|"blended"` and let the renderer format accordingly, or pre-format in the model. Recommendation: carry `pct: Option<f64>` + `pct_source` and render in one place.
- Currency/unit: credits vs dollars vs AFP vs credits. Carry `unit: Unit` enum on WindowRow and ModelTable.

No code proposed beyond this field list.
