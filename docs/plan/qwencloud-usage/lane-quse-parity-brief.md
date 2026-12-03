# Brief L — audit `quse` for full parity with `ocuse`, and close the gaps

`quse` was built by several lanes in parallel. Its pieces pass their own tests, but nobody has compared its **surface** end to end against a sibling. The repo rule is that `cmduse`/`ocuse`/`arkuse`/`oduse`/`quse` are at feature parity, and a capability only one has is a defect, not a backlog item.

## Files you own

- anything under `cmduse/src/quse/` **except** `status.rs` and `store.rs` (stable, leave them)
- `cmduse/src/bin/quse*.rs` — only if a gap is in the entry point

Do not edit `cmduse/src/lib.rs`, `cmduse/src/cli.rs`, `cmduse/Cargo.toml`, `cmduse/src/bin/*` binaries other than quse's, `opencode-plugin/`, or `core/` — two other lanes are in those right now.

## What to compare, and how

Use the built binaries. `./target/debug/ocuse` is the reference; `./target/debug/quse` is under test.

1. **Subcommand set** — `--help` on both; every subcommand `ocuse` has, `quse` must have unless the source forbids it (say which and why).
2. **Flag surface** — `bun parity` already compares long flags; read its output, then check the *semantics* it cannot: does each flag actually thread through, or is it parsed and dropped? Specifically verify `--rows` (`0` = all, trimmed table ends `… N more`, `--json`/`--csv` carry every row), `--tz` bucketing, `--since`, `--days`, `--verbose`, `--width`, `-i`, `--no-colour`.
3. **JSON keys** — `quse -1 --json`, `quse statusline --json`, and all four report envelopes, compared key by key with `ocuse`'s. The shared contract requires `source`, `periodStart`/`periodStartAt`/`periodEndAt`, `periodEnd`, `summary`, and the six statusline money keys (5h/weekly `null` here because the plan has no such window).
4. **Exit codes** — success 0; a bad flag and a bad subcommand non-zero with a message on stderr; `--json` with no API non-zero only when it genuinely failed.
5. **Live run** — paste `quse -1`, `quse -1 --json`, `quse statusline --json`, `quse plans`, `quse models`, `quse daily --days 7`, `quse session --rows 3`, `quse model --rows 3`.

## Fix what is missing

Close each real gap you find, following the sibling's behaviour rather than inventing one. Keep the honesty rules already landed: server percentage is the meter; local is attribution; no `0` for an absent window; no invented cache rate.

## Rules

- `rg`, never `grep`/`find`; `fd`, never `find`; explicit paths.
- Foreground only; never watch CI; never commit, push, tag or publish.
- If a file you need is mid-edit by another lane, say which and skip that item rather than forcing it.
- Gate: `cargo test -p cmd-usage quse`, `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`.

## Report

`docs/plan/qwencloud-usage/lane-quse-parity-report.md` with a table: capability | ocuse | quse before | quse after | action. Reply with that table and the live runs.