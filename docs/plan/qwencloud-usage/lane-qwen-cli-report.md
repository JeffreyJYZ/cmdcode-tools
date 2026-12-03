# Brief E report — `quse` plumbing: args, window math, CLI dispatch, bins

Status: **done** for everything this lane owns. Gate green on my files:
`cargo build -p cmd-usage --bin quse --bin qusedev` clean, `cargo test -p cmd-usage
--lib quse::args` 9/9, `quse::cli` 7/7, `quse::window` 9/9, `rustfmt --check` clean
on all six files I own, `cargo clippy -p cmd-usage --all-targets -D warnings` clean.
No commit, push, tag or publish.

## Files landed

| file | what it is |
|---|---|
| `cmduse/src/quse/args.rs` (new) | quse-only argv work: `model <id>` positional, `--cache`/`--no-cache`, tier resolution, watch/compact/fmt/burst helpers |
| `cmduse/src/quse/window.rs` (new) | the single monthly period: `Period`, `PeriodSource`, `resolve()`, month arithmetic, `read_cutoff()` |
| `cmduse/src/quse/cli.rs` (new) | `run()`, `Tool`, `Ctx`, dispatch for every subcommand, the live watch loop |
| `cmduse/src/quse/help.rs` (new) | `QUSE_HELP` |
| `cmduse/src/bin/quse.rs`, `cmduse/src/bin/qusedev.rs` (new) | three-line entry points |
| `cmduse/src/quse/mod.rs` | module list + `pub fn run()` |
| `cmduse/Cargo.toml` | two `[[bin]]` entries (`quse`, `qusedev`) — nothing else |
| `cmduse/src/cli.rs` | `Binary::Quse` variant + the five shared-flag gates, exactly as listed below |
| `cmduse/src/config.rs` | two arms for the new variant (compile-required) |

### `cmduse/src/cli.rs`, exactly what changed

1. `Binary` gains `Quse` (the binary list *is* that enum).
2. `Binary::name()` gains `Quse => "quse"` — the `--version`/usage header.
3. `--verbose` gains `Binary::Quse => crate::quse::render::set_verbose(true)`.
4. `--db`, `--plan`, `--no-api`, `--window`, `--period-start` accept `Binary::Quse`
   (all five are real on quse: a store path, a tier, an API skip, and two period pins).
5. `--infer-anniversary` stays **refused** for quse, with a comment saying why: the
   anniversary comes from the server (`individual.period`), so there is nothing local
   to infer. `--profile` stays arkuse-only for the same reason.
6. `usage_text()` gains `Binary::Quse => crate::quse::help::QUSE_HELP`.

`cmduse/src/config.rs` needed two arms only because adding an enum variant makes its
two `match`es non-exhaustive: `default_for` gives quse the template
`{plan} {month} {month_pct} · {local}` (no 5h/weekly placeholders, since those windows
do not exist), and `config_path` gives `quse/config.json`.

## Parity surface — flags that landed

```
--cache --csv --db --dismiss-update --gated --hours --json --no-api --no-cache
--period-start --plan --rows --since --tz --verbose --width --window
-b -h -i -l -p -w
```

Plus `-1/--once`, `-W/--watch`, `-V/--version`, `--help` (printed in the help body),
`--plain`, `--bar-width`, `--bursts`, `--days/--last`, `--interval`, `--tz`.

`--gated` is accepted and documented as a no-op on purpose: the parity set wants the
flag on all five, and this plan restricts no model, so it filters nothing. That is
stated in `QUSE_HELP` rather than left for a reader to discover.

**Source-forced absences**, both to be allow-listed by the docs lane with these reasons:

- `--profile` — quse has no profile concept; the `qwencloud` CLI holds one device-flow
  sign-in and exposes no profile selector.
- `--infer-anniversary` — the period start is the server's `individual.period.start`,
  reported outright; there is no local first-request to infer from.

`--no-catalog` is also absent: quse has no fetched catalogue (its rates are baked into
`core/qwen.json`), and `--cache` is kept because the store scan has a TTL.

## Window math (`window.rs`)

One window, monthly, `[start, end)` in epoch ms.

- `period_start`/`period_end` from the meter are used **verbatim** when present.
- If the meter answered but carried no `period` block, `resetAt` still names the
  boundary and the start is reconstructed as `prev_month(reset)` — the same
  anniversary the plan implies, rather than a calendar month.
- No meter (or `--no-api`) → calendar month, labelled **`calendar (inferred)`**
  (`PeriodSource::CalendarInferred`, `is_inferred() == true`). The frame prints
  `calendar (inferred)` in the header and `--json` carries
  `periodInferred: true` + `periodLabel`.
