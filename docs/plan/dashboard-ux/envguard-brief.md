# Brief — one shared env guard for the oduse test modules

Repo `~/dev/cmdcode-tools`, branch `main`, uncommitted dashboard wave in the tree. Do not commit, push, tag or publish. Do not run `git add`.

## The defect

`cargo test` fails 1 of 458, non-deterministically, with rotating victims:

```
thread 'oduse::tests::workspace::a_missing_binary_is_not_a_forbidden_workspace' panicked at
cmduse/src/oduse/tests/workspace.rs:204:30: a reason
```

Foundation: `cmduse/src/oduse/tests/workspace.rs:20`, `cmduse/src/oduse/tests/api_vela.rs:33` and `cmduse/src/oduse/tests/stale.rs:15` each declare their own `static ENV: Mutex<()>` for the same process-global vars (`OD_VELA_BIN`, `VELA_BIN`). A per-file mutex cannot serialize across files, so a test in `api_vela.rs` overwrites `OD_VELA_BIN` with a working stub while a `workspace.rs` test expects a missing binary, and `resolved.error.expect("a reason")` fires on `None`.

Measured by the gate run: reproduces 25/25 on a 4-test selection with victims rotating across all three files (`workspace.rs:204`, `api_vela.rs:157`, `api_vela.rs:182`, `stale.rs:83`, `stale.rs:103`). Full-suite runs sometimes go green — which is exactly how it survived until now.

The repo rule is explicit: tests must be hermetic. A cross-file env race is a defect in the tests, not flake to retry.

## Fix

One guard, one home.

1. Add a single shared helper — `cmduse/src/oduse/tests/env_guard.rs` or a small function in `cmduse/src/oduse/tests/mod.rs` — owning the one `Mutex` for those vars, with a guard type that restores every var it touched on drop (including *removing* a var that was unset, never storing the string `"undefined"`).
2. Every test in `workspace.rs`, `api_vela.rs`, `stale.rs` (and anywhere else touching `OD_VELA_BIN`/`VELA_BIN`) acquires that one guard before mutating and drops it before the test ends.
3. Handles a poisoned mutex explicitly (`unwrap_or_else(|e| e.into_inner())`) so one panicking test does not cascade failures into every sibling.
4. If two tests in the same file need different env states, that is fine — they serialise on the same guard; do not "solve" it by letting one test keep a var set for another.

Do not weaken the assertions to make them pass. `a_missing_binary_is_not_a_forbidden_workspace` must still prove a missing binary classifies differently from a 403.

## Proof

- `cargo test -p cmd-usage --lib` run **ten times**; all ten green. Report the ten results.
- Also run the previously failing selection (`workspace.rs`, `api_vela.rs`, `stale.rs` tests together) ten times green.
- `cargo fmt --all -- --check` and `cargo clippy --all-targets -- -D warnings` clean.

## House rules

- `rg`, never `grep`/`find`. `fd`, never `find`. Explicit paths only; never scan from `~`, `/` or the repo root.
- Every build/test in the foreground, waited for inside the same call.
- DO NOT WASTE TURNS: batch independent calls, chain dependent steps, never yield between them.
- Never background a command you must read. Never watch CI.
- Do not touch files outside `cmduse/src/oduse/tests/` unless the guard must live in `cmduse/src/oduse/tests/mod.rs` — which it may.
- Never run `git add`, `git commit`, `git push`, `git tag`, or any publish command.

## Deliverable

Write your report to `docs/plan/dashboard-ux/lane-envguard-report.md`: the guard's shape, which tests now acquire it, the ten-run results for both selections, and the gate lines. Reply with a short summary.
