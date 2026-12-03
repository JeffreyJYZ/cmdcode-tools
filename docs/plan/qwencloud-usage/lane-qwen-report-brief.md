# Brief F — `quse` report subcommands (daily / hourly / session / model)

Adding a Qwen Cloud Token Plan reader (`quse`) to cmdcode-tools at parity with `ocuse`/`arkuse`/`oduse`. This lane owns the four report subcommands only.

## Files you own

- `cmduse/src/quse/report.rs` (new)

Do not edit `mod.rs`, `cli.rs`, `render.rs`, `status.rs`, `store.rs`, `core/`, or `bin/`. Another lane owns the dispatch and will call your entry points; if a module you need is missing, say which and stop.

## Imitate, do not invent

Read these first and copy their shapes:

- `cmduse/src/report_render.rs` — the shared envelopes and the `REPORT_*_KEYS` constants.
- `cmduse/src/ocuse/report.rs` (or `ocuse/cli.rs`'s report arms) — how `daily`/`hourly`/`session`/`model` are produced and rendered.

The repo rule is that **all four binaries emit the same envelope keys**, asserted by each binary's `report_json_envelopes_are_the_shared_contract` test. `daily`/`hourly` emit `{scope, source, total, days|hours}`; `model` emits `{scope, source, since, sinceMs, models}`; `session` carries **both** `sessions` and `projects` with identical rows. `source` here is `"qwencloud"` (the store is the source of the rows).

## Data you have

`quse::store::read(since_ms) -> Report` with `by_model: Vec<Row>`, `by_session: Vec<Row>`, `total: Tokens`, `providers`, `sources`. `Row { id, tokens, last_seen_ms }`, `Tokens { turns, input, output, reasoning, cache_read, cache_write: Option<u64> }`.

`cmduse_core::qwen::{model, price}` prices tokens. Two traps:

- **`reasoning` is not inside `output` in these rows** — add both at the output rate, once each.
- **`cache_write` is `None`** for this provider; never render it as `0`.

A row whose model has no rate in `core/qwen.json` must render **no dollar figure** and be counted on a provenance line (the same rule as `oduse`'s "no multiplier for this model"), never priced at an invented default.

## Windows and flags

There is exactly **one** window on this plan (monthly, on the subscription anniversary) — no 5-hour and no weekly. Reports take `--days` as a **read cutoff**, `--since`, `--rows` (`0` = all; a trimmed table ends `… N more`; `--json`/`--csv` always carry every row), `--tz` for daily/hourly bucketing (east-positive seconds, `now + tz`), and `--json`/`--csv`/`--verbose`.

Sort by spend, biggest first, name as tiebreak — the repo rule, never `BTreeMap` order.

## Rules

- `rg`, never `grep`/`find`; `fd`, never `find`; explicit paths.
- Foreground only; never watch CI; never commit, push, tag or publish.
- Gate: `cargo test -p cmd-usage quse`, fmt, clippy `-D warnings`. If the tree is momentarily unbuildable because a sibling is mid-write, say which file and stop.
- Tests must include the shared-contract test for all four envelopes, plus reasoning-counted-once and `cache_write: None` producing no zero.

## Report

`docs/plan/qwencloud-usage/lane-qwen-report-report.md`; reply with the four envelopes' keys and a real `daily` run.