# Brief M — `ocuse` takes 31 s for a one-shot; apply the oduse narrowing

The oduse lane just fixed exactly this in its own call site and left the shared path alone. The same cost is now measurable in `ocuse`, and it is large enough that a watch loop cannot hold a 5 s interval.

## Measured, just now, on this machine

```
$ time ./target/debug/ocusedev -1
21.30s user 2.08s system 74% cpu 31.527 total

$ time ./target/debug/quse -1
0.73s user 0.20s system 0.06 total (1.3s wall)
```

`quse` is fast because it filters in SQL. `ocuse` is not.

## What the oduse lane found (do not re-derive it)

`oduse` read `opencode.db` through `ocuse::db::read_with`, which applies a **flat 120-day cutoff** regardless of the report period and parses **every** assistant row with full serde, filtering to the plan's providers only *after* parsing. On this machine that is **273k assistant rows / 2.1 GB** deserialized to keep **20.9k rows / 71 MB** — 97% of the work thrown away. `sample` put 100% of samples inside `read_v2`'s `serde_json::from_str`.

The fix, already landed in oduse, has two parts:

1. `read_with_payload` takes a `LIKE` narrowing hint pushed into SQL, so only that plan's rows are parsed. It **narrows, never decides** — `is_plan_provider` still runs on every parsed row, so a bad hint can only cost correctness if it also changes the predicate, which it must not. The pattern is spliced as a literal and validated against quote/semicolon/NUL; call sites pass `&'static str`.
2. `period::read_since` derives the cutoff from the period instead of a flat 120 days; `--days N` stays exactly `now − N`, `all` reads everything, `--infer-anniversary` keeps the lookback because it needs the oldest turn.

## Your job

Apply the same two things to **`ocuse`** and **`arkuse`**, whose providers are `opencode-go`/`opencode` and `agent-plan` respectively.

- Read `cmduse/src/oduse/` for the landed shape (`read_with_payload` call, the pattern constant, the period-derived cutoff) and mirror it. Do not restructure the shared reader; if a change to `ocuse/db.rs` is genuinely required, keep `read_with`'s signature and behaviour for every other caller.
- Keep the narrowing hint narrow but correct: `ocuse` sees two provider ids, `arkuse` one. A hint that silently drops a provider is a correctness bug, so assert the parsed rows' provider set against an unfiltered read in a test.
- Prove it: `time ./target/debug/ocusedev -1` and `time ./target/debug/arkusedev -1` before and after, with the printed numbers unchanged apart from the period-derived cutoff you deliberately changed (call out any money change and why).

## Rules

- `rg`, never `grep`/`find`; `fd`, never `find`; explicit paths.
- Foreground only; never watch CI; never commit, push, tag or publish.
- Another lane is auditing `cmduse/src/quse/` — do not edit that directory. Do not touch `cmduse/src/lib.rs`, `cmduse/src/signals.rs`, `cmduse/src/bin/*` or `Cargo.toml`.
- Gate: `cargo test -p cmd-usage ocuse arkuse`, `cargo test`, `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`.

## Report

`docs/plan/qwencloud-usage/lane-ocuse-perf-report.md`; reply with the four timings and the test that pins the provider set.