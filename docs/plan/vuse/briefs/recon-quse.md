# Recon brief: exact quse template contract for `vuse`

Repo: `/Users/jyz/dev/cmdcode-tools` (one tree, no worktree). Write only `docs/plan/vuse/recon-quse.md`; do not edit repo source, do not commit or push.

Goal: give implementation lanes the exact code-level template to copy from `quse` (newest sibling) for the new `vuse` reader. Read `cmduse/src/quse/**`, `cmduse/src/cli.rs`, `cmduse/src/main.rs`, `cmduse/src/lib.rs`, `core/qwen.json`, `opencode-plugin/src/sidebar/**` and relevant tests. Report concrete symbols and sample outputs, not generalities.

Cover specifically:

1. Module tree and entry: every file under `cmduse/src/quse/`, what each owns, how `main.rs`/`bin/*`/`lib.rs` dispatch it, and how `quse` differs from `ocuse`/`oduse` in shared helpers.
2. Args and flags: quote quse's `parse` signature and every flag/default it handles, including flags accepted as no-ops, `--plan` accepted values and default, `--db`, `--window`, `--period-start`, `--infer-anniversary`, `--cache`/`--no-cache`, `--gated`, `--rows`, `--tz`, `--width`, `--interval`, `--no-api` if present. Show the `ALLOW` entries quse needs in `scripts/check-parity.ts` and why.
3. Data model: quote structs and serde shapes for the dashboard report, window, plan info, model rows, statusline. Paste one real generated example of each `--json` output (run the built binary in a temp/test mode or copy from tests; never touch real user state, and never call the qwencloud API if it costs or mutates anything; use test fixtures): `quse -1 --json`, `quse statusline --json`, `quse plans --json`, `quse models --json`, `quse daily --json`, `quse hourly --json`, `quse model --json`, `quse session --json`. Also CSV headers for those reports.
4. Report logic: how `report/turn.rs` reads the local store, filters by provider and window (`--days`, `--since`, `--window`), computes costs, buckets daily/hourly in `--tz`, sorts rows (`by_spend`), and handles `--rows` vs machine formats. Quote function signatures and the shared `REPORT_*_KEYS` contract tests.
5. Meter/window logic: how quse combines server meter (`status.rs`, `window.rs`) and local estimate, labels source/state/percent, handles stale or missing readings, computes pace via shared helpers, and pushes `Frame` windows. Quote the `Frame` builder call and fields.
6. MCP: quse's seven tool definitions and arguments, how it registers `quse mcp`, and the `mcp_tests::tool_params` assertion it runs.
7. Config/paths/cache: config keys quse registers (`config set`), default refresh interval, cache/state paths, env vars (e.g. `QWEN_BIN`), update check/notify wiring.
8. Core data: `core/qwen.json` exact shape, how it is loaded by quse (runtime file vs include_str), how core helpers are used, and what tests pin it.
9. Tests: every test file or test module quse has (unit, render colour, frame parity, signals, CLI help, MCP, report envelope), and the shared test helper functions they call. Also `cmduse/tests/frame_parity.rs` shape.
10. Sidebar qwen wiring: exact files and functions in `opencode-plugin/src/sidebar/` and `src/cli.ts`, `src/constants/*` that add qwen: how data.ts spawns qwen, how `qwen.ts` parses JSON, how `useRows.ts`/`panel.tsx`/settings/prefs render it, and which tests cover it. Give the minimal file set for adding an analogous `vuse` section.

Deliverable: `docs/plan/vuse/recon-quse.md`, a concrete template guide with code snippets and sample JSON, not a summary.

Rules: `rg`/`fd` with explicit paths, never `grep`, `find` or `sed`. Never use `agent-desktop`, never move the cursor or synthesize input on the user's screen. One tree, no worktree.

DO NOT WASTE TURNS: do as much as possible in one turn/response, batch every independent call, chain dependent steps, never yield between them.
