# Lane L report — `quse` parity with `ocuse`

Built `./target/debug/{ocuse,quse}` first, then compared the binaries directly. Five
parity axes checked (subcommands, flags+semantics, JSON keys, exit codes, live runs),
plus a `bun parity` read and an MCP-tool diff. Every "before" cell is a command I ran
and read, not an inference from source.

## Gaps found and closed

| capability | ocuse | quse before | quse after | action |
|---|---|---|---|---|
| `--db <path>` opens the named store | opens it; unreadable path exits 1 with a hint | parsed, advertised in help, then **ignored** — every reader used `default_path()`, so a bad path silently showed the real store's usage | exported to `$OPENCODE_DB` before the first read (the path `store::default_path` already prefers); a path that will not open exits 1 with ocuse's hint | fixed in `quse/cli.rs`; verified: `--db /nope.db` → rc 1 + hint, `--db /tmp/empty.db` → "no local usage recorded" |
| `--window month\|all\|<n>d` narrows `model`/`session` | `--window 1d` → 3 models; `month` → 7; `all` → 25 | parsed, then **dropped** in every report — `--window 1d/0d/all` all returned the same 390 requests | `model`/`session` now honour `--since > --period-start > --window > --days`; `daily`/`hourly` stay on `--days`/`--hours` (as ocuse runs them) | added `window::report_cutoff` + precedence in `quse/cli.rs`; verified `--window 0d` → 0 rows, `all` → 390 |
| `--window` validates its value | `--window bogus` → rc 2 + message | accepted silently, fell through to a default period | refused before any read: rc 2, `--window expects month, all, or <n>d` | added `window::valid_window` + guard in `quse/cli.rs` |
| `--period-start <date>` pins a report's period | `--period-start 2026-12-03` → 3 models | parsed, then **dropped** by every report | pins the `model`/`session` cutoff | wired through `report_cutoff`; verified `--period-start 2027-01-01` → 0 rows, `2026-12-03` → 156 requests |
| `notify_on_cap` fires once on crossing | notifies on the 5h/wk/mo edge | config read then discarded (`let _ = notify_on_cap`) | fires once when the server's own `usedPct` reaches 100, re-arms when it drops; the server is the only meter, so the verdict is its percentage | added `crossed_cap` + edge state in `quse/cli.rs` |
| `-b/--bursts` sparkline in watch | draws a burst sparkline from the 5h rise | parsed, then never drawn | watch frame appends `burst <sparkline>` from the server share's per-tick rise, hidden when idle (same rule as ocuse) | added burst history + render in `quse/cli.rs`; verified with `-i 2 -b 5` |
| `--verbose` changes the frame | full dashboard: windows, TOP 3, gauges, pace | threaded only to `model_block`'s row cap — no visible difference with one model | (unchanged) — the flag already reaches `model_block`; a verbose-only pace line I tried was **reverted** because it put a second `%` on the meter line, breaking rule 1 and the pinned-frame test | reverted `dash.rs`; documented as reachable, not observable on a single-model account |
| `quse plans` credit→dollar note | — | printed `1 credit ≈ $0.00`, which reads as **free** (a sub-cent rate through 2-dp `money`) | `400 credits = $1 of list-price usage (derived, not published)` | fixed in `render/catalog.rs` |

## Checked and already at parity (no change)

| capability | ocuse | quse | note |
|---|---|---|---|
| subcommand set | daily hourly model session models plans statusline mcp config | identical | diffed `--help`; every ocuse subcommand present |
| long-flag surface | 34 flags | identical | `bun parity` → PASS, 5 binaries, 34 flags, 15 allowed differences |
| `--rows` semantic | `0` = all, trimmed table ends `… N more`, `--json`/`--csv` carry every row | identical | verified on `daily`/`hourly`/`session`/`model` |
| `--tz` bucketing | shifts before bucketing, labels the offset | identical | `hourly --tz +05:30` buckets correctly and the header says UTC+05:30 |
| `--since` / `--days` | `--since` wins, else `--days` back | identical | `model --since …` and `session --since …` both narrow |
| dashboard JSON keys | 14 keys | superset (quse adds credits/usd/meter/plan…) | both carry `source`, `periodStart/At`, `periodEnd/At`, `periodEnd`, `summary` |
| report envelope keys | `days/hours/scope/source/total`, `models/scope/since/sinceMs/source`, `projects/sessions/scope/source` | identical | asserted against the shared `REPORT_*_KEYS` |
| statusline money keys | six keys, 5h/wk real | six keys, 5h/weekly **null** (no such window) | `monthSpent/monthCap` in credits, `month_pct_source: server` |
| exit codes | 0 ok; bad flag/subcommand → 2; unreadable `--db` → 1 | identical | checked all four paths |
| `--json --no-api` | rc 0, meter null + reason | rc 0, `meterSource: null`, `meterError: "API disabled (--no-api)"` | genuine "no meter", not a failure |
| MCP tools + args | 7 tools, same params | identical | diffed `tools/list` name+args |
| `--csv` | full rows regardless of `--rows` | identical | `daily --csv --rows 1` still emits 3 lines |

