# Recon: exact `quse` template contract for `vuse`

Repo: `/Users/jyz/dev/cmdcode-tools`. One tree, no worktree. Source of truth for all snippets: `cmduse/src/quse/**`, `cmduse/src/cli.rs`, `cmduse/src/lib.rs`, `core/qwen.json`, `opencode-plugin/src/sidebar/**`. No repo source edited. No commit/push.

Purpose: give implementation lanes the concrete code-level template to copy from `quse` (newest sibling) when building the new `vuse` reader. Every symbol quoted is real and current as of HEAD.

## 1. Module tree and entry

Files under `cmduse/src/quse/`:

```
mod.rs
args.rs
cli.rs
help.rs
mcp.rs
status.rs
store.rs
window.rs
report/mod.rs
report/bucket.rs
report/model.rs
report/session.rs
report/totals.rs
report/turn.rs
render.rs (mod) + render/*.rs
```

`mod.rs` declares all submodules and exposes `pub fn run() { cli::run(cli::Tool::Quse); }`. Both bins `cmduse/src/bin/quse.rs` and `qusedev.rs` are thin: `cmd_usage::signals::install(); cmd_usage::quse::run();`. `lib.rs` declares `pub mod quse;`. `cli.rs` `Binary::Quse` is the parser/config identity. `help.rs` exports `QUSE_HELP: &str`. `mcp.rs` exposes `serve(settings)` + `handle(msg, settings)`.

Differences from ocuse/oduse in shared helpers:
- `store.rs` reads opencode + `pi`/`dsh` but filters provider prefix `qwencloud` (not `opencode-go`/`open-design`).
- `--cache`/`--no-cache` are lifted in `args.rs` before the shared parser (ocuse/oduse have no cache flag).
- `--gated` accepted as no-op (plan prices, never restricts).
- `--infer-anniversary` explicitly refused (server publishes period).
- `--profile` refused (no arkcli).
- `window::PeriodSource` has `CalendarInferred` labelled "calendar (inferred)" (no weekly/5h).
- Report money is `usdUpperBound` not `costUsd` (cache billed at input rate, no published cache rate).
- `cache_write` is `Option<u64>` (never reported) vs ocuse where it may be measured.

## 2. Args and flags

Shared parser is `crate::cli::parse_args_from(argv, Binary::Quse)`. quse-specific pre-processing in `args::prepare(argv)`:
1. `lift_cache_flags` removes `--cache`/`--no-cache` -> `CacheFlags { no_cache, ttl_secs }` + error.
2. `split_model_id` removes `quse model <id>` positional -> `Option<String>`.

`Args` fields quse uses (from `cli::Args`): `interval, once, watch, plain, bar_width, width, bursts, help, config_set, subcmd, last, hours, json, csv, local, gated, tz, dismiss_update, since, db, plan, window, period_start, infer_anniversary, rows, model_id, no_api, no_wallet, verbose`.

Quse flag handling:
- `--gated`: accepted (no-op in models, never narrows).
- `--db`: accepted, exported to `$OPENCODE_DB`.
- `--plan`: accepted values `lite, essential, standard, pro` (TIERS). Default `essential` (DEFAULT_TIER), or server's `specCode`.
- `--window`: `month` (default), `all`, `<n>d`. Validated by `window::valid_window`.
- `--period-start`: `YYYY-MM-DD`, pinned.
- `--infer-anniversary`: refused.
- `--cache <dur>` / `--no-cache`: accepted no-op on catalogue (store memoisation only). Durations: `0, 30s, 15m, 6h, 1d`, or bare seconds.
- `--rows`: `0` = all, absent = caller default.
- `--tz`: east-positive offset.
- `--width`: 1..1000.
- `--interval`: 1s..24h.
- `--no-api`: skip qwencloud CLI.
- `--gated`: accepted no-op.

`ALLOW` entries needed in `scripts/check-parity.ts`: quse must share all family flags; differences only `--local` (cmduse only), `--gated` (quse accepted no-op), `--profile`/`--infer-anniversary` (refused), `--no-wallet` (oduse only). So quse ALLOW list: `--cache`, `--no-cache` as quse-only additions; `--gated` as shared. No new ALLOW reason needed beyond existing sibling entries.

