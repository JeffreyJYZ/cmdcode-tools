# Lane D report — `quse` renderers (frame, `--json`, statusline, catalogues)

Status: **done**. 16 render tests green, `cargo fmt --all -- --check` clean on every file I touched, `cargo clippy -p cmd-usage --lib --all-targets -- -D warnings` reports 0 errors.

## Files landed

One module directory, because the repo caps a file at 200 lines and one `render.rs` was 830:

| file | lines | owns |
| --- | --- | --- |
| `cmduse/src/quse/render.rs` | 70 | module root, `VERBOSE`, `date_of`, `DEFAULT_BAR_WIDTH` |
| `cmduse/src/quse/render/ink.rs` | 78 | ANSI styles, colour off = empty strings |
| `cmduse/src/quse/render/view.rs` | 168 | `View`/`Local`, `usd_cap`, `server_credits_used`, `server_usd_used`, `server_pct`, `credits`, `token_total` |
| `cmduse/src/quse/render/dash.rs` | 180 | the frame: server meter line + local turns/tokens line |
| `cmduse/src/quse/render/models.rs` | 76 | the `MODEL TOKENS` table (no dollar column) |
| `cmduse/src/quse/render/json.rs` | 127 | `dashboard_json` — server `usd`, labelled `usdUpperBound`, `planCost` |
| `cmduse/src/quse/render/status.rs` | 105 | `statusline_json` + `statusline_template` |
| `cmduse/src/quse/render/catalog.rs` | 123 | `plans`/`models`, text and JSON |
| `cmduse/src/quse/render/tests/{mod,fixtures,frame,json,money}.rs` | 6/96/152/167/172 | the rules, one case each |


`render.rs` declares `mod ...` children, which Rust resolves to `render/*.rs` — **no `mod.rs` edit was needed**, so the file I was told not to edit stayed untouched apart from the one line the core lane already had.

## The frame, against the live values

Live run, `quse -1` against the real account:

```
QwenCloud · Essential · month ends 2027-01-02
3.4% of 45,000 credits used (1,535) · $3.84 of $112.50 used · resets in 30d 13h · server
260 turns · 70.9M tokens · local

MODEL TOKENS
MODEL                    TURNS TOKENS
deepseek-v4.1-flash-1017   260  70.9M
```

**Three defects were found in an earlier version of this frame and are fixed:**

1. **The denominator was the price paid, not usage value.** `$1.70 of $16.00 list value` divided list-price spend by the subscription price — two different dollars, so the ratio measured nothing. The cap is now `credits / CREDITS_PER_USD` ($112.50 on Essential), via `View::usd_cap`, and `list_usd`/`promo_usd` never enter that ratio. They survive only under `planCost` in `--json`, on their own names.
2. **The local dollar figure overstated this account ~5×.** 63M of 65.6M tokens were cache reads, and the provider publishes no cache rate, so pricing them at input produced `$19.79` beside the server's `$3.71` — and the per-model table put `$21.15` three lines under it. A 5× "conservative bound" is a wrong measurement, not a bound.
3. **Both fixes are the same rule:** the frame carries **one** kind of money, and it is the server's. The headline's `$3.84 of $112.50 used` is the server's percentage in dollars; the local line carries turns and tokens only, with no `$` at all. `the_frame_prints_only_the_servers_money` asserts the frame's entire dollar list is exactly `["$3.40", "$112.50"]`, so any reappearing local figure fails.

The per-model table became `MODEL TOKENS` (turns + tokens, no money). The local price survives only in `--json`'s `usdUpperBound` — and per-model under `usdUpperBound` in `models[]` — each labelled `upper bound (cache at input rate)` with `source: "local estimate"`.


## The eight rules, and where each is pinned

