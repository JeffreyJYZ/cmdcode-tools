# vuse design: Vercel Token Pass reader

Status: authoritative contract for implementation lanes. `docs/plan/vuse/recon-api.md` had two wrong claims corrected here: local attribution rows exist in `opencode.db` `session_message` (not `message`), and `/v1/models` returns on-peak prices for DeepSeek which are NOT the Token Pass list prices. Use this document.

## Identity

- Binary names: `vuse`, `vusedev`.
- Module: `cmduse/src/vuse/`.
- Core data: `core/vuse.json`, Rust wrapper `core/src/vuse.rs`.
- Source word on every surface: `vercel-token-pass`.
- Config dir: `~/.config/vuse/config.json`.
- Default refresh interval: 5s (shared `config default_for`).

## Credential rule (hard safety)

ONLY the Token Pass-scoped key may ever be used. The AI Gateway key has real money and must never be read or used, directly or as a fallback.

Resolution order:

1. Env `VERCEL_TOKEN_PASS_API_KEY` if set and non-empty. No other env var is a credential source. Never read `AI_GATEWAY_API_KEY`, `VERCEL_AI_GATEWAY_API_KEY`, `VERCEL_OIDC_TOKEN`, or gateway-named vars.
2. `opencode.db` table `credential`: query read-only for `integration_id = 'vercel' AND active = 1 AND lower(label) LIKE '%token pass%'` ordered by `time_updated DESC` limit 1. Parse `value` JSON object and take its `key` field. In the live database the active row is id `cred_2ad9fa94e001LTYYZS8q56C5Py`, label `Token Pass`. The inactive row id `cred_1583b4a1c001H7QyVqWTT83Brt`, label `Vercel AI Gateway`, is the gateway key and must be ignored even if it ever becomes active without the Token Pass label.
3. If neither exists, return a clear error: no Token Pass credential found; refusing to use an AI Gateway key. Never fall back to another vercel credential row.

DB path uses the shared opencode path (`$OPENCODE_DB` or `~/.local/share/opencode/opencode.db`, same as `ocuse::db`). Unit tests must prove: active Token Pass row selected, inactive gateway row ignored, active row labelled `Vercel AI Gateway` refused, `AI_GATEWAY_API_KEY` never consulted, env override works.

## Endpoints

Base URL `https://ai-gateway.vercel.sh`.

Used by vuse:

- `GET /v1/credits` with `Authorization: Bearer <token-pass-key>`. Response fields are strings: `balance`, `total_used`, `token_pass` (object or null) with `granted`, `remaining`, `resets_at`, `window` (object or null) with `limit`, `used`, `started_at`, `resets_at`. `remaining` can be null. `window` null for Token Pass Plus, legacy plans, or before the first request starts a window. An object whose `started_at`/`resets_at` are null and `used` `"0"` is an idle window, not an active zero reading. `balance` and `total_used` are AI Gateway credits, separate from Token Pass, display only as separate footnote/gateway balance, never as Token Pass usage.

Not used by vuse:

- `GET /v1/report`: 403 on Token Pass-scoped keys, cannot be used.
- `GET /v1/generation?id=...`: single-generation lookup only, no history.
- `GET /v1/models` and `GET /v1/models/{creator}/{model}/endpoints`: public catalogue and provider endpoints, discovered for completeness. Token Pass prices come from the documented list-price table below, not `/v1/models` (DeepSeek differs there). No network fetch of the catalogue is required.

## Token Pass plans and list prices

Two tiers, billed per team monthly. Server `granted` is the current period allowance in plan dollars (may be prorated) and `remaining` is what is left. Server `window.limit` is 20% of the monthly grant on Token Pass.

| Plan id | Name | Monthly price | Monthly grant | 5-hour window |
| --- | --- | --- | --- | --- |
| `token-pass` | Token Pass | $5 | $5 | 20% of monthly grant ($1 full month), fixed 5h window starting on first request |
| `token-pass-plus` | Token Pass Plus | $20 | $20 | none |

Allowance consumed by a request = list price cost / model multiplier. Local estimate uses the published flat Token Pass list prices (USD per 1M tokens):