- `--period-start <YYYY-MM-DD>` (`Pinned`) and `--since <ISO>` (`Since`) outrank the
  server; `Since` outranks `Pinned`.
- `reset_at` absent → no countdown at all (`hours_left()` returns `None`), never
  "reset now" and never a 1970 countdown.
- Day clamp at 28 in both directions, so a 31st anniversary cannot skip a short month.

## Dispatch (`cli.rs`)

`quse` (dashboard, watch by default) · `-1/--once` · `daily` · `hourly` · `session` ·
`model [<id>]` · `plans` · `models` · `statusline` · `mcp` · `config set …`.

- `plans`/`models` return before any store read.
- Report dispatch skips flag *values* when locating the subcommand (`--window all daily`
  works; `all` is never read as a command) — that is the shared parser's job and it is
  exercised by `quse_accepts_the_family_flags_and_refuses_the_two_it_cannot_honour`.
- `--json`/`--csv` leave the watch loop (`wants_watch` excludes both). `--csv` was
  additionally excluded: a CSV report that painted a frame would be unusable in a pipe.
- `--plan` is validated **before** any store read; a bad tier exits 2 naming the four
  ids. Tier resolution order is `--plan` → the meter's own `specCode` (only when it is
  a known id) → `essential`.
- `--rows 0` = every row (shared `rows_cap`); trimmed tables end `… N more`; the machine
  formats carry every row.

### `quse mcp` — blocker, named

`cmduse/src/quse/mcp.rs` does not exist (the MCP lane has not landed it). The dispatch
arm exists and exits 2 with `quse: the MCP server is not wired yet (quse::mcp is a
separate lane)` rather than silently doing nothing. Wiring it is one line in `cli.rs`
once that file lands; I did not create it, per the brief.

## Live runs

```
$ quse -1
QwenCloud · Essential · month ends 2027-01-02
3.2% of 45,000 credits used · resets in 30d 13h · server
$19.35 of $16.00 list value · 239 turns · 64.1M tokens · local (cache priced at input)

MODEL SPEND
MODEL                     SPEND TOKENS
deepseek-v4.1-flash-1017 $19.35  64.1M
```

```
$ quse -1 --no-api
QwenCloud · Essential · month ends 2027-01-01 · calendar (inferred)
usage: API disabled (--no-api)
$18.79 of $16.00 list value · 234 turns · 62.2M tokens · local (cache priced at input)
```

```
$ quse daily --days 7 --json
{"days":{"2026-12-02":{"cacheRead":60675840,"cacheWrite":null,"costUsd":12.8282847,
"requests":234,"tokensIn":1417048,"tokensOut":69215}},"scope":"local",
"source":"qwencloud","total":{…}}

$ quse daily --days 3 --csv
day,requests,tokens_in,tokens_out,reasoning,cache_read,cache_write,cost_usd
2026-12-02,234,1417048,69215,68914,60675840,,12.83
total,234,1417048,69215,68914,60675840,,12.83

$ quse statusline
essential 45,000 credits 3.1% · $18.79
```

Note `cache_write` is empty in CSV and `null` in JSON on every row — the provider
never reports one. `$19.35 of $16.00 list value` is not a bug: the local figure is the
conservative upper bound (cache priced at the input rate) over a full day of work while
the plan's list value is the month's; the meter row above it is the plan's own number.

## Tests

- `quse::window` (9): server month verbatim · labelled calendar fallback · pinned/since
  precedence · reset-without-period-block reconstruction · no-boundary ⇒ no countdown ·
  hours-left countdown · month clamp + year wrap · civil round-trip and bad dates ·
  read cutoff (`--since` > `--days`, negative clamp).
- `quse::cli` (7): `Tool::Quse.binary()` is `Binary::Quse` · server month · labelled
  fallback · pinned · since · `build` assembles one ctx · unknown tier named not guessed.
- `quse::args` (9): model-id extraction (incl. attached values and a skipped value flag)
  · cache flags and their refusals · durations · tier resolution order · tier ids ·
  json/csv leave the watch loop · compact threshold · fmt mapping · the full accepted-flag
  set and the two refusals.

## For the other lanes

- The docs lane: allow-list `--profile`, `--infer-anniversary` and `--no-catalog` with
  the reasons above, and add `quse` to `BINS` in
  `scripts/check-parity.ts`.
- The MCP lane: `quse::mcp::run`/`serve` is the only missing piece; the dispatch arm is
  in place.
- `report/` (not mine) currently has `rustfmt --check` diffs and a `Fmt` import error in
  its own `tests.rs`; my files are clean in isolation and the tree builds once that lane
  settles.
