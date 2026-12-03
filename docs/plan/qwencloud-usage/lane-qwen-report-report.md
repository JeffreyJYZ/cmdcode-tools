# Brief F report — `cmduse/src/quse/report/`

Landed: `cmduse/src/quse/report/` (new, seven files, none over 200 lines). One edit outside my area: `cmduse/src/quse/mod.rs` gained `pub mod report;` — the brief says another lane owns `mod.rs` and would call my entry points, but without the declaration nothing can reach the module, so I added that single line and nothing else there.

## Files

| file | lines | contents |
|---|---|---|
| `report/mod.rs` | 104 | module doc, `SOURCE`, peak constants, `is_peak`, `date_of`, `more_tail`, `csv_row`, `table_row`, re-exports |
| `report/totals.rs` | 72 | `Totals` (the accumulating figures) and its JSON shape |
| `report/turn.rs` | 163 | `Turn::price`, `Loaded`, `load(since_ms)` |
| `report/bucket.rs` | 118 | `bucket_text` — `daily` and `hourly` |
| `report/session.rs` | 73 | `session_text` |
| `report/model.rs` | 103 | `model_report` |
| `report/tests.rs` | 161 | the five tests |

Split rather than one 720-line file: the repo caps a file at 200 lines, and the `oduse/render/report/` layout already does exactly this.

## Public surface

```rust
pub fn bucket_text(now_ms: i64, lookback_ms: i64, size_ms: i64, tz_secs: i64,
                   tz_label: &str, colour: bool, fmt: Fmt, cap: usize) -> String;  // daily + hourly
pub fn session_text(since_ms: Option<i64>, limit: usize, colour: bool, fmt: Fmt) -> String;
pub fn model_report(id: Option<&str>, since: Option<&str>, since_ms: Option<i64>,
                    limit: usize, colour: bool, fmt: Fmt) -> String;
```

`bucket_text` takes `size_ms` (86_400_000 for `daily`, 3_600_000 for `hourly`), which is how `ocuse`/`arkuse`/`oduse` share one renderer across both commands. `tz_label` is the display name of the offset (`UTC`, `UTC+08:00`) because the header must not claim a timezone it did not use, and the caller owns the flag formatting.

All three read the store themselves. `store::read` returns aggregates plus `last_seen_ms` per group only, so day and hour buckets cannot be recovered from it — the turns come from `ocuse::db::read_with` (with `store::is_plan_provider` as the predicate) and `stores::read` for `pi`/`dsh`, i.e. the same two readers `store` already uses, so the v1/v2 payload parsing and the zstd handling are not reimplemented.

## The four envelopes' keys (the shared contract)

| command | keys |
|---|---|
| `daily` | `days`, `scope`, `source`, `total` |
| `hourly` | `hours`, `scope`, `source`, `total` |
| `model` | `models`, `scope`, `since`, `sinceMs`, `source` |
| `session` | `projects`, `scope`, `sessions`, `source` |

`source` is `"qwencloud"`, `scope` is `"local"`, and `session` carries `sessions` and `projects` with identical rows. Asserted against `report_render::{REPORT_DAILY_KEYS, REPORT_HOURLY_KEYS, REPORT_MODEL_KEYS, REPORT_SESSION_KEYS}` in `report_json_envelopes_are_the_shared_contract`, not against a local copy.

Per-row JSON: `requests`, `tokensIn`, `tokensOut`, `cacheRead`, `cacheWrite`, `costUsd` — the crate's vocabulary. `cacheWrite` is `null` here (the provider never reports one), never `0`.

## The two pricing traps

**Reasoning once.** `core::qwen::price` bills `output + reasoning` at the output rate. `Totals::add` therefore only mirrors what that function charged: it accumulates `reasoning` for display and adds `turn.priced.usd` once. `count_reasoning_once` pins it — 100k output is $0.45 and 100k + 50k reasoning is $0.675, not $0.90 — and `total_tokens()` deliberately excludes reasoning, matching `store::Tokens::total`.

**`cache_write: None`.** `Option<u64>` all the way through `Totals`: the fold keeps `Some` when any row reported one and stays `None` when none did, JSON emits `null`, and CSV emits an empty field. `an_unreported_cache_write_is_null_never_zero` asserts the null, the survival of a reported figure across a `None` sibling, and the empty CSV field.