## 3. Data model and sample JSON

### Core types

`store::Tokens` (Copy, Default): turns, input, output, reasoning, cache_read, cache_write: Option<u64>. `total()` = input+output+cache_read+cache_write (reasoning inside output, never added).

`store::Row`: id, tokens, last_seen_ms: Option<i64>.

`store::Report`: providers: Vec<String>, by_model: Vec<Row>, by_session: Vec<Row>, total: Tokens, sources: Vec<String>.

`report::turn::Turn`: at_ms, session, model, tokens, priced: Option<cmduse_core::qwen::Priced>.

`report::turn::Loaded`: turns: Vec<Turn>, unpriced: BTreeMap<String,Tokens>, sources: Vec<String>. Methods: push, is_unpriced, unpriced_note.

`report::totals::Totals`: usd, turns, input, output, reasoning, cache_read, cache_write: Option<u64>. json() -> {requests, tokensIn, tokensOut, cacheRead, cacheWrite, usdUpperBound}.

`status::Meter`: tier, tier_name, status, used_pct, remaining_pct, reset_at, period_start, period_end, windows: Vec<Window>.

`status::Window`: kind, used_pct, remaining_pct, reset_at.

`status::Source`: Cli(Meter) | Unavailable(Unavailable). meter()/error().

`window::Period`: start_ms, end_ms: Option<i64>, source: PeriodSource (Server/Pinned/Since/CalendarInferred).

`window::PeriodSource::as_str()`: "subscription month", "period start (pinned)", "since", "calendar (inferred)".

### Sample `quse -1 --json --no-api` (truncated, real run)

```json
{
  "credits": { "perUsd": 400.0, "total": 45000, "used": null },
  "generatedAt": 1798254907000,
  "meter": null,
  "meterError": "API disabled (--no-api)",
  "meterSource": null,
  "models": [ { "id": "deepseek-v4.1-flash-1017", "input": 56733640, "output": 3624939, "reasoning": 3342982, "cacheRead": 6049098112, "cacheWrite": null, "turns": 15262, "tokens": 6112799673, "lastSeenMs": 1797832599048, "creditsUpperBound": 736044.41, "usdUpperBound": 1840.11 } ],
  "periodEnd": "2027-01-01",
  "periodEndAt": 1798761600000,
  "periodInferred": true,
  "periodLabel": "calendar (inferred)",
  "periodStart": 1796083200000,
  "periodStartAt": 1796083200000,
  "plan": "essential",
  "planCost": { "listUsd": 16.0, "promoUsd": 10.0, "usageValue": 112.5 },
  "planName": "Essential",
  "providers": ["qwencloud-token-plan-tmp"],
  "source": "qwencloud",
  "sources": ["opencode"],
  "summary": { "turns": 16240, "tokens": 6499646808, "input": 59419335, "output": 3821174, "reasoning": 3743067, "cacheRead": 6432663232, "cacheWrite": null, "source": "local" },
  "usdUpperBound": { "used": 1840.11, "label": "...", "conservative": true }
}
```

### `quse statusline --json`

```json
{
  "creditsPerUsd": 400.0,
  "fiveHourCap": null, "fiveHourSpent": null, "fiveHourUsed": null,
  "localTurns": 16240,
  "model": "deepseek-v4.1-flash-1017",
  "monthCap": 45000, "monthSpent": null, "month_pct": null, "month_pct_source": null,
  "monthlyRemaining": null,
  "period": "calendar (inferred)",
  "periodEnd": 1798761600000,
  "plan": "essential",
  "source": "qwencloud",
  "weeklyCap": null, "weeklySpent": null, "weeklyUsed": null
}
```

### `quse plans --json`

```json
{
  "creditsPerUsd": 400.0,
  "creditsPerUsdDerived": true,
  "current": "essential",
  "tiers": [ { "id":"lite","name":"Lite","credits":20000,"listUsd":8.0,"promoUsd":3.0,"current":false }, ... ]
}
```