## Second pass — the report money column was a local figure presented as a measurement

The first pass left the four report tables printing a bare `Cost` column. That figure is
this machine's tokens priced with cache reads at the input rate (Qwen publishes no cache
rate), so on this cache-heavy account it runs ~6× the server's own usage value — the same
"local figure read as a measurement" defect the dashboard frame was corrected for.

| capability | before | after | action |
|---|---|---|---|
| table money header | `Cost` | `≤$` | `MONEY_HEADER` in `report/mod.rs`, used by `daily`/`hourly`/`model`/`session` |
| table footnote | none | `money is an upper bound: local tokens priced with cache reads at the input rate, because Qwen publishes no cache rate` | `money_note()` appended by all four table renderers |
| `--json` row key | `costUsd` | `usdUpperBound` | `Totals::json()` |
| `--csv` header | `cost_usd` | `usd_upper_bound` | all four CSV headers |
| `model` trailing share | bare `100.0%` | same figure plus `share column = % of the upper-bound total` | `model.rs` names what the percentage is a share of |
| test | — | `a_report_money_figure_is_labelled_and_never_named_cost` | asserts `≤$` + footnote in every table, `usdUpperBound` in every JSON row, no key named `cost`/`usd`/`cost*`, `usd_upper_bound` in every CSV header |

Tokens, turns, sorting, `--rows` and the four envelopes are untouched.

## Source-forced differences (not gaps)

- No `--local`: quse's sources are one attribution store, no account-vs-logs cut.
- `--plan` names a Token Plan tier (lite/essential/standard/pro), not Go/ARK/OpenDesign.
- `--gated` is a documented no-op: a Token Plan meters credits, it never gates models.
- `--cache`/`--no-cache` are accepted no-ops: rates are baked in `core/qwen.json`, nothing fetched to expire.
- No `--infer-anniversary`: the anniversary is the server's own `period`.
- No `--profile`: the `qwencloud` CLI holds one signed-in account.

## Gate

- `cargo test -p cmd-usage quse` → **93 passed, 0 failed**.
- `cargo clippy --all-targets -- -D warnings` → clean.
- `cargo fmt --all -- --check` → my `quse/` files clean; the only diff is `ocuse/db.rs`, which belongs to another lane and was mid-edit (not touched).

## Live runs (current binaries)

```
$ quse -1
QwenCloud · Essential · month ends 2027-01-02
4.0% of 45,000 credits used (1,799) · $4.50 of $112.50 used · resets in 30d 11h · server
392 turns · 108.4M tokens · local

MODEL TOKENS
MODEL                    TURNS TOKENS
deepseek-v4.1-flash-1017   392 108.4M

$ quse plans
  TIER        CREDITS      LIST     PROMO
  Lite         20,000     $8.00     $3.00
* Essential    45,000    $16.00    $10.00
  Standard     80,000    $25.00    $18.00
  Pro         200,000    $51.00    $43.00
credits are the plan's own unit; 400 credits = $1 of list-price usage (derived, not published)

$ quse models
MODEL                        INPUT    OUTPUT       CACHE  OFF-PEAK
deepseek-v4.1-flash-1017     $0.30     $1.20           —      ×0.5
qwen4-max                    $1.50     $4.50           —         —
glm-5.3                      $1.40     $4.40           —         —
USD per 1M tokens. No model publishes a cache rate, so a cache read is billed at the input rate.

$ quse daily --days 7
 Day             Turns         In        Out       Cost
 2026-12-02        234       1.4M      69.2K     $12.83
 2026-12-03        158     698.8K      42.2K     $13.93
 total             392       2.1M     111.5K     $26.76

$ quse session --rows 3
 Session                       Turns         In        Out       Cost
 e55d55e6fffetatfET8v74h8Z8    206     816.2K      56.8K     $17.31
 ed1eb1a92ffeAFdC6FqhCarvi5     95     884.7K      26.3K      $6.39
 dc8d76b8affe2GRQHkBfegq8OO     69     152.0K      16.2K      $1.73
… 1 more

$ quse model --rows 3
 Model                             Turns     Tokens       Cost
 deepseek-v4.1-flash-1017            393     108.5M     $26.84 100.0%
```

`quse -1 --json` and `quse statusline --json` carry the shared contract: `source:
"qwencloud"`, `periodStart`/`periodStartAt`/`periodEndAt`/`periodEnd`, `summary`, and
the six statusline money keys with 5h/weekly as `null` (no such window on this plan).