| Model id | Name | Input | Cached input | Output | Multiplier Token Pass | Multiplier Plus |
| --- | --- | --- | --- | --- | --- | --- |
| `moonshotai/kimi-k3` | Kimi K3 | 3.00 | 0.30 | 15.00 | 5 | 2.5 |
| `moonshotai/kimi-k3.1-pro` | Kimi K3.1 Pro | 2.00 | 0.20 | 10.00 | 5 | 2.5 |
| `zai/glm-5.3` | GLM 5.3 | 1.40 | 0.26 | 4.40 | 20 | 10 |
| `zai/glm-5.3-flash` | GLM 5.3 Flash | 0.15 | 0.03 | 0.50 | 5 | 2.5 |
| `zai/glm-5.4` | GLM 5.4 | 1.20 | 0.22 | 4.00 | 15 | 7.5 |
| `deepseek/deepseek-v4.1-flash` | DeepSeek V4.1 Flash | 0.15 | 0.003 | 0.60 | 10 | 5 |
| `deepseek/deepseek-v4.1-flash-1017` | DeepSeek V4.1 Flash 1017 | 0.15 | 0.003 | 0.60 | 10 | 5 |
| `deepseek/deepseek-v4.1-flash-1214` | DeepSeek V4.1 Flash 1214 | 0.15 | 0.003 | 0.60 | 10 | 5 |
| `amazon/ergo-1.0` | Amazon Ergo 1.0 | 1.00 | 0.03 | 3.00 | 5 | 2.5 |

Cache write price is not published; price cache-write tokens at the input rate and note it. Reasoning tokens are billed at the output rate and counted with output for price but tracked separately in reports (same as quse). Equivalent full-month list-price coverage = plan price * multiplier (e.g. Token Pass GLM 5.3 $100, DeepSeek $50, GLM 5.4 $75, Kimi/Ergo/GLM Flash $25; Plus $200/$100/$150/$50). Evidence: local opencode rows list cost / 10 = 0.0736 vs server monthly used 0.0765; local window rows / 10 = 0.0444 vs server window used 0.0514, close enough to label local estimate, server meter is truth.

## Core API (`cmduse_core::vuse`)

`core/vuse.json` holds plans and models. `core/src/vuse.rs` follows `core/src/qwen.rs`: hand statics plus `VUSE_JSON: &str = include_str!("../vuse.json")`, no runtime serde dep. `core/tests/vuse.rs` parses the JSON and asserts every static field.

Public items implementation lanes code against:

```rust
pub const SOURCE: &str = "vercel-token-pass";
pub const DEFAULT_PLAN: &str = "token-pass";

pub struct Tokens { pub input: u64, pub output: u64, pub reasoning: u64, pub cache_read: u64, pub cache_write: Option<u64> }
pub struct ModelRate { pub id: &'static str, pub name: &'static str, pub input_usd_per_m: f64, pub cache_read_usd_per_m: f64, pub output_usd_per_m: f64, pub multiplier_token_pass: f64, pub multiplier_token_pass_plus: f64 }
pub struct PlanTier { pub id: &'static str, pub name: &'static str, pub price_usd: f64, pub granted_usd: f64, pub five_hour_fraction: Option<f64> }
pub struct Priced { pub list_usd: f64, pub allowance_usd: f64 }

pub fn plans() -> &'static [PlanTier];
pub fn plan(id: &str) -> Option<&'static PlanTier>;
pub fn models() -> &'static [ModelRate];
pub fn model(id: &str) -> Option<&'static ModelRate>;
pub fn is_featured(id: &str) -> bool;
pub fn multiplier(model: &ModelRate, plan_id: &str) -> Option<f64>;
pub fn equivalent_list_usd(plan: &PlanTier, model: &ModelRate) -> Option<f64>;
pub fn price(tokens: &Tokens, model: &ModelRate, plan_id: &str) -> Option<Priced>;
pub fn infer_plan(granted_usd: Option<f64>, window_present: bool) -> &'static str;
```

`price`: list_usd = input*input_rate + (output+reasoning)*output_rate + cache_read*cache_read_rate + cache_write(or 0)*input_rate. allowance_usd = list_usd / multiplier.

`infer_plan`: window_present true -> `token-pass`; else if granted_usd >= 15.0 -> `token-pass-plus`; else `token-pass`. Explicit `--plan` overrides inference. Default when no server meter: `token-pass`.

## CLI surface

Copy quse's shared parser wiring and pre-processing (`args::prepare`, `lift_cache_flags`, positional model id) exactly. Shared family flags all work. Vuse specifics, matching quse's source-forced exceptions:

- `--plan <token-pass|token-pass-plus>`: tier override. Default inferred from server meter, else `token-pass`.
- `--db <path>`: exported to `$OPENCODE_DB` for the opencode store reader.
- `--no-api`: skip `/v1/credits`, local only, meter state unavailable/disabled.
- `--window <month|all|<n>d>`: local report window; default month. Server monthly period from `resets_at` (start inferred previous month) when meter present.
- `--period-start <YYYY-MM-DD>`: pin period start.
- `--infer-anniversary`: refused (server publishes reset).
- `--profile`: refused (no arkcli profile).
- `--gated`: accepted no-op (catalogue is the Token Pass featured set only).
- `--cache <dur>` / `--no-cache`: lifted like quse, accepted; store scan memoisation only, rates baked. Durations same as quse.
- Shared: `-1/--once`, `--json`, `--csv`, `--plain`, `--tz`, `--days`, `--hours`, `--since`, `--rows`, `--width`, `--interval`, `--bar-width`, `--bursts`, `--verbose`, `--dismiss-update`, `config set`, `mcp`, `statusline`, `notify`, `daily`, `hourly`, `model [<id>]`, `session`, `plans`, `models`.