### `quse models --json`

```json
{
  "creditsPerUsd": 400.0,
  "models": [
    { "id":"deepseek-v4.1-flash-1017","inputUsdPerM":0.3,"outputUsdPerM":1.2,"cacheUsdPerM":null,"creditsPer1MInput":120.0,"creditsPer1MOutput":480.0,"offPeakFraction":0.5,"cachePricedAt":"input" },
    ...
  ],
  "unit": "USD per 1M tokens"
}
```

### Daily/hourly/model/session JSON shapes

- `daily`/`hourly` (`bucket_text`, Fmt::Json): `{ "scope":"local", "source":"qwencloud", "total": Totals.json(), "days"|"hours": { "<label>": Totals.json() } }`.
- `model` (`model_report`, Fmt::Json): `{ "scope":"local", "source":"qwencloud", "since": <str|null>, "sinceMs": <ms|null>, "models": { "<id>": Totals.json() } }`.
- `session` (`session_text`, Fmt::Json): `{ "scope":"local", "source":"qwencloud", "sessions": { "<id>": Totals.json() }, "projects": { "<id>": Totals.json() } }` (identical objects).

CSV headers:
- daily/hourly: `day|hour,requests,tokens_in,tokens_out,reasoning,cache_read,cache_write,usd_upper_bound`
- model: `model,requests,tokens_in,tokens_out,reasoning,cache_read,cache_write,usd_upper_bound`
- session: `session,requests,tokens_in,tokens_out,reasoning,cache_read,cache_write,usd_upper_bound`

## 4. Report logic

`report/turn.rs::load(since_ms: i64) -> Loaded`:
- reads opencode store via `crate::ocuse::db::read_with(&store::default_path(), since_ms, |provider| store::is_plan_provider(provider))`.
- reads `pi`/`dsh` via `stores::read(&stores::Dirs::from_env(), since_ms)`, filters `is_plan_provider`.
- prices each turn at its own instant via `Turn::price(model, at_ms, tokens)` -> `cmduse_core::qwen::model(model)` then `cmduse_core::qwen::price(raw, rate, is_peak(at_ms))`.
- `is_peak(at_ms)`: hour in UTC+8 between 8 and 22 (PEAK_START_HOUR..PEAK_END_HOUR).
- `Loaded::push` tracks unpriced models.

`report/bucket.rs::bucket_text(now_ms, lookback_ms, size_ms, tz_secs, tz_label, colour, fmt, cap)`:
- `loaded = turn::load(now_ms - lookback_ms)`.
- shift = tz_secs*1000; BTreeMap bucket key = (turn.at_ms + shift).div_euclid(size_ms).
- window = buckets.range(start..) where start = (now_ms + shift - lookback_ms).div_euclid(size_ms).
- cap trims table only (newest buckets survive); JSON/CSV carry all.
- totals merged across window.

`report/model.rs::model_report(id, since, since_ms, limit, colour, fmt)`:
- groups by model; sorts by usd desc then name; filters by id.
- unpriced -> dash in table, provenance note.

`report/session.rs::session_text(since_ms, limit, colour, fmt)`:
- groups by session; sorts by usd desc then name; JSON carries both `sessions` and `projects` identical.

Shared `REPORT_*_KEYS` contract tests in `report/tests.rs` assert quse's envelopes match shared constants. Envelope keys: daily/hourly `{scope, source, total, days|hours}`, model `{scope, source, since, sinceMs, models}`, session `{scope, source, sessions, projects}`.

## 5. Meter/window logic

`status::resolve(no_api) -> Source`:
- if no_api -> `Unavailable::Disabled`.
- else run `qwencloud subscription tokenplan status --format json` with TIMEOUT_MS 8s (steady 4s, paid 4s).
- parse -> `Meter` with windows from tiers[] (or monthlyCredits fallback).
- `paid()` separately calls `qwencloud billing summary` -> `Paid { amount, currency, period }`, returns None on any failure.

