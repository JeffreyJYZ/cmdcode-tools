# Brief G — `quse mcp` (the seven-tool MCP server)

Adding a Qwen Cloud Token Plan reader (`quse`) to cmdcode-tools at parity with `ocuse`/`arkuse`/`oduse`. This lane owns the MCP server only.

## Files you own

- `cmduse/src/quse/mcp.rs` (new)

Do not edit `mod.rs`, `cli.rs`, `render.rs`, `report.rs`, `status.rs`, `store.rs`, `core/` or `bin/`. The dispatch lane calls `quse::mcp::serve()` (or whatever you land — state the exact name in your report and tell the dispatch lane by writing it there); if a module you need is missing, say which and stop.

## Imitate exactly

Read `cmduse/src/mcp.rs` and the siblings' MCP halves (`ocuse/mcp.rs`, `arkuse/mcp.rs`, `oduse/mcp.rs`). This is a hand-rolled JSON-RPC stdio server: stdout is protocol-only, notifications get no response, tool errors are `isError: true` results, tool text goes through the result envelope.

The repo rule is **seven tools, same names, same arguments per tool**, asserted by a sorted-set test through the shared `mcp_tests::tool_params`:

`usage`, `plans`, `models`, `daily`, `hourly`, `session`, `model`

- `models` takes `gated` — Qwen has no gating concept, so accept it and ignore it, documenting that, or leave it out **only if** the shared test allows; prefer matching the set.
- `daily`/`hourly` take `tz`. `session`/`model` take `since`/`days`/`rows`. `model` also takes `id` (absent = the table). `rows` is the canonical cap, no cap means every row.
- `usage`/`plans`/`models`/`model` also take `plan` (the tier).
- Add `qwencloud`'s own: `paid` is **not** in the shared set — do not add an eighth tool.

Tool bodies must call the same `*_output` helpers the subcommands use, so an agent and the CLI can never disagree. If a helper does not exist yet in `render.rs`, call the underlying data functions instead and say so.

## Semantics that matter

- The meter is the **server's** `usedPct`; local tokens are attribution. `usage` must return both, labelled.
- `cache_write` is `None` — never serialise it as `0`.
- 5-hour and weekly windows **do not exist** on this plan: emit them as `null`, never `0`.
- `plans` returns the tier catalogue (credits, list/promo price), and `models` the per-model rates plus credits-per-1M.

## Rules

- `rg`, never `grep`/`find`; `fd`, never `find`; explicit paths.
- Foreground only; never watch CI; never commit, push, tag or publish.
- Gate: `cargo test -p cmd-usage quse`, plus the same pipe test the siblings use:
  `printf '%s\n' '{"jsonrpc":"2.0","id":1,"method":"tools/list"}' | cargo run -p cmd-usage -- quse mcp`
  and paste its output. If `quse mcp` is not dispatched yet, run it through a temporary `cargo run --bin quse -- mcp` only if that bin exists; otherwise report the blocker precisely.
- Include the sorted-set tool/argument test so a dropped argument fails here, not in review.

## Report

`docs/plan/qwencloud-usage/lane-qwen-mcp-report.md`; reply with the tool table and the `tools/list` output.