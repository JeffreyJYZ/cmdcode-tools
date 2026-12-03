# Brief E — `quse` plumbing: args, window math, CLI dispatch, bins

Adding a Qwen Cloud Token Plan reader (`quse`) to cmdcode-tools at parity with `ocuse`/`arkuse`/`oduse`. This lane owns the **command surface**, not the money math and not the frame.

## Files you own

- `cmduse/src/quse/args.rs` — flag parsing
- `cmduse/src/quse/window.rs` — the single monthly window and period math
- `cmduse/src/quse/cli.rs` — subcommand dispatch
- `cmduse/src/quse/help.rs` — `--help` text
- `cmduse/src/bin/quse.rs` and `cmduse/src/bin/qusedev.rs` — thin entry points
- `cmduse/Cargo.toml` — **two `[[bin]]` entries only** (`quse`, `qusedev`), nothing else
- `cmduse/src/cli.rs` — only if the binary list or dispatch table lives there; minimal edit, say exactly what you changed

Do not edit `render.rs`, `status.rs`, `store.rs`, `core/`, or `mcp.rs` — other lanes own them.

## Parity requirement (read these first)

Open `cmduse/src/ocuse/cli.rs`, `ocuse/args.rs`, `ocuse/window.rs` and the repo `AGENTS.md` section "Core rules". The reader must expose the same surface:

```
quse                     live dashboard (5s refresh), -1/--once, --json, --csv, --verbose, --no-colour
quse daily               --days, --tz, --rows, --local, --json/--csv
quse hourly              same
quse session             --since/--days/--rows, --json/--csv
quse model               --id, --since/--days/--rows, --json/--csv
quse plans               --json (the tier catalogue)
quse models              --json (per-model rates and credits-per-1M)
quse statusline          --json
quse mcp                 (dispatch only — the server lives in another lane's file)
```

Flags that exist on `ocuse` and must exist here unless the source forbids it: `--plan <lite|essential|standard|pro>`, `--no-api`, `--window`, `--period-start`, `--rows`, `-i/--interval`, `--cache`, `--no-cache`, `--version`, `--help`. `--profile` and `--infer-anniversary` are **not** applicable (no profile concept; the anniversary comes from the server) — say so in your report and allow-list them in the parity script if it complains, with a reason string.

## Window math

One window, monthly, anchored on the subscription anniversary from `status` (`period_start`/`period_end`), never a calendar month. When the server is unavailable, fall back to a calendar month **and label it** `calendar (inferred)` — the repo rule is that an inferred period is named, never silent. `reset_at` absent means no countdown at all.

`--rows 0` means every row; a trimmed table ends `… N more`; `--json`/`--csv` always carry every row. Report dispatch must skip flag *values* when locating the subcommand (`--window all daily` must not read `all` as the command).

## Wiring

Each bin file is the same three-liner the siblings use: `fn main() { std::process::exit(cmduse::quse::run()) }` style — copy `cmduse/src/bin/ocuse.rs` exactly and rename. `qusedev` differs only in the name it reports.

The reader must appear in `bun parity`'s binary list once `scripts/check-parity.ts` knows about it — that file is another lane's; just make sure `quse --help` prints long flags in the same style as `ocuse --help`, and report the flags you implemented.

## Rules

- `rg`, never `grep`/`find`; `fd`, never `find`; explicit paths.
- Foreground only; never watch CI; never commit, push, tag or publish.
- Because sibling modules may be mid-write, gate with `cargo build -p cmd-usage --bin quse` first, then `cargo test -p cmd-usage quse`, fmt, clippy `-D warnings`. If a sibling file is missing, say which one and stop rather than creating it.
- Do not change any existing binary's behaviour.

## Report

`docs/plan/qwencloud-usage/lane-qwen-cli-report.md`; reply with `quse --help` output and the flag list you landed.