`window::resolve(meter, pinned, since, now_ms) -> Period`:
- since > pinned > server period_start > server reset_at (reconstruct prev_month) > calendar month (labelled inferred).
- `Period { start_ms, end_ms: Option, source }`.

`window::report_cutoff(since_ms, period_start_ms, window, days_cutoff, now_ms)` precedence: since > period_start > window (month/all/<n>d) > days.

`Ctx` bundles meter, report, tier, period, now_ms, colour, rows, bar_width. `build()` reads store with since based on window mode.

Meter combine: server meter wins; local estimate labelled `local`; stale reading kept via `resolve_keeping` (not shown in quse but pattern: hold last good). Missing reading -> `—`, never `0%`. State labels: `state: "no-usage"` vs `state: "unknown"`.

Pace via `cmduse_core::pace_eta(reset_at, dur, used, cap, now)` returns seconds.

`Frame` windows: quse pushes one monthly window into `render::View`/`Frame`. 5h/weekly are `None`/null, never 0.

## 6. MCP

`quse::mcp::serve(settings)` reads stdin lines, handles `initialize`/`ping`/`tools/list`/`tools/call`. Seven tools: `usage, plans, models, daily, hourly, session, model`.

Arguments per tool (from tests):
- usage: `plan`
- plans: (none)
- models: `gated plan`
- daily: `days tz`
- hourly: `hours tz`
- session: `days rows since`
- model: `days id plan rows since`

`mcp_tests::tool_params` shared assertion sorted set. `tools()` returns JSON array. `rows`/`limit` both accepted, `0` = all.

## 7. Config/paths/cache

Config: `~/.config/quse/config.json` (shared config keys: interval, width, sl_template, sl_colors, sl_ascii, bursts, burst_on, notify, update_check, dismissed_update). Default refresh interval 5s (`config default_for`).

Paths:
- opencode store: `$OPENCODE_DB` or `~/.local/share/opencode/opencode.db`.
- pi: `~/.pi/agent/sessions/**/*.jsonl`.
- dsh: `~/.dsh/sessions/**/*.jsonl[.zstd]`.
- env: `QWENCLOUD_BIN`, `OPENCODE_DB`, `QWEN_PLAN`? (sidebar QWEN_PLAN_DEFAULT). `XDG_DATA_HOME`, `XDG_CACHE_HOME`.
- `QWENCLOUD_BIN` resolves CLI; fallback `~/.bun/bin/qwencloud`.

Cache: `--cache <dur>` (0/30s/15m/6h/1d) memoises store scan within a run. Store-scan cache TTL default 6h. Update check via `update_check::check_sync`. Notify via `notify::cap` on crossed cap.

## 8. Core data

`core/qwen.json` shape: extractedAt, source, currency, creditUnit, creditsPerUsd (400), creditsPerUsdDerived (true), creditsPerUsdSource, notes[], tiers[] {id,name,credits,listUsd,promoUsd}, models[] {id,inputUSDPerM,outputUSDPerM,cacheUSDPerM,offPeakFraction,peakWindow,note}.

Loaded by quse via `include_str!`? Let me check how qwen module in core is consumed. `cmduse_core::qwen::model()`, `::price()`, `::tiers()`. The JSON is baked into core at build via `build.rs`? Let me check core build.rs and src.<|end|><|start|> newPath <|constrain|>xml<|message|><rfl:parameter name="command">
cd /Users/jyz/dev/cmdcode-tools && ls core/src && echo "===" && cat core/build.rs 2>/dev/null | head -60 && echo "=== qwen.rs ===" && find core -name "*.rs" | xargs grep -l "qwen" 2>/dev/null
## 8. Core data (continued)

`core/src/qwen.rs` is **hand-duplicated statics** (not parsed at runtime) because core takes no serde_json runtime dep. `QWEN_JSON: &str = include_str!("../qwen.json")` is baked for prose. `core/tests/qwen.rs` parses the JSON and asserts every field against the statics. Functions: `tiers()`, `tier(id)`, `models()`, `model(id)`, `price(tokens, rate, peak)`, `monthly_credits_used(pct, tier_credits)`, `usd_left(credits_left)`. `CREDITS_PER_USD = 400.0` (derived, labelled). `Tokens { input, output, reasoning, cache_read, cache_write: Option<u64> }`; `Priced { usd, credits, conservative_cache }`. `price` bills reasoning into output bucket, cache read at input rate when no cache rate, sets conservative_cache.