Local attribution:

- Source: opencode.db assistant rows with provider `vercel` (both v1/v2 layouts via the existing `ocuse::db` reader or equivalent) plus pi/dsh stores through shared `stores` filtered to provider `vercel` if any rows exist. Filter model id to `core::vuse::is_featured`. Exclude free/non-featured models (for example `reflection/beam-free`). Live DB has 146 `deepseek/deepseek-v4.1-flash` rows on credential `cred_2ad9...` (Token Pass key) and older free rows with null credential that must not be counted.
- Tokens: input, output, reasoning, cache read, cache write. Total = input+output+reasoning+cache_read+cache_write. Price each row at its model's published Token Pass list price and current plan multiplier. Local cost = estimated Token Pass allowance dollars consumed, also keep list-price cost. Label local estimate everywhere; server meter wins.
- Reports sort by spend (allowance USD) desc, name tiebreak.

## JSON contracts

All numbers are JSON numbers; absent/unknown is null, never 0. Percent = one decimal multiply-rounded via shared `cmduse_core::pct` helpers.

`vuse -1 --json`:

```json
{
  "source": "vercel-token-pass",
  "generatedAt": 0,
  "plan": "token-pass",
  "planName": "Token Pass",
  "planCost": { "listUsd": 5.0, "grantedUsd": 5.0 },
  "periodStart": 0,
  "periodStartAt": 0,
  "periodEnd": 0,
  "periodEndAt": 0,
  "periodLabel": "billing period (from reset)",
  "periodInferred": false,
  "meterSource": "server",
  "meterError": null,
  "meter": {
    "grantedUsd": 5.0,
    "remainingUsd": 4.9,
    "usedUsd": 0.1,
    "usedPct": 2.0,
    "resetsAt": 0,
    "resetsAtIso": "2027-01-25T08:00:00.000Z",
    "gatewayBalanceUsd": 3.26,
    "totalUsedUsd": 6.83,
    "window": {
      "limitUsd": 1.0,
      "usedUsd": 0.05,
      "usedPct": 5.0,
      "active": true,
      "startedAt": 0,
      "resetAt": 0,
      "resetAtIso": "2026-12-26T06:49:42.021Z",
      "state": "active"
    }
  },
  "summary": { "turns": 146, "tokens": 0, "input": 0, "output": 0, "reasoning": 0, "cacheRead": 0, "cacheWrite": 0, "costUsd": 0.1, "listCostUsd": 0.7, "source": "local" },
  "models": [ { "id": "deepseek/deepseek-v4.1-flash", "turns": 146, "tokens": 0, "input": 0, "output": 0, "reasoning": 0, "cacheRead": 0, "cacheWrite": 0, "costUsd": 0.1, "listCostUsd": 0.7, "lastSeenMs": 0, "multiplier": 10.0 } ],
  "providers": ["vercel"],
  "sources": ["opencode"]
}
```

- `meter` null when no server reading (`--no-api`, error, no active Token Pass). `meterError` string explains. `meterSource` is `"server"` only when server numbers resolve, else null. `usedPct` null when remaining/granted unknown. `window`: null when response has no window or plan has none; object with `state: "idle"`, `active: false`, `usedPct: null`, `usedUsd: 0` when a window object exists but not started; `state: "active"` with non-null pct when started. `gatewayBalanceUsd` and `totalUsedUsd` are separate AI Gateway info, never mixed with Token Pass fields.
- `periodStart` inferred by subtracting one calendar month from `token_pass.resets_at`; label `billing period (from reset)`. With no meter, use local window resolution (pinned/since/calendar inferred) like quse.

`vuse statusline --json`: copy quse's shared key set exactly (`STATUSLINE_KEYS` plus any extras declared in `STATUSLINE_EXTRA_KEYS`). Values:

- `source`: `vercel-token-pass`, `plan`: current plan id, `period`: label, `periodEnd`: monthly reset ms or local period end.
- `fiveHourSpent` = window.usedUsd when active else null; `fiveHourCap` = window.limitUsd when window object exists (or plan-based $0.20*price when plan is token-pass and no server window? keep server only; null when Plus/no meter); `fiveHourUsed` = window.usedPct when active else null.
- `weeklySpent`/`weeklyCap`/`weeklyUsed` = null always (no weekly window).
- `monthSpent` = grantedUsd - remainingUsd when both known else null; `monthCap` = grantedUsd when server known else plan price (or null, follow quse's no-api cap convention); `month_pct` and `month_pct_source`: computed pct from server values and `"server"` when meter present, else null. `monthlyRemaining` = remainingUsd when known else null.
- `localTurns` = local turns count, `model` = top local model id or null.

`vuse plans --json`: follow quse/oduse catalogue object shape. Include `source`, `current` plan id, `tiers` array with every plan (id, name, priceUsd, grantedUsd, fiveHourFraction, fiveHourLimitUsd, includedListUsdByModel map or per-model coverage, current), and `models` array with id, name, inputUsdPerM, cacheReadUsdPerM, outputUsdPerM, multiplier and multiplierPlus.

`vuse models --json`: follow quse shape (e.g. `{source, unit: "USD per 1M tokens", models: [...]}`) with each featured model: id, name, inputUsdPerM, cacheReadUsdPerM, outputUsdPerM, multiplier, multiplierPlus, cacheWritePricedAt: "input", and equivalent full-month list usage for both plans. Table shows the same.

Reports `daily`/`hourly`/`model`/`session`:

- Envelopes identical to shared `REPORT_*_KEYS`: `{scope:"local", source:"vercel-token-pass", total, days|hours}`; `{scope, source, since, sinceMs, models}`; `{scope, source, sessions, projects}` (sessions and projects identical).
- Inner Totals JSON: `{requests, tokensIn, tokensOut, reasoning, cacheRead, cacheWrite, costUsd, listCostUsd}` where costUsd is estimated Token Pass allowance dollars and listCostUsd is list-price dollars. CSV headers: `day|hour,requests,tokens_in,tokens_out,reasoning,cache_read,cache_write,cost_usd,list_cost_usd` (model/session first column name accordingly).
- `--rows` caps tables only, newest survive, JSON/CSV carry all rows; `--rows 0` all; trimmed table ends `... N more`.
- Every renderer takes colour flag; plain byte-identical; no escapes when colour off.

MCP: seven tools and arguments identical to quse: usage [plan], plans [], models [gated, plan], daily [days, tz], hourly [hours, tz], session [days, rows, since], model [days, id, plan, rows, since]. Shared `mcp_tests::tool_params` assertion.

## Rendering

Supply a `Frame` to `cmduse/src/frame/` renderer, never draw custom rows. Title `Vercel Token Pass`; windows: monthly Token Pass allowance and 5-hour window on Token Pass (idle prints a stated reason/`—`, never 0%), no weekly row. Summary local attribution labelled local estimate; meter source note; table per-model local attribution (Model, Reqs, Tokens, Allowance, Share). Footnotes: monthly reset UTC, 5-hour reset UTC, local estimate note, separate AI Gateway balance if present. Error line if meter error but local data shows.

## Sidebar plugin

Add `opencode-plugin/src/sidebar/vuse.ts` parsing the dashboard JSON above and row builder; wire `VUSE_PLAN_DEFAULT`/`VusePlan` in constants/sidebar.ts, `vuseArgs`/`loadVuse`/`runVuse` spawn in sidebar/data.ts and src/cli.ts (`VUSE_BIN` env then PATH), section in useRows/panel/settings/prefs/settings-rows. Rows: monthly allowance meter (used% / remaining / reset), 5-hour window meter on token-pass (used% / reset or idle), local estimate line. Plan preference token-pass or token-pass-plus passes `--plan`. Tests for parse/rows and settings; host-block and divider tests must stay green.

## Ownership for implementation lanes

- Lane core: `core/vuse.json`, `core/src/vuse.rs`, `core/src/lib.rs` (add module only), `core/tests/vuse.rs`.
- Lane rust: `cmduse/src/vuse/**`, `cmduse/src/bin/vuse.rs`, `cmduse/src/bin/vusedev.rs`, `cmduse/Cargo.toml` (bins), `cmduse/src/main.rs`, `cmduse/src/lib.rs` (module only), `cmduse/src/cli.rs` (Binary/help/config identity), `cmduse/tests/frame_parity.rs`.
- Lane plumbing/docs: `scripts/check-parity.ts`, `.github/workflows/release.yml`, `scripts/bump-tap.sh` (if needed), root `README.md` if lists binaries, `cmduse/README.md`, `cmduse/cmduse.1`, `website/**` metadata if needed. Not `AGENTS.md` (coordinator owns).
- Lane sidebar: `opencode-plugin/src/**` sidebar files, `opencode-plugin/src/cli.ts`, `opencode-plugin/src/constants/**`, `opencode-plugin/test/**` vuse tests.
- Coordinator: repo `AGENTS.md`, opencode global config MCP registration, gates, release, tap, verification.