**Unpriced models (the `oduse` rule).** A model absent from `core/qwen.json` gets `priced: None`, its cost column renders `—` (never `$0.00`), and it is named on a provenance line: `unpriced, no published rate: <id> (N turns, T tokens)`. It contributes to no dollar total. `an_unpriced_model_prints_no_dollar_and_is_named` covers it. No invented default rate.

## Windows, sorting, caps

- One window: the reports take `since`/`days` as a **read cutoff** and never invent a period; no 5-hour or weekly cell appears anywhere.
- Buckets are cut after the timezone shift (`row.at_ms + tz_secs * 1000`, east-positive), so a minute-bearing offset lands in the right half-hour zone.
- Sort is spend descending, name as tiebreak, in all three table forms — never `BTreeMap` order.
- `--rows 0` = all (`usize::MAX` from the caller), a trimmed table ends `… N more`, and `--json`/`--csv` always carry every row.
- Peak pricing is resolved **per turn** against the published block (08:00–22:00 UTC+8, fixed offset, host zone irrelevant) rather than once per report, because a day can span both halves.

## Live runs

```
$ quse daily --days 30
Qwen Cloud usage by day (qwencloud · UTC)

 Day             Turns         In        Out       Cost
 2026-12-02        234       1.4M      69.2K     $12.83
 2026-12-03          5     368.7K        910      $0.55
 total             239       1.8M      70.1K     $13.38

$ quse daily --days 30 --json
{"days":{"2026-12-02":{"cacheRead":60675840,"cacheWrite":null,"costUsd":12.8282847,"requests":234,"tokensIn":1417048,"tokensOut":69215}},"scope":"local","source":"qwencloud","total":{"cacheRead":60675840,"cacheWrite":null,"costUsd":12.8282847,"requests":234,"tokensIn":1417048,"tokensOut":69215}}

$ quse model
 Model                             Turns     Tokens       Cost
 deepseek-v4.1-flash-1017            241      64.7M     $13.60 100.0%

$ quse model --csv
model,requests,tokens_in,tokens_out,reasoning,cache_read,cache_write,cost_usd
deepseek-v4.1-flash-1017,234,1417048,69215,68914,60675840,,12.83

$ quse session --rows 3
 Session                       Turns         In        Out       Cost
 e55d55e6fffetatfET8v74h8Z8    139     375.4K      40.3K      $9.26
 dc8d76b8affe2GRQHkBfegq8OO     69     152.0K      16.2K      $1.73
 dc9280524ffexSDTzci152xXUR     22     262.9K      12.2K      $1.34
… 1 more

$ quse hourly --hours 6 --rows 2
 2026-12-02 14h    140     232.4K      43.1K      $5.25
 2026-12-02 15h     13      10.0K       5.1K      $0.71
 total             234       1.4M      69.2K     $12.83
… 2 more
```

`cache_write` is empty in CSV and `null` in JSON — never `0`. `reasoning` 68,914 rides beside `output` 69,215 and is not priced a second time. The `--tz +08:00` run names `UTC+08:00` in its header.

## Gate

- `cargo test -p cmd-usage quse` — **73 passed, 0 failed** (my 5 plus the two sibling modules).
- `rustfmt --check` on all seven files — clean.
- `cargo clippy -p cmd-usage --all-targets` — no diagnostic against any file of mine.
- `cargo build -p cmd-usage --lib` — clean.

## Notes for the dispatch lane

1. `mod.rs` needs `pub mod report;` (added) — and the CLI arm should pass `tz_label` from the parsed offset, not a hardcoded `UTC`.
2. `daily`/`hourly` must pass `usize::MAX` for `--rows 0`; `bucket_text` treats any `cap` as the table limit only.
3. A sibling left `cmduse/src/quse/render/status.rs` with a duplicate `server_pct` import mid-run; it resolved itself. Nothing of mine depended on it, but the shared tree was briefly unbuildable from that file.
4. The reports are one day deep on 2026-12-02 because that is when the plan was subscribed — not a filter bug.
