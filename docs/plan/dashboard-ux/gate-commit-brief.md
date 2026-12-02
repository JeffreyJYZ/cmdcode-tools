# Brief — gate the committed HEAD, not the working tree

Repo `~/dev/cmdcode-tools`. PR #54 is open on branch `feat/real-meters` at commit `5d4c42b`. The merged-tree gate already passed on the working tree; this checks the **commit itself**, because lanes shared one checkout and docs changed afterwards.

Do not commit, push, tag or publish. Do not edit the repo's own files.

## Setup — a throwaway worktree of the commit

```sh
cd ~/dev/cmdcode-tools
mkdir -p ~/dev/worktrees/cmdcode-tools
git worktree add ~/dev/worktrees/cmdcode-tools/pr54 5d4c42b
```

`node_modules` is not shared with a worktree, so:

```sh
cd ~/dev/worktrees/cmdcode-tools/pr54
bun install --frozen-lockfile
```

Build into the worktree's own target as normal — the repo default is fine here because nothing else is building. (Do NOT set `CARGO_TARGET_DIR` to the main checkout's `target/`; the two trees have different sources and would invalidate each other's incremental state.)

## Gate, on the commit

```sh
cd ~/dev/worktrees/cmdcode-tools/pr54
cargo test
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
bun parity
cd opencode-plugin && bun test && bun check && bun fmt --check && bunx biome lint
```

`bun parity` resolves binaries from `$<BIN>_BIN`, then `target/debug/<bin>dev`, then `<bin>dev`, then `<bin>`. The worktree's own `target/debug` is a fresh build so the dev binaries will come from `cargo test`; if it prints `SKIP`, say which binary was missing rather than counting it as a pass.

## Then clean up

```sh
cd ~/dev/cmdcode-tools
git worktree remove ~/dev/worktrees/cmdcode-tools/pr54 --force
```

Report whether the removal succeeded. Never delete anything else.

## House rules

- `rg`, never `grep`/`find`. `fd`, never `find`. Explicit paths only; never scan from `~`, `/` or a repo root.
- `git worktree add` never inside the repo — the path above is the one to use.
- Every build/test in the foreground, waited for inside the same call.
- DO NOT WASTE TURNS: batch independent calls, chain dependent steps, never yield between them.
- Never background a command you must read. Never watch CI.
- Do not touch the main checkout's working tree.

## Deliverable

Write the report to `~/dev/cmdcode-tools/docs/plan/dashboard-ux/gate-commit-report.md`? **No** — the main checkout is on a branch; write it to `/tmp/pr54-gate-report.md` and paste the table in your reply instead, so the commit under test is never modified by its own gate.
