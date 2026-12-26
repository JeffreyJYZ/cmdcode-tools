# cmduse

Live Command Code usage dashboard for your terminal.

[![CI](https://img.shields.io/github/actions/workflow/status/JeffreyJYZ/cmdcode-tools/ci.yml?branch=main&style=flat-square&label=CI)](https://github.com/JeffreyJYZ/cmdcode-tools/actions/workflows/ci.yml) [![crates.io](https://img.shields.io/crates/v/cmd-usage?style=flat-square)](https://crates.io/crates/cmd-usage) [![license](https://img.shields.io/badge/license-MIT-blue?style=flat-square)](LICENSE-MIT)

## What it is

Plan dashboard, account-wide usage reports (all harnesses), offline local reports, and a customisable statusline.

## Install

```sh
brew install JeffreyJYZ/tap/cmduse   # macOS (Homebrew)
cargo install cmd-usage              # any platform with Rust
```

## Quick start

```text
Command Code · GOAT · ends 2027-01-05
22.2% of $70.00 used · $15.51 · resets in 28d 17h · server
5h 42.1% (reset 11m) · wk 44.3% (reset 4d 21h)
8.6K requests · 2505.6M in/7.8M out tokens · 100% success
credits $54.49 monthly · $0.09 purchased · $0.00 free
credit figures from the Command Code account API
```

The default ranks figures by what they are. The headline is the account API's
own monthly credit pool: used dollars from remaining credits against the plan's
published cap, with its reset. No console percentage exists on this endpoint,
so none is invented. One dim line below carries only the shorter windows the
source publishes, 5-hour and weekly here, each with **its own** reset instant
from the account API. The month already owns the headline with its reset, so it
is never printed again. A window with no reading prints its note (or `—`),
never `0%`. Only columns this source can fill are printed, and a table appears
only when this machine recorded model spend:

```text
By model (local sessions)
MODEL               REQS TOKENS   COST
deepseek-v4.1-flash  120   3.2M $81.22
glm-5.3                3  36.0K  $0.36
TOTAL                123   3.2M $81.58
```

The panel's header names the source, and its `TOTAL` row sums every row, not
only the ones the cap shows. In colour on a terminal, the headline's gauge is
drawn on its own indented row under the windows. All five binaries share this
frame; [The dashboard](#the-dashboard) has the layout, each binary's table and
the rules every figure follows. `cmduse -1 --verbose` restores the full
window/gauge/pace frame byte-for-byte.

## The dashboard

All five binaries (`cmduse`, `ocuse`, `arkuse`, `oduse`, `quse`) draw the same
frame through one renderer. Each supplies only its own rows, so the layout is
identical everywhere and what differs is what its source actually publishes.

A frame is, in order:

1. the header: product, plan and period end date
2. the headline window: the period's percentage, its spend, its reset and its source
3. the secondary windows on one line, each with its own reset
4. the headline's gauge, on its own indented row, dropped when the frame is too narrow to draw a readable one
5. the period summary: requests or turns, tokens, and cost, success or credits where the source has them
6. the per-model table
7. footnotes, one fact each

An error line comes last, and only when there is something the reader can act
on.

The table columns are source-forced:

| binary   | table                                                                     |
| -------- | ------------------------------------------------------------------------- |
| `cmduse` | `MODEL REQS TOKENS COST` from this machine's session logs, plus a `TOTAL` row |
| `ocuse`  | `MODEL LIMIT SPEND USE 5H WK REQ`                                          |
| `arkuse` | `MODEL COEF AFP REQ`                                                      |
| `oduse`  | `MODEL SPEND`                                                             |
| `quse`   | `MODEL TURNS TOKENS`                                                      |

Four rules hold on every frame:

- Every percentage states its own window, so a 5-hour figure never takes the headline slot the period owns.
- A percentage the server supplied prints exactly as the server gave it (`53`, never `53.0`); a locally computed one prints one decimal.
- A missing reading prints `—` or a short note, never `0%`. Zero is a measurement, and printing it for silence would claim an empty window.
- Every figure names its source (`account`, `local`, `server`, `vela`, `local estimate`), and a local estimate never sits beside a server figure without its label.

## Usage

```sh
cmduse                       # live dashboard, redraws in place (default every 5s)
cmduse -1                    # one-shot fetch, print, exit
cmduse -1 --verbose          # full legacy dashboard: windows, gauges, pace
cmduse -V                    # print version
cmduse -p -1                 # plain output, no ANSI (for scripts/pipes)
                             # same fields as the colored dashboard: period end,
                             # monthly quota, Monthly row (+ $X by now), window % elapsed
                             # (also what the MCP `usage` tool and the opencode
                             # /cmd-usage dialog render)
cmduse -i 30                 # refresh every 30s
cmduse -i 5m                 # duration suffixes: s, m, h, d
cmduse -w 40                 # 40-char progress bars (--bar-width)
cmduse --width 40            # wrap the live watch frame at 40 columns
cmduse -b 60                 # 60 spend-burst samples (--bursts)
cmduse -W                    # force watch mode (the default; conflicts with -1)
cmduse watch                 # explicit watch mode (same as bare cmduse)
man cmduse                   # full behavior spec (brew installs the man page)

cmduse daily --days 14       # account usage by day (all harnesses, from usage API)
                             # --days max 365, fetched 8-at-a-time
cmduse daily --local         # CLI-logs-only (offline, misses other harnesses)
cmduse daily --tz +05:30     # bucket by a fixed UTC offset instead of UTC
cmduse daily --local --tz +05:30  # ...the local-log path honors --tz too
cmduse hourly --hours 6      # account usage by hour (default 24, max 168)
cmduse hourly --local        # hourly from local CLI logs (offline)
cmduse model                 # local usage by model (all time)
cmduse model 'zai-org/GLM-5.2'   # one model's row: requests, tokens, cost, share
cmduse model --days 30       # ...only the last 30 days
cmduse model --since 2026-08-27T00:00:00Z   # ...or since a billing-period start
cmduse model --rows 10       # trim any report table's rows (0 = every row, the default)
cmduse session --days 30     # local usage by project, same window flags
cmduse models                # live model list from the Command Code API
cmduse models --gated        # ...only models the current plan allows
cmduse models --gated --json # every model annotated with allowed + reason
cmduse plans                 # plan comparison table (marks your plan)
cmduse statusline            # compact one-liner for prompts/tmux
cmduse mcp                   # MCP stdio server (usage/plans/models/daily/hourly/session/model tools)
cmduse daily --json          # JSON output (daily, hourly, model, session, models, statusline, plans, -1)
cmduse daily --csv           # CSV output for daily/hourly/model/session
```

All five binaries accept `--rows` (`0` = every row). It caps the text report
table only — `--json` and `--csv` always carry every row, and a trimmed table
ends with `… N more`.

All five binaries also accept `--width <n>` (1–1000): the live watch frame and
one-shot text wrap at that many UTF-8 bytes of visible text (ASCII is one byte
per column; a multibyte glyph costs its encoded bytes, so byte-counting tools
such as `awk length` agree with the flag and no row is wider on screen).
Lines wrap on word boundaries, keep the original
left margin and colour on every continuation row, and lose no characters — the
old per-line clip cut a long note mid-sentence with no ellipsis. A line that
already fits is unchanged. The width comes from `--width`, else the terminal's
own column count, else `COLUMNS`, else 100; it is re-resolved each refresh so a
resize follows live. `--json`/`--csv` ignore it entirely.

One-shot text output uses the same width and wrapper, including the dashboard
and the prose around report tables. Table rows are left byte-identical: a
column is aligned data, not a word, so reflowing it would break the table.
Do not rely on `--width` to narrow a table; pass `--rows` to shorten one.

Color: SGR escapes are suppressed when stdout is not a terminal or when `NO_COLOR` is set non-empty. The live dashboard's spinner goes straight to /dev/tty, so it only runs when stdout is a terminal — `--plain`, or any piped or redirected run, never writes to the terminal at all. `-p`/`--plain` is parsed globally, so every subcommand accepts it; on reports it is a no-op rather than an error, and `--json`/`--csv` remain the machine-readable paths.

## MCP server

`cmduse mcp` runs an MCP stdio server (newline-delimited JSON-RPC, hand-rolled — no extra dependencies) so any MCP-capable host (Zed, and others) can call Command Code usage as tools:

| Tool      | Body                                                                                                                      |
| --------- | ------------------------------------------------------------------------------------------------------------------------- |
| `usage`   | one-shot dashboard (same as `cmduse -1`)                                                                                  |
| `plans`   | plan comparison table (same as `cmduse plans`)                                                                            |
| `models`  | live model list, filtered to the current plan (same as `cmduse models --gated`); args `gated` (default true)              |
| `daily`   | account daily report; args `days`, `tz` (±HH:MM), `local`                                                                 |
| `hourly`  | account hourly report; args `hours`, `tz`, `local`                                                                        |
| `session` | local usage by project/session; args `since` (ISO-8601), `days`, `tz`, `rows`                                             |
| `model`   | local usage by model; args `since` (ISO-8601), `days`, `tz`, `rows`, and `id` for one model's detail instead of the table |
The tool _names_ are the same in all five servers, and an argument means the same thing wherever it exists. Where a source forces a difference it is stated rather than papered over: `ocuse`, `arkuse`, `oduse` and `quse` add `plan` (the plan their source cannot report), and their `session`/`model` carry no `tz` — their store is already bucketed in the offset the server reports — while `cmduse`'s `session`/`model` do take `tz` and their `daily`/`hourly` additionally take `local`. `oduse` has no `gated`: OpenDesign prices models differently rather than restricting them; `quse` accepts it as a no-op because a Token Plan gates no model. Tests pin each server's own list.

Auth is the same as the CLI (`CMD_API_KEY`, then the key opencode's own credential store holds for the `commandcode` provider, then the legacy `~/.commandcode/auth.json`). A key the API refuses is skipped for the next one, so a superseded login costs one 401 rather than a dead dashboard. Tool errors come back as `isError: true` results; stdout carries protocol traffic only. Zed config:

```json
{
	"context_servers": {
		"cmduse": { "source": "custom", "command": "cmduse", "args": ["mcp"] },
		"ocuse": { "source": "custom", "command": "ocuse", "args": ["mcp"] },
		"arkuse": { "source": "custom", "command": "arkuse", "args": ["mcp"] },
		"oduse": { "source": "custom", "command": "oduse", "args": ["mcp"] },
		"quse": { "source": "custom", "command": "quse", "args": ["mcp"] }
	}
}
```

`-1 --json` emits a single dashboard object (plan, credits, both windows, billing summary, `source`, and the period bounds `periodStart`/`periodStartAt`/`periodEndAt` in epoch ms beside the display date `periodEnd`). `statusline --json` carries one shared key set on all five binaries: `fiveHourSpent`/`fiveHourCap`, `weeklySpent`/`weeklyCap`, `monthSpent`/`monthCap`, plus `plan`, `source`, `period`, `periodEnd` and `model`. The older `fiveHourUsed`/`weeklyUsed`/`monthlyRemaining` remain as aliases on every binary; a cap a plan does not publish is `null`, never `0`, and a window the plan does not have is `null` too (`quse` has no 5-hour or weekly block). A family may add its own unit keys on top (`afp` on `arkuse`, `capLabel`/`walletUsd`/`walletSource` on `oduse`, `catalogSource`/`catalogAt`/`catalogAgeSecs` on `ocuse` and `oduse` — which catalogue the price rows came from — and `creditsPerUsd`/`localTurns` on `quse`), but no binary drops a shared key. `--gated --json` on `models` emits every model with `allowed` and `reason` instead of filtering.

GNU forms are accepted: `--interval=5m`, `--days=14`, and attached short values like `-i30` / `-w40`. `--last`/`-l` are aliases for `--days`.

Cap alerts: in watch mode a desktop notification fires once when a window crosses into overflow (macOS `osascript`, Linux `notify-send`). Disable with `cmduse config set notify=false`.

Burn-rate: windows show `on pace to hit cap in …` when the current spend rate projects hitting the cap before the window resets, and only once the window is ≥10% elapsed (flat-rate projection is unreliable early). ponytail: assumes flat spend rate; bursty sessions shift the ETA.

Watch mode: a `spend bursts (N samples)` sparkline shows $ spent per refresh. It is on by default, hidden while idle (all-zero deltas), and its sample count is configurable. Session-only: a fresh run starts a fresh trend (no stale data from earlier runs):

```sh
cmduse config set burst_on=false      # turn the sparkline off
cmduse config set burst=80            # 80 samples (5–240)
cmduse -b 120                         # same for one run
```

## Statusline

Template-driven via config. Placeholders:

| Placeholder                                             | Shows                                            |
| ------------------------------------------------------- | ------------------------------------------------ |
| `{plan}`                                                | plan name (GOAT, Pro, …)                         |
| `{credits}`                                             | remaining monthly credits                        |
| `{cap}`                                                 | monthly cap                                      |
| `{credits_bar}`                                         | monthly usage bar                                |
| `{5h_bar}` `{5h_pct}` `{5h_used}` `{5h_cap}` `{5h_eta}` | 5-hour window (eta = pace text, empty when none) |
| `{wk_bar}` `{wk_pct}` `{wk_used}` `{wk_cap}` `{wk_eta}` | weekly window                                    |

```sh
cmduse config set sl="{plan} {credits}/{cap} 5h:{5h_pct} wk:{wk_pct}"
cmduse config set sl="{credits_bar}"           # just one bar
cmduse config set sl_colors=false              # strip ANSI
cmduse config set sl_ascii=true                # #--- bars instead of ━╱╱
```

Multi-line templates work (newlines allowed). Unknown placeholders are dropped. Wire into your shell prompt or tmux status:

```sh
# .zshrc / tmux status-right
status() { cmduse statusline 2>/dev/null; }
```

`CMD_API_KEY` env var overrides the stored key — point `cmduse` at any account without touching the credential opencode's store holds for the `commandcode` provider.

## Config

`~/.config/cmd-usage/config.json`:

```json
{
	"interval_secs": 5,
	"bar_width": 20,
	"burst_enabled": true,
	"burst_samples": 40,
	"notify_on_cap": true,
	"statusline_template": "{plan} {credits}/{cap} · 5h {5h_bar} · wk {wk_bar}",
	"statusline_colors": true,
	"statusline_ascii": false,
	"check_updates": true,
	"dismissed_update": null
}
```

CLI flags override config. `cmduse config set interval=<s> width=<n> burst_on=<bool> burst=<n> notify=<bool> sl=<tpl> sl_colors=<bool> sl_ascii=<bool> update_check=<bool> dismissed_update=<ver>`.

## Updates

Once per day (cache at `~/.cache/cmd-usage/last-check`) the dashboard checks crates.io; when a newer `cmd-usage` exists it shows a boxed notice inside the watch frame (stderr for `-1`). The cached version is replayed every run, so the reminder persists until you upgrade. Dismiss or disable:

```sh
cmduse --dismiss-update              # hide this version until a newer one
cmduse config set update_check=false # never check
cmduse config set dismissed_update=<ver>
```

## Data sources

- **Dashboard / daily / hourly / statusline**: Command Code API with your account key. Daily and hourly cover **every harness** that used the key (CLI, Provider API, other agents). With no key to resolve, `daily` falls back to the local CLI logs — the same data `--local` gives — rather than failing.
- **model / session / daily --local**: local session logs at `~/.commandcode/projects` — offline, but only what the CLI recorded. The `pi` and `dsh` session logs are read too, counting only their calls on a `command-code*` provider, so a harness other than the CLI still shows up (their roots are `~/.pi/agent/sessions` and `~/.dsh/sessions`, override with `PI_SESSIONS_DIR` / `DSH_SESSIONS_DIR`). opencode's store is read too, for turns on a Command Code provider. `model`/`session` are all-time unless given `--days N` or `--since <ISO>`; the usage API has no per-model split, so local logs are the only per-model source. `--rows N` trims any report table — `daily`, `hourly`, `model` and `session` — to its newest `N` rows and ends it with `… N more` when it withheld any (`0` = every row, the default for a report); it never touches `--json`/`--csv`, which always carry every row.

## Requirements

Keyed on a Command Code account — either one connected through opencode (v2 keeps provider credentials in its store's `credential` table, and `cmduse` reads the `commandcode` entry, active row first) or the official CLI's `~/.commandcode/auth.json` (run `cmd login` if neither exists), or set `CMD_API_KEY`. A key the API answers 401 for is skipped for the next candidate, so a login superseded by a re-connect does not read as a broken dashboard.

## How it works

### ocuse — OpenCode Go/Zen (same crate, second binary)

The same crate ships `ocuse`, which tracks **OpenCode Go** (the Go subscription) and **OpenCode Zen** (pay-as-you-go) at full command/flag parity with `cmduse` — same subcommands, same `--json`/`--csv`, same config keys, same update check and cap notification. The two share one front-end (`cli.rs` parses both binaries' argv, `config.rs` owns both config files) and `cmduse`'s render/watch/sparkline helpers; only the data source and the flags it forces differ (`--plan`/`--window`/`--period-start`/`--infer-anniversary`/`--db`/`--no-api`/`--no-catalog`/`--cache` are ocuse-only, `--local` is cmduse-only). `--verbose` is shared by all five.

```sh
ocuse                        # watch: live frame (colour, gauges, spend-burst sparkline)
ocuse -1                     # one-shot dashboard
ocuse -1 --verbose           # full legacy layout: window rows, TOP 3, gauges
ocuse -1 --json              # one-shot, machine-readable
ocuse daily [--days N] [--json|--csv] [--tz ±HH:MM]
ocuse hourly [--hours N] [--json|--csv] [--tz ±HH:MM]
ocuse model [id] [--days N | --since ISO] [--json|--csv]
ocuse session [--since ISO] [--json|--csv]
ocuse models [--gated] [--json]   # the Go catalogue for the selected plan
ocuse plans [--json]              # every plan's limits, rates and window shares
ocuse statusline [--json]         # compact one-liner, or its numbers as JSON
ocuse mcp                    # MCP stdio server (usage/plans/models/daily/hourly/session/model)
```

The dashboard's default is deliberately short and ranks the numbers by what they are. One header line names the billing period and its end date; the next line is the console's own meter alone, `89% of limit used · resets in 13d 5h`, the vendor's figure that actually gates and the only unqualified percentage. One dim line below carries only the shorter windows, `5h 3% (reset 2h 31m) · wk 59% (reset 3d)`, each with the endpoint's own reset instant; the month is the headline already, with its own reset, and is never printed twice. Everything computed from the local store is reference: one row per model that spent, with its spend, published limit and a `USE` share. The endpoint publishes no per-model meter, so none is invented. Models with no published limit show spend and leave limit and use blank. Only real warnings get a dim line: a baked/stale catalogue, a cap change inside the period, or a usage-API error. `--verbose` restores the original full layout byte-for-byte (window rows, TOP 3, bars, pace, both percentages and the column legends) and is shared by all five binaries. A gap between the console's figure and this store's spend is printed as a discrepancy with both numbers, never diagnosed as a cap change from the gap alone; only a change the store actually sampled is stated as fact.

Two upstream facts shape it: OpenCode Go **does** have a usage API (the console's own source), and Go's allowance is **per model** — each model has a monthly dollar limit with windows of 5h = 20%, weekly = 50%, monthly = 100%. So `ocuse` reads **`GET https://opencode.ai/zen/go/v1/usage`** with the Go key (`OCUSE_API_KEY`, `OPENCODE_API_KEY`, else the live credential opencode itself is using — `credential` in `opencode.db`, which is where v2 and `/connect` write it, with the legacy `~/.local/share/opencode/auth.json` as the fallback for a v1 install) for the three account meters — `rolling` (5-hour), `weekly`, `monthly`, each a percent and a reset instant, exactly what `opencode.ai/console` prints — and reports its own local usage from `opencode.db` (providers `opencode-go` and `opencode`, which record real `cost`) against a catalogue of token rates and per-model limits for everything the endpoint cannot give: the per-model table, `daily`/`hourly`/`session`, tokens. That catalogue is **fetched live** from `GET https://opencode.ai/zen/go/v1/models` (no key; 8s timeout, one retry on a transport fault), cached 6h under `~/.cache/cmduse/` (`CMDUSE_CACHE_DIR` moves it, `--cache 30s|15m|6h|1d|0` sets the TTL, `0` disabling the cache), and only falls back to the copy baked into the binary from `core/zen.json` (regenerated with `bun scripts/extract-zen.ts`) when the endpoint and the cache both fail — `--no-catalog` forces that baked copy for offline use. Which one answered is never silent: the dashboard's `catalogue:` line, `-1 --json`'s `catalog` object, `statusline --json`'s `catalogSource`/`catalogAt`/`catalogAgeSecs`, the `{catalog}` statusline placeholder and the headers of `plans`/`models` all name `live`, `cache, 3h old` or `builtin`, with the fetch/generation time and, on a fallback, why the fetch failed. The endpoint carries the plan allowances too (`go.monthly_usage`, so every plan it publishes is listed, `go-teams` included), the token rates, the peak multiplier and model membership; each plan's $/month price and the 5h/weekly/monthly window split are the docs' and stay from the baked copy, as does the Zen pay-as-you-go table (a second endpoint). The endpoint's figures win wherever both exist, because the server's windows are not reproducible locally: its 5-hour window is a _block_ that resets at its own instant, its week is anchored to Monday 00:00 UTC, its month is the subscription anniversary, and it meters with its own price basis (fitted from real rows, opencode's recorded `cost` sits below it). The local half is not opencode's store alone: `pi` (`~/.pi/agent/sessions`) and `dsh` (`~/.dsh/sessions`, zstd-compressed) run on `opencode-go` too and record a provider, model and token count per call, so their rows are read and counted, and the header names every client it read (`from …/opencode.db + pi, dsh`); both are opt-out-free and additive — override the roots with `PI_SESSIONS_DIR` / `DSH_SESSIONS_DIR`, and `--json` carries the list as `clients`. No key, no network, or `--no-api` leaves the windows as a **local estimate**, and the dashboard labels them that way. Go comes in **three plans** — Go ($10/mo), Go Plus ($40/mo) and Go Teams ($20/member/mo, 2-member minimum) — that share the token prices but grant different per-model limits; neither the store nor the endpoint names your plan, so `ocuse` selects it with `--plan go|go-plus|go-teams` (default `go`). `ocuse models` lists that catalogue for the plan (`--gated` keeps only the models the plan grants); `ocuse models --json` is one object per line, like `cmduse models --json`.

The billing period comes from the endpoint's own monthly reset instant (the anniversary — hence the dashboard's `Go billing month` label); without it the default is the calendar month, `--period-start YYYY-MM-DD` pins a real one, `--window all|<n>d` reports other ranges, `--since <ISO-8601>` pins an exact instant for `model`/`session`, and `--tz` shifts day/hour buckets. `--days` (default 120; `-l` and `--last` are aliases) bounds the read window; `hourly` uses `--hours` (default 24, max 168). `ocuse -1 --json` carries the period bounds in epoch milliseconds — `periodStart` (with the alias `periodStartAt`) and `periodEndAt`, the resolved end of the period (`null` for `--window all`, whose range has no boundary), whose display date is `periodEnd` — plus `summary`, the period's own aggregate (`{cost, requests, tokens}`, the same figures as `totals.month`), the per-model `models`, an `account` object with the three meters (`{status, percent, resetsAt}` each, `null` when the endpoint did not answer) and an `accountError` string naming why it is null when that is worth saying (`HTTP 401 api_key_expired`, `no Go key`, a transport fault — `null` when the endpoint answered, and for `--no-api`, where the missing meters are a deliberate choice). It also carries `catalog` (`{source, at, ageSecs, error}`): which catalogue priced the limits — `live`, `cache` or `builtin` — when it was fetched or generated, and why a fetch failed. The dashboard prints that reason under the `GO` heading, because "estimated locally" on its own cannot tell a missing key from an expired one, and only the expired one is something to act on (re-login does not renew it: create a new key in the OpenCode console). The dashboard names that end date on its `period:` line, splits period tokens `in / out`, and — when the endpoint answered — ends the line with the monthly share. When cap history is available that share is a **time-weighted blend**: the allowance actually in force is averaged over the elapsed part of the window, so a $80 limit raised to $100 a third of the way in yields ~$93.33 and $70 spent reads **75% used**, not 70%. No dollar cap is printed beside the blend, because a blend has no single denominator. A fresh install has no cap history, so the endpoint's own figure is the headline and the line says `(server)`. Cap changes are sampled on each catalogue load from a history file at `~/.cache/cmduse/ocuse-cap-history.json` (`$CMDUSE_CACHE_DIR` moves it); a first run only establishes a baseline, a baked-seed load never writes, and recorded changes are never rewritten.

The current-cap figure is always filled from the **published catalogue limit of the model actually used**, never from history, so it is present even on a fresh install: `$69.87 of $100 (69.9%) — current cap, not the period blend`. When history sampled a move inside the period, one dim line names it (`allowance raised $80 → $100 during this period`). With no history, a gap between the server's figure and today's cap is itself evidence the basis moved: the output says `the allowance changed during this period (DeepSeek V4.1 Flash); the server meters 76%, today's cap implies 69.9%`, naming the model only when one accounts for nearly all the spend, and never inventing the unsampled old cap. The JSON adds `account.monthly.percentSource` (`"blended"` or `"server"`), `serverPercent` (the endpoint's number, carried unchanged), `currentCap`, `currentCapPercent`, an optional `note` for either kind of disagreement, and a top-level `capChanges: [{model, from, to, at}]`. The `{month_pct}` statusline placeholder, `statusline --json`'s `month_pct` and `month_pct_source`, and the dashboard all carry the same blend — the server's figure when no blend was computed, `null` without an account. No dollar/percent pair is ever produced by dividing spend by a percentage — that would invent a ceiling the source never published. cmduse's `Success N%` is absent: opencode's own store records no per-request success/error signal.

`ocuse` renders with `cmduse`'s own presentation: the same palette, the same severity-coloured gauges (green &lt;70%, yellow 70–90%, red ≥90%), the same in-place watch redraw (`cmduse`'s `redraw_frame`, so a shrinking frame never scrolls), and the same spend-burst sparkline. Both watch loop and gauges go through the shared frame renderer rather than a second copy. Every subcommand takes the colour flag, `daily`, `hourly`, `session`, `model`, `models`, `plans` and `statusline` included (bold headings, dim secondary text, cyan figures, an over-cap window _or_ model flagged `LIMIT EXCEEDED`, and, with `--verbose`, a `TOP 3 MODELS` block stating each of the period's biggest models' spend and share of period spend beside its tokens and share of all tokens). With the account meters in play each window row carries this store's own spend beside the server's share of the limit (`$28.00 · 55% of limit`), priced on the documented peak/off-peak schedule (opencode records the off-peak sheet for every turn, so its recorded cost reads ~40% under the console on peak-heavy days and is not what the rows use), keeping the elapsed share measured against the server's own resets, an `on pace to hit cap in …` ETA, and the monthly window's `$X by now` pro-rata figure. Each dollar/percent pair divides against the **published** per-model cap and its 20/50/100% window shares: a ceiling is never reverse-solved from a percentage (`spend / share` offered `$40` against a documented `$80` allowance, and the summed per-model limits were the old `$215`). Pace and the monthly `$X by now` use the published cap, or the time-weighted allowance when cap history sampled a move, and abstain entirely when no allowance is published. Each model's own limit, and its spend against it, stay in the table below. The _per-model_ `5H`/`WK` columns in the table stay local rolling windows and the dashboard says so. `statusline`'s `{five_hour_pct}`/`{weekly_pct}`/`{month_pct}` (and their `_bar` forms) resolve to the account's shares when it answers and to a dash without it, while money placeholders stay local. `--plain`, `NO_COLOR` and a piped stdout drop colour and gauges; scripted output stays escape-free, and `--json`/`--csv` are never coloured.

Config lives at `~/.config/ocuse/config.json` with the same keys as cmduse's: `interval_secs`, `bar_width`, `burst_enabled`, `burst_samples`, `notify_on_cap`, `statusline_template`, `statusline_colors`, `statusline_ascii`, `check_updates`, `dismissed_update`. The live frame refreshes every **5s**, like `cmduse`'s — `interval_secs` (or `-i`) is the knob. Set with `ocuse config set interval=<s> width=<n> burst_on=<bool> burst=<n> notify=<bool> sl=<tpl> sl_colors=<bool> sl_ascii=<bool> update_check=<bool> dismissed_update=<ver>`. The statusline template placeholders: `{plan}` `{period}` `{month}` `{month_pct}` `{month_bar}` `{five_hour}` `{five_hour_pct}` `{five_hour_bar}` (aliases `{5h}` `{5h_pct}` `{5h_bar}`), `{weekly}` `{weekly_pct}` `{weekly_bar}` (aliases `{wk}` `{wk_pct}` `{wk_bar}`), `{catalog}` (the catalogue in force: `live`, `cache, 3h old`, `builtin`) and `{models}` (top model by period spend).

### arkuse — Volcengine ARK Agent Plan (same crate, third binary)

The same crate ships `arkuse`, which tracks a **Volcengine ARK Agent Plan** at the same command/flag parity as `cmduse` and `ocuse` — every subcommand, `--json`/`--csv`, the same watch frame, config keys, update check, cap notification and MCP server. ARK is metered in **AFP**, the plan's own unit, not in dollars: `AFP = (input + cache_read + output) × coefficient / 10,000`, one AFP is ¥0.002 at every tier. Cache reads are billed, and `reasoning` is _not_ added again because it already sits inside `output`. Model coefficients, tier gates and the promo dates that halve them live in hand-maintained `core/ark.json` (the publisher documents them as prose, so there is no machine-readable source to extract from).

```sh
arkuse                       # watch: live frame (meters, gauges, model block)
arkuse -1                    # one-shot dashboard
arkuse -1 --verbose          # full legacy layout: meters, TOP 3, gauges
arkuse -1 --json             # one-shot, machine-readable
arkuse daily [--days N] [--json|--csv] [--tz ±HH:MM]
arkuse hourly [--hours N] [--json|--csv] [--tz ±HH:MM]
arkuse model [id] [--days N | --since ISO] [--json|--csv]
arkuse session [--since ISO] [--json|--csv]
arkuse models [--gated] [--json]   # the ARK catalogue, coefficient in force today
arkuse plans [--json]              # personal tiers, AFP quotas, window shares
arkuse statusline [--json]
arkuse mcp                   # MCP stdio server (usage/plans/models/daily/hourly/session/model)
```

The default dashboard puts the control plane's own monthly percentage on the
line under the header (`53% of limit used · resets in …`), unqualified and only
once. One dim line below carries only the shorter windows the control plane
published — 5h and weekly, plus the daily one only for a workload that has it —
each with its own reset instant; the month stays in the headline. With no
arkcli profile there are no server meters: the windows line then carries this
store's own cut, `5h 28.5% · wk 12.4% (local estimate)`, and a window this
machine has no turns in prints `—` rather than `0.0%` — an empty cut of this
store is not an empty window on the plan. With neither a meter nor a turn there
is no percentage at all (`5h — · wk —`), and the `usage API:` line below names
the missing profile once. The rows below are this machine's AFP. Only columns this source can fill
are printed: ARK caps the plan, not a model, so there is no per-model
`LIMIT`/`LOCAL` block and no footnote explaining one, and no account-vs-local
gap line either. `--verbose` restores the original full frame byte-for-byte.

Two sources, and the split matters. The **control plane** (`arkcli usage plan --profile <name>`, which `arkuse` shells out to so `arkcli` keeps owning the credential chain) returns the plan's own 5-hour / daily / weekly / monthly meters with their reset instants — the only figures that see every machine and every harness on the subscription. This store (`opencode.db`, provider `agent-plan` only) supplies the per-model attribution and the local estimate; `pi` and `dsh` session logs are read too, and only their `agent-plan` rows count, so the local half covers every client on this machine rather than opencode alone. Where both exist the meter wins for the window rows and the local AFP is printed beside it, labelled `local`; with no profile, no `arkcli`, or `--no-api`, the shorter windows (5-hour and weekly, plus daily where the tier publishes one) are derived from this store's own rows against the plan's published split (5-hour 10%, daily 50%, weekly 35%, monthly 100% of its AFP), marked `(local estimate)` once for the line and carrying no reset — and a window this machine has no rows in prints `—`, never `0.0%`, because an empty cut of this store is not an empty window on the plan. With no meter and no rows at all, no percentage is printed. The month stays the headline above it and the `usage API:` line gives the one reason. `-1 --json` names the same three states with `meterSource` (`server` | `local` | `none`) and, per window, `basis` with `percent: null` when nothing was measured. The server's windows are not reproducible locally: the 5-hour window is a _block_ with its own reset, the week is anchored to Monday 00:00, and the month is the subscription anniversary — so `arkuse` cuts this store's rows at `reset − window` rather than a rolling `now − window`, and prints dates in the server's own offset. A window the control plane reports without figures (a just-reset block comes back as `total` + `percent` only) is derived rather than rejected, and its countdown falls back to the oldest row still inside the cut. A text-only workload has **no daily window** (only media/Harness items do), so that row simply does not appear.

`--plan small|medium|large|max` selects the ARK tier (default: the profile's own `plan_tier`, else `medium`); `--profile <name>` names the `arkcli` profile (default `$ARKUSE_PROFILE`, else the first `agent-plan` profile), and `--db` overrides the store. The billing period comes from the meter's monthly reset; without it the default is the calendar month, with `--period-start`, `--window all|<n>d` and `--since` as in `ocuse`. `--no-api` skips `arkcli` entirely, so the tier then comes from `--plan` (or the catalogue default) and no profile is resolved.

ARK limits the **plan**, not any one model, so `notify_on_cap` fires per window meter (5-hour / weekly / monthly), and the model block shows a `TOP 3 MODELS` split — each model's month AFP and its share of period AFP, then its tokens and their share of all tokens — instead of a per-model allowance ARK does not have; the table below carries no share of its own. The plan's own semantics are surfaced where they matter: no downgrade, the monthly quota is pro-rated on upgrade while the 5-hour and weekly windows reset to the new tier immediately, and plain API calls against the plan base URL are forbidden (ban risk) — the catalogue's `notes` carry these in `arkuse plans`. `arkuse plans` also lists the enterprise seat prices; their AFP is metered per seat and the personal usage API does not expose it, so only prices are shown.

Config lives at `~/.config/arkuse/config.json` with cmduse's keys (`interval_secs`, `bar_width`, `burst_enabled`, `burst_samples`, `notify_on_cap`, `statusline_template`, `statusline_colors`, `statusline_ascii`, `check_updates`, `dismissed_update`). The live frame refreshes every **5s** like the other two — each refresh is an `arkcli` control-plane round trip, so raise `interval_secs` (or pass `-i`) if that feels heavy on your machine. `arkuse daily|hourly|session|model --csv` use the repo's shared columns with `afp` in place of `cost_usd` (`afp` counts every token the coefficient prices, cache reads included).

### oduse — OpenDesign (same crate, fourth binary)

The same crate ships `oduse`, which tracks an **OpenDesign** subscription at the same command/flag parity as `cmduse`, `ocuse` and `arkuse` — every subcommand, `--json`/`--csv`, the same watch frame, config keys, update check, cap notification and MCP server. It reads **two stores**, because a plan is spent wherever its models are called: the **Open Design desktop app's own SQLite store** (each completed assistant message carries an `events_json` array whose `status`/`model` and `usage` events give the model and the turn's input/output tokens) and `opencode.db`, filtered to providers whose id starts with `open-design` (`open-design`, `open-design-tmp`, and any future rename) through the same reader `ocuse` uses. The dashboard names every store it read (`(app + opencode)` in the header) and says one dim line when a store is absent, never an error.

```sh
oduse                        # watch: live frame (windows, wallet, model block)
oduse -1                     # one-shot dashboard
oduse -1 --verbose           # full legacy layout: windows, wallet, gauges
oduse -1 --json              # one-shot, machine-readable
oduse -1 --cache 30m         # override the 6h price-list cache TTL (0 = off)
oduse -1 --no-catalog        # skip the live price list; price from the baked seed
oduse daily [--days N] [--json|--csv] [--tz ±HH:MM]
oduse hourly [--hours N] [--json|--csv] [--tz ±HH:MM]
oduse model [id] [--days N | --since ISO] [--json|--csv]
oduse session [--since ISO] [--json|--csv]
oduse models [--json]        # multipliers and $/1M rates for the selected plan
oduse plans [--json]         # all four plans: prices, caps, concurrency, rates
oduse statusline [--json]
oduse mcp                    # MCP stdio server (usage/plans/models/daily/hourly/session/model)
```

The default dashboard leads with the account's **real** 5-hour window
(`55.4% of 5-hour credits used · resets in 1m`). No cookie is needed for that: the
desktop app ships a Vela CLI that already holds the signed-in account, and `oduse`
runs `vela billing preflight --workspace-id <ws> --format json`, whose
`codingPlan.windows[]` is the same 5-hour and 7-day block the console draws, with
the server's own `usedCredits` / `limitCredits` / `resetsAt`. A console session
cookie reaches the same two windows through
`GET …/workspaces/{ws}/billing/snapshot` and is used when the CLI cannot answer.
Only when neither answers does the line print this store's own cut as a named
local estimate — never a fabricated percentage. One dim line around the windows
names which route produced them (`account snapshot (vela)`, `account snapshot`, or
`local estimate`), the same word `--json`'s `meterSource` carries. A **transient
failure never changes the number on screen**: a 5-second timeout on the child
process is a missed sample, not a different measurement, so the last good server
reading is held and marked `vela stale` (and `snapshot.stale` in `--json`) with
the reason; only a run with no previous answer falls back to the estimate, and
that one names why. Go
gets a 5-hour, a 7-day and a monthly cell; Plus, Pro and Max publish only the
7-day and monthly caps, so they get exactly those two and no 5-hour cell at all
(absent, never a `—` and never a footnote). A window with no reading — no store
rows inside it — prints nothing, not `0%`. A snapshot meter carries its own
server reset; a local cut carries none, so no countdown is invented, and one
`(local estimate)` marker covers the whole line. When the models used draw on a
cap set other than the plan's own (Go's `Flash` $10/$30/$120 versus `Eco`
$18/$55/$220), the line names it once (`Flash caps`) so no percentage divides by
an ambiguous pool; `--verbose` keeps the full `Eco would be $…` comparison per
row. Only columns the source can fill are printed: caps are per model class, so
there is no per-model `LIMIT`/`LOCAL` block and no footnote explaining one, and
no account-vs-local gap line either. `--verbose` restores the original full frame
byte-for-byte.

Two upstream facts shape it. The account's window figures are **real, not estimated**: the desktop app bundles a Vela CLI that owns the sign-in, and `vela billing preflight --workspace-id <ws> --format json` answers `codingPlan.windows[]` — each entry carrying `durationSeconds`, `usedCredits`, `limitCredits`, `remainingCredits`, `resetMode`, `windowStart` and `resetsAt` as **decimal strings**. Windows are matched by `durationSeconds` (18,000 → 5-hour, 604,800 → weekly, a 28–31-day span → monthly), never by array position, and a block that has not opened (`resetMode: "activity_triggered"` with `resetsAt: null`) renders as `not started yet` with its full limit available, never as 0% spent. The binary resolves as `$OD_VELA_BIN`, then `$VELA_BIN`, then `vela` on `PATH`, then the copy the app bundles at `/Applications/Open Design.app/Contents/Resources/open-design/bin/vela`. The workspace id is resolved **before** the call, since `vela billing preflight` refuses without one: `--workspace <id>`, then `$OD_WORKSPACE`, then the app store's most recently updated `workspace_projects.workspace_id`, then `vela team-projects list`. A missing id is never silent — the windows fall back to the local cut and one line names `no workspace id: pass --workspace <id>, set OD_WORKSPACE, or open the app once`; a `403 workspace_forbidden` is reported as `workspace not accessible (<id>)`, distinct from a missing binary and never retried. A transient child-process timeout does not swap the figure: the last good server reading is held, marked `stale` with its reason, so a watch frame cannot flicker between the server's percentage and this store's. The meter is resolved once per render, so the frame and `--json` in one run cannot disagree. `vela billing summary --format json` (no workspace needed) supplies the tier and the plan's own billing period, so the month boundary and its reset are the plan's rather than this machine's calendar guess. None of that needs a cookie. It also means the **server's** limits win: 50,000 credits is $5 per 5-hour and 150,000 is $15 weekly at 10,000 credits/USD, not the documented `$18 / $55` — those stay the fallback only. Second, the app also serves a **wallet balance** from its **local daemon** (a balance, not a window meter, so it prints beside the windows rather than replacing them). Rates come from Open Design's own published price list (`GET https://amr-api.open-design.ai/api/v1/public/model-prices` — public: no key, no cookie, no account), fetched **at run time** and cached on disk at `~/.cache/cmduse/od-model-prices.json` (`$CMDUSE_CACHE_DIR` moves the directory) for **6 hours**; `--cache <dur>` overrides that TTL (`--cache 0` disables the cache) and `--no-catalog` skips the list and its cache entirely. `core/od.json` is the **offline seed**: it answers when the fetch and the cache both fail, and it is the only source for plan caps, model labels and **credit multipliers** — the price list publishes none of those, so the two halves are merged field by field. A payload is written to the cache only after it parses to at least one row (an empty answer is never persisted, so it cannot poison every run inside the TTL), a transport error gets one retry while a 4xx does not, and a model the price list adds but the baked table has no multiplier for is counted on the provenance line rather than listed at an invented 1×. Credits are `list-price $ × the model's multiplier`, the plan's own unit.

Where that table came from is always printed, never inferred: the frame carries a dim `catalogue: live · 46 rows live` line (or `cache, 3h old`, or `builtin · offline seed 2026-11-17, live list not used (<reason>)`), `-1 --json` carries a `catalog` object (`source`, `at`, `ageSecs`, `rowsLive`, `rowsUnlisted`, `ratesFrom`, `multipliersFrom`, `error`), `statusline --json` carries `catalogSource`, `catalogAt` and `catalogAgeSecs`, `plans --json` carries the same `catalog` object, and each model row in `plans --json`/`models --json` says `ratesFrom: "price-list" | "builtin"` beside `multiplierFrom: "builtin"`. A fallback therefore never reads as fresh, and `{catalog}` is available as a statusline placeholder.

**Cache reads are priced, and they are most of the bill.** `opencode.db` records `tokens.cache.read` (and `.write`), which is 98% of the token mass on a cache-heavy agent run, so a zero there would read as a free model. `core/od.json` carries each model's published `cacheRead` (and `cacheWrite` where the list publishes it) as the offline seed of the rate the live price list supplies; the rate is never taken from `core/zen.json`'s row for a sibling id. A row the list does not carry falls back to its own **input** rate, flagged, and the footer says how many turns did. A model with a published `longContext` tier (`inputTokensAbove`) switches **all four** rates — input, output, cache read and cache write — for the whole turn once its fresh `input` crosses the threshold; the store's `cache_read` is a disjoint counter and cannot decide the tier. `price`/`credits` take no token count, so they stay on the flat rate. `reasoning` is **not** added to `output` — opencode bills it inside `output` already, and this catalogue has no reasoning rate — and a recorded `cost` is only the fallback for a model the catalogue has never seen, because opencode cannot price this provider (1405 of 1419 rows on the reference machine carry `cost: 0`). A proxied turn visible from both stores is counted **once**, joined on `agent_sessions.session_id` ⇄ `session_message.session_id` — never on token counts — and opencode's copy wins, since it carries the cache counters.

Plans are `go` ($10/mo, $220 monthly, $55 weekly, $18 per 5 hours, 10 concurrent), `plus` ($20/mo, $310, $74, no 5-hour cap, $20 plan-model credits, 20 concurrent), `pro` ($100/mo, $480, $90, $120 credits, 30) and `max` ($200/mo, $900, $150, $300 credits, 50). Those are the plan's **default** caps. Design Plan caps are **per model class** on Go: DeepSeek V4.1 Flash Eco draws the plan's $220/$55/$18 set, while the original DeepSeek V4.1 Flash gets **$120/mo, $30/week, $10/5h**. A window holding both is capped by the **stricter** set and the row says so (`$3.20 · 2.7% of $120.00 (Flash caps; Eco would be $220.00)`); no turn is charged against the looser pool by accident. `plans --json` carries `defaultCapLabel` and `capOverrides[]`, and `models --json` carries each model's own `capSet`/cap fields, so a consumer never assumes one pool per plan. A cap a plan does not publish prints as **absent**, never as zero — only Go has a 5-hour window.

The desktop store path defaults to `~/Library/Application Support/Open Design/namespaces/release-stable/data/app.sqlite` — the namespace directory is version-suffixed, so `oduse` falls back to the most recently written `namespaces/*/data/app.sqlite`, and `--db` / `$OD_DB` override it. The harness store defaults to `$OD_OPENCODE_DB`, then `$OPENCODE_DB`, then `~/.local/share/opencode/opencode.db`; it has no CLI flag of its own because `--db` is the app's store, and its absence is one line on the report rather than an error. The 5-hour and 7-day readings are the account's own whenever either server route answers (see above); only the month is always this machine's own cut, and the rolling cuts stay as the labelled fallback. The wallet has two routes, and `--json` names the one that answered in `walletSource` (`"api"`, `"daemon"` or `null`). Preferred is the account's own figure: `GET https://amr-api.open-design.ai/api/v1/wallet/balance` (`$OD_API_URL` overrides the host), authenticated by a **console session cookie** — not the model API key. Supply the cookie yourself in `OD_SESSION` or `OD_SESSION_COOKIE`, or point `--session-cookie <path>` at a file you created mode `0600`; `oduse` never reads a cookie from a browser, never logs its value, and refuses a file other users can read. A cookie expires: when it dies the frame says `wallet: api HTTP 401 (session cookie expired or invalid)` and you refresh it by signing in to the console again. The response's `balanceUsd` is a decimal **string** (`"1.0000"`); `expiresAt` and `updatedAt` ride through to `--json` and the expiry date appears on the frame line. A non-200 or an unparseable body is a named failure, never a zero. When no credential is set, **no HTTP request is made at all** and the old route stands: the app's local daemon at `GET http://127.0.0.1:7456/api/integrations/vela/wallet` (`$OD_BIND_HOST` / `$OD_PORT`, or a whole `$OD_DAEMON_URL`), with no credential of its own — the daemon owns the control key, and `oduse` only ever talks to localhost there. A supplied-but-failing cookie falls back to the daemon, and if both fail both reasons are named. Every route is strictly optional: the app is usually closed, so a closed daemon is one line (`wallet: daemon not running at …`), never an error and never a hang (300 ms daemon, 2 s API), and `--no-wallet` skips both entirely. A refusal the daemon reports itself (`unauthorized`, an expired control key) keeps its own words on the same line. The Monthly row prints `window N% elapsed · $M by now` only for a period the plan anchors — a pinned `--period-start`, an explicit `--since`, `--infer-anniversary`, or the billing period `vela billing summary` reports; the default calendar month is not the plan cycle (the 7-day window resets at subscription), so that row reads `no period anchor` instead of inventing a share of an unrelated span.

When that session cookie is present, `oduse` also fetches `GET https://amr-api.open-design.ai/api/v1/workspaces/current/billing/snapshot` (`$OD_WORKSPACE` substitutes a workspace id, `$OD_API_URL` the host) — the fallback route when the bundled CLI cannot answer. One request returns the plan, the wallet and both `designPlanWindows`, and **those windows win over the local estimates**: the frame prints `$4.59 used of $5.00 · 8.3% left · 4149/50000 credits · resets 14:21Z`, with the reset instant taken from the server's `resetsAt` — never from a local `now − 5h` cut or a guessed subscription anchor. A **credit is $0.0001** — confirmed twice on the wire: the console ledger (`listChargedUsd 0.0043` ↔ `listChargeCredits 43`) and the Vela CLI's own `creditsPerUsd: 10000`. The 50,000 / 150,000 windows are therefore $5 / $15, which is the published $18 / $55 at Eco's 0.27 rather than the Flash figures; both the raw credits and the dollars are shown, neither silently converted. The Monthly row has no window equivalent on Go and stays local (a plan that publishes a monthly policy gets a server row instead). `--json` keeps every existing key and adds `meterSource` (`"vela"`, `"snapshot"` or `"local"`), a `snapshot` object (`source`, `creditToUsd`, plan, period, balance, and each window's raw credits, dollars, `leftPct`, `windowStart` and `resetsAt`) and `snapshotError`. With no route answering there is no request at all and one dim line reads `windows: local estimate — no session cookie`; a 401/403/404, a hang, a missing binary or a malformed body names the reason and falls back to the local windows, never a zero and never an error.

Config lives at `~/.config/oduse/config.json` with cmduse's keys (`interval_secs`, `bar_width`, `burst_enabled`, `burst_samples`, `notify_on_cap`, `statusline_template`, `statusline_colors`, `statusline_ascii`, `check_updates`, `dismissed_update`). The live frame refreshes every **5s** like the other four. Statusline placeholders: `{plan}` `{period}` `{month}` `{month_pct}` `{month_bar}` `{five_hour}` `{five_hour_pct}` `{five_hour_bar}` (aliases `{5h}` `{5h_pct}` `{5h_bar}`), `{weekly}` `{weekly_pct}` `{weekly_bar}` (aliases `{wk}` `{wk_pct}` `{wk_bar}`), `{wallet}`, `{models}` and `{catalog}` (where the price table came from: `live`, `cache, 3h old`, or `builtin`). `--gated` is refused here: OpenDesign prices models differently per plan and never restricts which ones a plan may call, so a filter would invent a restriction the source does not have.

### quse — Qwen Cloud Token Plan (same crate, fifth binary)

The same crate ships `quse`, which tracks a **Qwen Cloud Token Plan** (Individual) at the same command/flag parity as the other four — every subcommand, `--json`/`--csv`, the same watch frame, config keys, update check, cap notification and MCP server. Its unit is the plan's own **credit**: `400 credits per $1` of list-price usage (1 credit ≈ $0.0025), a ratio **derived** from the plan's worked example, not published, and labelled as derived wherever it prints.

```text
Qwen Cloud · Essential · ends 2027-01-02
29.5% of 45,000 credits used (13,257) · $33.14 of $112.50 used · resets in 26d 3h · server
5080 turns · 1658.0M tokens · local

Models
MODEL                    TURNS  TOKENS
deepseek-v4.1-flash-1017  5080 1658.0M
400 credits = $1 of list-price usage (derived from the plan's worked example)
```

```sh
quse                         # watch: live frame (server meter, local attribution)
quse -1                      # one-shot dashboard
quse -1 --verbose            # every model row instead of the trimmed block
quse -1 --json               # one-shot, machine-readable
quse daily [--days N] [--json|--csv] [--tz ±HH:MM]
quse hourly [--hours N] [--json|--csv] [--tz ±HH:MM]
quse model [id] [--days N | --since ISO] [--json|--csv]
quse session [--since ISO] [--json|--csv]
quse models                  # per-model rates and credits per 1M tokens
quse plans                   # the tier catalogue: credits, list and promo price
quse statusline [--json]
quse mcp                     # MCP stdio server (usage/plans/models/daily/hourly/session/model)
```

The plan has **one window**: the monthly quota, anchored on the subscription anniversary. The weekly quota was removed on 2026-09-22 and there has never been a 5-hour block, so no 5-hour or weekly cell is rendered and `--json` carries both as `null` — never `0`, which would claim an empty window. The headline is the server's own percentage read through `qwencloud subscription tokenplan status --format json` (`individual.tiers[0].usedPct`), printed verbatim with the credits and usage value it implies. The local figure below it is this machine's attribution — tokens from `opencode.db` (provider `qwencloud-token-plan-tmp`) plus the `pi`/`dsh` session logs — and it is labelled `local`, carries no percentage, and never sits where the server's meter lives. `usage summary` is deliberately not read: it queries the team product code and reports `subscribed: false` on a personal plan.

**A local dollar figure never shares the frame with the server's meter.** The model block prints tokens and turns only; the priced estimate exists solely in `--json` under `usdUpperBound`, labelled `upper bound (cache at input rate)`, because this provider publishes no cache rate for any of `deepseek-v4.1-flash-1017`, `qwen4-max` or `glm-5.3` — pricing cache reads at input several times overstates a cache-heavy account, and printing that beside the server's figure would read as a second measurement. `quse models` shows the same absence as a `CACHE` column reading `—` rather than `$0.00`. The local store never reports a cache write either — `tokens.cache.write` sits at `0` on every recorded row because the provider's API sends no such field — so `cacheWrite` is `null` in JSON and an empty CSV field, never `0`. `reasoning` is carried beside `output` and summed **once** at the output rate. DeepSeek V4.1 Flash halves both rates off-peak (`22:00–08:00 UTC+8`, the complement of the published `08:00–22:00` block); the other two have no peak pricing.

Tiers are `lite` (20,000 credits, $8 list / $3 promo), `essential` (45,000, $16 / $10), `standard` (80,000, $25 / $18) and `pro` (200,000, $51 / $43), listed by `quse plans`. The tier is `--plan` when given, else the server's own `specCode`, else `essential` — the server wins because a user who bought Pro must not see Essential's denominator. What was **actually paid** is not on this endpoint: only `qwencloud billing summary --format json` knows, and the package catalogue's price can disagree with the bill.

The period is the server's `individual.period` (`periodStart`/`periodEnd` in `--json`, each with its own epoch-ms form); with no answer it falls back to the calendar month and says `calendar (inferred)` on the header. `--period-start YYYY-MM-DD` pins a start, `--since <ISO>` pins an exact instant, and `--window all|<n>d` reprices other ranges. There is no `--profile`: the `qwencloud` CLI owns one signed-in account, and a refusal names `qwencloud auth login` rather than a profile to create. There is no `--infer-anniversary`: the anniversary comes from the server, not from history. `--gated`, `--cache <dur>` and `--no-cache` are accepted as documented no-ops — a Token Plan meters credits and gates no model, and its rates are baked in `core/qwen.json` with no cache to expire.

`-1 --json` keeps the family's keys and adds the plan's own: `source` is `qwencloud`, `meterSource` is `server` or `null` (with `meterError` naming the reason), `credits` carries `{used, total, perUsd}` from the server's percentage, `usd` carries `{used, cap, source: "server"}` — the same percentage read as usage value against `credits / 400` — and the locally priced estimate sits apart under `usdUpperBound` (`used`, `credits`, `label`, `conservative`, `source: "local estimate"`), never beside the server's as a peer. `planCost` carries `{listUsd, promoUsd, usageValue}`: what the subscription costs, a third dollar. `summary` carries only counts (`turns`, `tokens`, per-field counters), so a consumer reading it cannot mistake an estimate for a meter. `quse plans --json` emits `creditsPerUsd` with `creditsPerUsdDerived: true` and every tier; `quse models --json` emits each rate with `cacheUsdPerM: null` and `cachePricedAt: "input"`. Reports sort by spend, biggest first, and their CSV columns are `day|hour|session|model,requests,tokens_in,tokens_out,reasoning,cache_read,cache_write,cost_usd`.

Config lives at `~/.config/quse/config.json` with cmduse's keys (`interval_secs`, `bar_width`, `burst_enabled`, `burst_samples`, `notify_on_cap`, `statusline_template`, `statusline_colors`, `statusline_ascii`, `check_updates`, `dismissed_update`). `notify_on_cap` fires on the monthly meter, because that is the only window the plan has.

## Notes

- Window bars: green &lt;70%, yellow 70–90%, red ≥90%, plus `LIMIT EXCEEDED` flag.
- Report tables: `daily` shows cache read and cache write as their own columns; `hourly` does not — it is `Hour / Reqs / In / Out / Cost`, and its CSV carries the same four plus `hour`. `daily` is bucketed in UTC unless `--tz`, and `--local` honors `--tz`; token totals in the model/session `Tokens` column include both cache columns. `ocuse`'s `--csv` columns are `day|hour|model|session,requests,tokens_in,tokens_out,cache_read,cost_usd` — its aggregates carry no cache-write, so that column is deliberately absent.
- Spend-burst sparkline appears in watch mode after 2 refreshes (bars = $ spent between refreshes, ~3 min of history at 5s interval, capped at 40 samples; tall = burst, flat = idle).
- `ocuse`'s watch frame uses the same three pieces: `redraw_frame` parks the cursor on the frame's last line (its status/countdown line), the sparkline tracks 5-hour spend deltas at 10s samples (capped at 60), and `Ink` carries `cmduse`'s palette as empty strings when colour is off.
- On Monthly caps: monthly pool is the plan total (e.g. $70 on GOAT). Docs describe per-model allowances, but the CLI and API meter one shared pool — verified empirically.

## Links

- [Source (GitHub)](https://github.com/JeffreyJYZ/cmdcode-tools/tree/main/cmduse)
- [crates.io: cmd-usage](https://crates.io/crates/cmd-usage)
- [MIT license](LICENSE-MIT)

### vuse — Vercel Token Pass (same crate, sixth binary)

The same crate ships `vuse`, which tracks a **Vercel Token Pass** at the same command/flag parity as `cmduse`, `ocuse`, `arkuse`, `oduse` and `quse` — every subcommand, `--json`/`--csv`, the same watch frame, config keys, update check, cap notification and MCP server.

```sh
vuse                        # watch: live frame (Token Pass meter, model block)
vuse -1                     # one-shot dashboard
vuse -1 --verbose           # full legacy layout
vuse -1 --json              # one-shot, machine-readable
vuse daily [--days N] [--json|--csv] [--tz ±HH:MM]
vuse hourly [--hours N] [--json|--csv] [--tz ±HH:MM]
vuse model [id] [--days N | --since ISO] [--json|--csv]
vuse session [--since ISO] [--json|--csv]
vuse models [--gated] [--json]   # the Token Pass featured model set
vuse plans [--json]              # both tiers and their published rates
vuse statusline [--json]
vuse mcp                     # MCP stdio server (usage/plans/models/daily/hourly/session/model)
```

Two tiers exist. **Token Pass** is $5 per month with a $5 monthly grant and a 5-hour window at 20% of the monthly grant. **Token Pass Plus** is $20 per month with a $20 monthly grant and no 5-hour window. The server `granted` value is the current period allowance in plan dollars (it may be prorated) and `remaining` is what is left. The 5-hour window is a block that starts on the first request.

Vercel Token Pass usage comes from `GET https://ai-gateway.vercel.sh/v1/credits` with a Token Pass-scoped key. `GET /v1/report` is unavailable on Token Pass keys (403), so vuse does not use it. `GET /v1/models` and `GET /v1/models/{creator}/{model}/endpoints` are public catalogue and provider endpoints; the Token Pass prices below come from the documented list-price table, not from `/v1/models` (DeepSeek differs there). No network fetch of the catalogue is required.

Credential rule (hard safety): only the Token Pass-scoped key may ever be used. Resolution order:

1. Env `VERCEL_TOKEN_PASS_API_KEY` if set and non-empty. No other env var is a credential source. Never read `AI_GATEWAY_API_KEY`, `VERCEL_AI_GATEWAY_API_KEY`, `VERCEL_OIDC_TOKEN`, or gateway-named vars.
2. `opencode.db` table `credential`: query read-only for `integration_id = 'vercel' AND active = 1 AND lower(label) LIKE '%token pass%'`, ordered by `time_updated DESC`, limit 1. Parse the `value` JSON object and take its `key` field. The active row labelled `Token Pass` is used. The inactive row labelled `Vercel AI Gateway` is the gateway key and must be ignored even if it ever becomes active without the Token Pass label.
3. If neither exists, return a clear error: no Token Pass credential found; refusing to use an AI Gateway key. Never fall back to another vercel credential row.

DB path uses the shared opencode path (`$OPENCODE_DB` or `~/.local/share/opencode/opencode.db`, same as `ocuse::db`).

Local attribution: `opencode.db` assistant rows with provider `vercel`, plus `pi` and `dsh` session logs filtered to provider `vercel`, priced with the documented Token Pass list prices and the selected plan's multiplier. Models outside the featured set (for example `reflection/beam-free`) are excluded. Cache write tokens are priced at the input rate. Reasoning tokens are billed at the output rate and counted with output for price but tracked separately in reports. Reports sort by estimated allowance spend descending, name as tiebreak. The local figure is an estimate; the server meter wins.

Published flat Token Pass list prices (USD per 1M tokens):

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

Equivalent full-month list-price coverage = plan price times multiplier (for example Token Pass GLM 5.3 $100, DeepSeek $50, GLM 5.4 $75, Kimi/Ergo/GLM Flash $25; Plus $200/$100/$150/$50).

`vuse -1 --json` carries the shared report envelope keys plus `source: "vercel-token-pass"`, `plan`, `planName`, `planCost`, `periodStart`/`periodStartAt`/`periodEnd`/`periodEndAt`, `meter` (null when no server reading), `meterError`, `meterSource`, `summary`, `models`, `providers` and `sources`. `statusline --json` carries the shared key set (`fiveHourSpent`/`fiveHourCap`, `weeklySpent`/`weeklyCap`, `monthSpent`/`monthCap`, plus `plan`, `source`, `period`, `periodEnd` and `model`), with the 5-hour window populated on Token Pass and null on Plus, and the weekly keys always null. `vuse plans --json` and `vuse models --json` follow the quse catalogue object shape. Reports `daily`/`hourly`/`model`/`session` use the shared `REPORT_*_KEYS` envelopes with `source: "vercel-token-pass"` and inner totals `{requests, tokensIn, tokensOut, reasoning, cacheRead, cacheWrite, costUsd, listCostUsd}`. MCP exposes the same seven tools as the other readers: `usage`, `plans`, `models`, `daily`, `hourly`, `session`, `model`.

Config lives at `~/.config/vuse/config.json` with the same keys as cmduse's (`interval_secs`, `bar_width`, `burst_enabled`, `burst_samples`, `notify_on_cap`, `statusline_template`, `statusline_colors`, `statusline_ascii`, `check_updates`, `dismissed_update`). The live frame refreshes every 5s. `--plan token-pass|token-pass-plus` overrides the tier; `--db <path>` points the local store; `--no-api` skips `/v1/credits`; `--window month|all|<n>d` sets the local report window; `--period-start YYYY-MM-DD` pins the period start; `--infer-anniversary` is refused (the server publishes the reset); `--profile` is refused; `--gated` is accepted as a no-op; `--cache`/`--no-cache` are accepted and only affect store scan memoisation (rates are baked). Shared flags (`-1`/`--once`, `--json`, `--csv`, `--plain`, `--tz`, `--days`, `--hours`, `--since`, `--rows`, `--width`, `--interval`, `--bar-width`, `--bursts`, `--verbose`, `--dismiss-update`, `config set`, `mcp`, `statusline`, `notify`, `daily`, `hourly`, `model`, `session`, `plans`, `models`) work as on the other readers.

The frame carries a monthly Token Pass allowance meter and, on Token Pass, a 5-hour window meter (idle prints a stated reason or `—`, never `0%`). There is no weekly row. The summary labels local attribution as a local estimate; the meter source note is included. Footnotes carry the monthly reset in UTC, the 5-hour reset in UTC, the local estimate note, and the separate AI Gateway balance when present. An error line appears only when there is something the reader can act on.
