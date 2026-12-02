# Gate brief — dashboard/vela wave

Repo: `~/dev/cmdcode-tools`, branch `main`, working tree carries the whole dashboard wave uncommitted (oduse vela meter, arkuse derived windows, ocuse/cmduse dashboards, docs).

## Task

Run the repo gate on the working tree and report exactly what it says. Do NOT commit, do NOT push, do NOT edit source files. If a gate fails, report the failing command, the first decisive error line, and the file:line — then stop; do not fix.

## Commands (run each in the foreground, one after another, and keep the output)

```sh
cd ~/dev/cmdcode-tools
cargo build -p cmd-usage          # catch a sibling-lane arity break before the suite
cargo test                        # run this THREE times: the suite was flaky on env races
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
bun parity
cd opencode-plugin && bun test && bun check && bun fmt --check && bunx biome lint
```

`cargo test` must be run three separate times on this merged tree. The wave just replaced a cross-file env race with one shared guard, and a single green run does not prove it — report each of the three results, including the test count per run.

Also: while the three lanes were working, `cmduse/src/arkuse/render.rs` was momentarily uncompilable with a `window_json` arity mismatch as another lane changed a call site. So the merged tree needs this full gate, not the lane-local ones. If it does not compile, report the exact error and stop.

`bun parity` prints `SKIP` when a binary is absent — that is a pass, but say which binary was missing.

## House rules

- `rg`, never `grep`/`find`. `fd`, never `find`. Always pass an explicit path; never scan from `~`, `/` or a repo root.
- Run every build/test in the foreground and wait for it inside the same call. Never background a command you must read.
- DO NOT WASTE TURNS: batch every independent call, chain dependent steps, never yield between them.
- Do not run `git add`, `git commit`, `git push`, `git tag`, or any publish command.
- Do not watch CI.
- Never set CARGO_TARGET_DIR to anything other than the repo default `~/dev/cmdcode-tools/target`.

## Deliverable

Write the report to `docs/plan/dashboard-ux/gate-report.md` with one line per command:

```
cargo test                 PASS  446 tests
cargo fmt --check          PASS
cargo clippy -D warnings   PASS
bun parity                 PASS  33 flags, 14 allowed
opencode-plugin bun test   PASS  N tests
opencode-plugin bun check  PASS
opencode-plugin fmt --check PASS
biome lint                 PASS
```

Then a short `## Notes` section for anything surprising (warnings, skipped tests, a slow test, a missing binary). Quote the shortest decisive error line for any FAIL — never paste a whole log.
