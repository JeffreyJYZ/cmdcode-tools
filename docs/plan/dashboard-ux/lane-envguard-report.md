# Lane report — one shared env guard for the oduse test modules

## What was wrong

`workspace.rs`, `api_vela.rs` and `stale.rs` each declared their own `static ENV: Mutex<()>` for the same process-global variables (`OD_VELA_BIN`, `VELA_BIN`, and in `workspace.rs` also `OD_WORKSPACE`). A per-file mutex cannot serialise across files, so a stub pinned in one file won the race against another file's test expecting a missing binary, and `resolved.error.expect("a reason")` fired on `None`. Victims rotated across all three files.

## The fix

One guard, one home: `cmduse/src/oduse/tests/env_guard.rs`, registered in `cmduse/src/oduse/tests/mod.rs` as `mod env_guard;`.

Shape:

- `static ENV: Mutex<()>` — one process-wide lock, shared by every test module.
- `const OWNED: [&str; 3] = ["OD_VELA_BIN", "OD_WORKSPACE", "VELA_BIN"]` — the owned variable list lives in one place, so a new variable cannot be missed by the restore path.
- `EnvGuard::acquire()` takes the lock with `unwrap_or_else(|e| e.into_inner())` (poisoning ignored, so one panicking test does not cascade into siblings), snapshots every owned variable, clears them so each test starts from nothing, and returns the guard.
- `set(&self, key, value)` / `remove(&self, key)` / `clear(&self)` — mutations go through the guard, so a test cannot mutate an owned variable without holding the lock.
- `Drop` restores each saved value; a variable that was **unset** is `remove_var`'d on restore, never stored as the string `"undefined"`.

No assertion was weakened. `a_missing_binary_is_not_a_forbidden_workspace` still pins `OD_VELA_BIN` at a nonexistent path, asserts the reason contains `not found`, and asserts it does not contain `workspace not accessible`; `a_forbidden_workspace_is_not_a_missing_binary` still asserts the opposite direction plus the `Unavailable` variant predicates.

## Tests that now acquire the guard

| file | tests | notes |
|---|---|---|
| `workspace.rs` | all 7 env-touching tests (`the_store_supplies_the_id…`, `the_most_recently_updated_row_wins`, `an_explicit_flag_outranks…`, `a_missing_id_falls_back…`, `a_forbidden_workspace_is_not_a_missing_binary`, `a_missing_binary_is_not_a_forbidden_workspace`, `the_resolved_id_reaches_the_snapshot_and_the_json`) | local `static ENV` and `clear_env()` deleted; `stub()` now takes `&EnvGuard` and sets through it |
| `api_vela.rs` | `the_binary_resolution_order_is_env_then_path_then_bundle`, `a_missing_binary_is_a_named_unavailable_not_an_error`, `the_stub_binary_supplies_the_windows_end_to_end` | local `static ENV` and `clear_stub()` deleted; `with_stub()` takes `&EnvGuard` |
| `stale.rs` | `a_timeout_after_a_good_read_keeps_the_previous_figure_and_marks_it_stale`, `a_timeout_with_no_previous_read_falls_back_to_the_estimate` | local `static ENV` and `clear_env()` deleted; `hanging_stub()` takes `&EnvGuard` |

The remaining tests in these files touch no env var (pure parse/render) and are unchanged. `rg` over the three files for `set_var|remove_var|static ENV` outside `EnvGuard` returns nothing.

Two different env states in the same file are fine and serialise on the one guard — e.g. `an_explicit_flag_outranks…` sets `OD_WORKSPACE`, checks, removes it, checks again, all inside its own guard.

## Proof

### `cargo test -p cmd-usage --lib` — ten runs, settled tree (464 tests)

```
run 1:  ok. 464 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 16.33s
run 2:  ok. 464 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 17.28s
run 3:  ok. 464 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 16.39s
run 4:  ok. 464 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 16.37s
run 5:  ok. 464 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 16.70s
run 6:  ok. 464 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 16.33s
run 7:  ok. 464 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 16.47s
run 8:  ok. 464 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 16.37s
run 9:  ok. 464 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 16.35s
run 10: ok. 464 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 16.35s
```

Ten green. Note on an earlier attempt: the tree was moving under the run because sibling lanes were landing work (`cmduse/src/arkuse/render.rs` was momentarily uncompilable with a `window_json` arity mismatch, and the test count stepped 459 → 461 → 464). The two non-green lines in that intermediate batch were compile errors from that sibling edit, not test failures; the ten above are against the settled tree at 464 tests, with no panics in any run.

### Previously-failing selection (workspace + api_vela + stale together) — ten runs

```
run 1:  ok. 22 passed; 0 failed; 0 ignored; 0 measured; 442 filtered out; finished in 16.36s
run 2:  ok. 22 passed; 0 failed; 0 ignored; 0 measured; 442 filtered out; finished in 16.30s
run 3:  ok. 22 passed; 0 failed; 0 ignored; 0 measured; 442 filtered out; finished in 16.31s
run 4:  ok. 22 passed; 0 failed; 0 ignored; 0 measured; 442 filtered out; finished in 16.55s
run 5:  ok. 22 passed; 0 failed; 0 ignored; 0 measured; 442 filtered out; finished in 16.33s
run 6:  ok. 22 passed; 0 failed; 0 ignored; 0 measured; 442 filtered out; finished in 16.45s
run 7:  ok. 22 passed; 0 failed; 0 ignored; 0 measured; 442 filtered out; finished in 16.71s
run 8:  ok. 22 passed; 0 failed; 0 ignored; 0 measured; 442 filtered out; finished in 16.31s
run 9:  ok. 22 passed; 0 failed; 0 ignored; 0 measured; 442 filtered out; finished in 16.94s
run 10: ok. 22 passed; 0 failed; 0 ignored; 0 measured; 442 filtered out; finished in 17.08s
```

Ten green (the brief's baseline was 25/25 reproduction on this selection).

### Gates

```
$ cargo fmt --all -- --check
exit=0

$ cargo clippy --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 4.91s
clippy exit=0
```

Both clean, read from the commands' own exit status under `pipefail`.

## Files touched

- `cmduse/src/oduse/tests/env_guard.rs` (new)
- `cmduse/src/oduse/tests/mod.rs` (one line: `mod env_guard;`)
- `cmduse/src/oduse/tests/workspace.rs`
- `cmduse/src/oduse/tests/api_vela.rs`
- `cmduse/src/oduse/tests/stale.rs`

Nothing outside `cmduse/src/oduse/tests/`. No git operation was run beyond `git status` / `git diff` / `git log` reads.

## Caveat for the coordinator

`cmduse/src/arkuse/render.rs` had a compile error mid-session (`window_json` takes 4 args, called with 3) from a sibling lane's in-flight edit. It resolved itself as that lane progressed, and the final ten runs compiled and passed. Worth a glance on the merged tree that its call sites are all updated.