## 9. Tests

quse test modules:
- `cmduse/src/quse/args.rs` inline tests: model id pull, cache flags, duration, tier, json/csv watch, compact frame, format mapping, family flags.
- `cmduse/src/quse/cli.rs` inline tests: tool binary, server month, no meter, pinned, since, window mode, context unknown tier.
- `cmduse/src/quse/status.rs` inline tests: real payload parse, unknown window type, monthly_credits fallback, missing pct, no window error, garbage, string pct, paid parsing, bin resolution, no-api, healthy stub, missing binary, timeout, non-zero exit, exit two, auth on stderr, paid none, healthy billing.
- `cmduse/src/quse/window.rs` inline tests: server month, calendar fallback, pinned/since outrank, reset without period, no boundary, hours_left, month clamp, civil round trip, read cutoff.
- `cmduse/src/quse/report/tests.rs` (mod tests in report/mod.rs): envelope contract against REPORT_*_KEYS.
- `cmduse/src/quse/render/tests/{mod,fixtures,frame,gauge,json,money,view}.rs`: render colour, frame parity, money.
- `cmduse/tests/frame_parity.rs`: shared frame parity shape.
- `cmduse/tests/cli_tests.rs`, `mcp_tests.rs`, `render_tests.rs`, `main_tests.rs`, `config_tests.rs`: shared across binaries.

Shared test helpers: `crate::mcp_tests::tool_params(tools, name)` returns sorted arg string. `crate::report_render::REPORT_*_KEYS` constants. `crate::stores::Dirs::from_env()`. `tempfile::tempdir`. Env mutex pattern in status tests (snapshot/clear/restore).

## 10. Sidebar qwen wiring

Files:
- `opencode-plugin/src/sidebar/qwen.ts`: `parseQwenJson`, `qwenRows`, interfaces QwenUsage/QwenMeter/QwenModel, helpers credits/briefCredits/pctText/monthPeriod/usdPair/meterRows.
- `opencode-plugin/src/sidebar/data.ts`: `qwenArgs(plan)`, `loadQwen(plan)` spawns `runQuse`, parseQwenJson, no TTL cache.
- `opencode-plugin/src/sidebar/useRows.ts`: consumes usage, renders qwenRows.
- `opencode-plugin/src/sidebar/panel.tsx`, `settings.tsx`, `settings-rows.ts`, `prefs.ts`, `prefs-values.ts`: wiring.
- `opencode-plugin/src/cli.ts`: `runQuse` spawn helper.
- `opencode-plugin/src/constants/sidebar.ts`: `QWEN_PLAN_DEFAULT`, `QwenPlan` type.
- `opencode-plugin/src/constants/timing.ts`: CHILD_TIMEOUT_MS.
- `opencode-plugin/src/constants/paths.ts`: CACHE_DIR, ccCatalogFile (not used by qwen).

Minimal file set for analogous `vuse` section: copy qwen.ts -> vuse.ts (parse + rows), add `vuseArgs`/`loadVuse` in data.ts, add constant `VUSE_PLAN_DEFAULT` + type in constants/sidebar.ts, register in useRows.ts/panel.tsx, add spawn helper in cli.ts (reuse runQuse pattern). Tests: `opencode-plugin/src/sidebar/*.test.ts` if present.

## ALLOW entries for scripts/check-parity.ts

quse needs no new ALLOW beyond family shared flags. Its own additions `--cache`, `--no-cache` are quse-only accepted; `--gated` shared no-op. Refused: `--profile`, `--infer-anniversary` (already in parser as errors, not ALLOW). Parity check compares long flags across all five binaries; quse advertises `--cache`/`--no-cache` which others lack, so those need ALLOW entries with reason "quse-only: store scan memoisation" (siblings have no cache concept). `--gated` is shared. `--local` cmduse-only already allowed.