1. **Server `usedPct` is the headline, never recomputed** — `dash::meter_lines` prints `meter.used_pct` through `server_pct`, and credits come from `qwen::monthly_credits_used(used_pct, tier.credits)` (arithmetic on the server's number, not a second measurement). Test `the_headline_is_the_servers_own_percentage` also asserts exactly one `%` on the line.
2. **Local tokens are attribution, not a meter** — `dash::attribution_line` emits `… · local` and **no percentage at all**. Test `the_local_estimate_never_appears_as_a_peer_percentage`.
3. **`cache_write: None` prints nothing** — `view::token_total` adds `cache_write.unwrap_or(0)` but the frame never names it, and JSON emits `cacheWrite: null`. Test `an_unreported_cache_write_is_never_a_zero` checks the frame text and every model row.
4. **One source word per figure** — the meter line ends `· server` (because the share is the server's); the attribution line ends `· local`. Never both on one line.
5. **Every percentage names its window; no 5h/weekly cell is rendered** — the frame has exactly one meter line (the month). JSON: `fiveHourSpent`/`fiveHourCap`/`weeklySpent`/`weeklyCap` (+ the `…Used` aliases) are `null`. Test `the_short_windows_are_null_never_zero`. The statusline template resolves every 5h/wk placeholder to `—`, never `0`.
6. **A missing value is `—` or nothing** — `dash::reset_in` returns `None` for an absent or implausible instant, so no countdown is printed at all. An unknown tier prints its id and `—` for the quota. Test `a_missing_reset_instant_means_no_countdown`.
7. **Reasoning bills once at the output rate** — this is the store lane's correction, applied: `view::wire` passes `output` and `reasoning` straight through to `qwen::price`, which sums them once. Test `reasoning_bills_once_at_the_output_rate` fails if reasoning is dropped (`−0.06`) or double-counted (`+0.06`).
8. **`--verbose`** — `quse` has no prior verbose path, so there is nothing to keep byte-identical. `--verbose` is a **superset**: `models::model_block` stops trimming at `view.rows` and shows every row. Stated here as the brief requires.

## `--json`

Shared contract followed exactly. `dashboard_json` carries `source`, `periodStart`/`periodStartAt`/`periodEndAt` (epoch ms), `periodEnd` (display date), `periodInferred`, `summary`; `statusline_json` carries the fourteen shared keys and passes `report_render::assert_statusline_keys`.

Added per the brief: `credits: {used, total, perUsd}` and `usd: {used, cap, conservative}` derived from `CREDITS_PER_USD = 400`, plus `providers` and `sources` from the store.

`source` is `"qwencloud"` (the plan/store), and `meterSource` is `"server"` or `null` — the two are different questions and both are answered.

**One shared-file edit, and it is additive:** `cmduse/src/report_render.rs`'s `STATUSLINE_EXTRA_KEYS` grew from 13 to 15 entries (`creditsPerUsd`, `localTurns`). The contract test rejects an undeclared family key, so those two had to be declared. No existing key was removed; nothing else in that file changed. (`usdUsed`/`usdCap` were declared initially and then removed with the keys themselves, so no dead entry is left behind.)


## Tests (19)

Frame (`tests/frame.rs`): server headline · unavailable meter prints the reason and no percentage · missing reset = no countdown · the pinned five-line shape · an inferred period is labelled · an empty store says so instead of `$0.00` · an unpriced model is named, not priced.

Money (`tests/money.rs`): **headline used-USD comes from the server percentage, not local tokens** (and asserts the two derivations differ on this fixture, so it proves something) · **the cap is `credits / 400`, asserted unequal to both price fields** · **the frame's only money is the server's pair** · the local line carries no dollar amount · **the JSON keeps the three dollars apart** (server `usd`, labelled `usdUpperBound`, `planCost`) plus the shared period keys.

Machine (`tests/json.rs`): no cache-write zero anywhere · short windows null · unavailable meter null with `meterError` · **reasoning once at the output rate** · colour off = no ANSI on all eight renderers while colour on does emit SGR · the shared statusline contract · an unknown tier prints no quota.

Every defect above has a test that fails on regression: `the_cap_is_credits_over_the_credit_rate_not_a_price_field` (the cap differs from `list_usd` and `promo_usd` by > $1), `the_headline_used_usd_comes_from_the_server_percentage`, `the_frame_prints_only_the_servers_money`, and `the_dashboard_json_keeps_the_three_different_dollars_apart`.


`every_renderer_respects_the_colour_flag` is the copied `ocuse` pattern: it renders all eight surfaces with `colour: false` and asserts no `\x1b`, then one with `colour: true` to prove the flag is live.

## Decisions worth reviewing

1. **`View` is one struct, not eight arguments.** The frame, the JSON and the statusline must agree on which meter they describe; passing it once makes disagreement impossible rather than merely unlikely. The three money accessors (`usd_cap`, `server_credits_used`, `server_usd_used`) live there too, so no surface can re-derive a different dollar.
2. **Split into a directory rather than one file.** The 200-line cap forced it, and the `oduse` shape (one file per surface) is the precedent. No `mod.rs` edit was needed.
3. **The frame carries only the server's money; the local estimate is JSON-only.** That is the second defect's fix, and it is deliberate rather than a missing feature: a cache-heavy account's input-priced figure is several times the true usage value, so it cannot be shown as a number a human compares to the meter.
4. **`meterSource` is `null` when no meter answered**, not `"local"`. There is no local meter on this plan — only attribution — so naming `local` as a meter source would invent the thing rule 2 forbids.
5. **An unpriced model sorts last, is named on the provenance line, and has no spend cell.** Not `$0.00`, and not dropped.
6. **`planCost` is a separate object, not a field of `usd`.** The subscription price and the usage value are different dollars; putting them in one object invites the exact division that was defect 1.

## Not done, by design

- No `LIMIT` column and no per-model percentage: the endpoint publishes no per-model meter, and deriving one from tokens is the fabricated percentage the rules forbid.
- No report subcommands (`daily`/`hourly`/`session`/`model`) — brief F owns those.
- No `--csv`: that belongs to the report surface, not the dashboard.
- `quse/window.rs` exists but is **not declared in `quse/mod.rs`** (the CLI lane owns that file), so `render` does not import it; `View` carries the resolved `period_start_ms`/`period_end_ms`/`period_label`/`period_inferred` instead. If the CLI lane declares it, nothing here needs to change.

## Gate

- `cargo test -p cmd-usage --lib quse::render` → **19 passed, 0 failed**.
- `cargo fmt --all -- --check` → clean for every `quse/render*` and `report_render.rs` line.
- `cargo clippy -p cmd-usage --lib --all-targets -- -D warnings` → **0 errors**.

Nothing was committed, pushed, tagged or published.
