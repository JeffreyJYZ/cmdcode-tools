# Brief I — plugin sidebar parity for `quse`

Adding a Qwen Cloud Token Plan reader (`quse`) to cmdcode-tools. Binary, MCP and docs are covered by other lanes; this lane owns the **plugin sidebar**, which the repo requires to stay at parity with the other readers.

## Files you own

- `opencode-plugin/src/sidebar/qwen.ts` (new)
- `opencode-plugin/src/sidebar/data.ts` — add the `quse` spawn alongside `cmduse`/`ocuse`/`arkuse`
- `opencode-plugin/src/constants/` — a new domain file if the builder needs module-level data, never literals inline
- the plugin's tests for the sidebar

Do not edit anything under `cmduse/src/quse/` or `core/`. Another lane owns `cmduse/README.md`, `cmduse/cmduse.1` and the root `AGENTS.md`.

## Read these first

- `opencode-plugin/src/sidebar/zen.ts` — the closest sibling (window rows, plan tier).
- `opencode-plugin/src/sidebar/ark.ts` — the other sibling.
- `opencode-plugin/src/sidebar/rows.ts` and `data.ts` — how a spawn is polled, cached and surfaced, including `CHILD_TIMEOUT_MS`, the "skip while one is in flight" rule, and the last-good cache so an outage never blanks the panel.

Copy those idioms; do not invent a second polling model.

## What `quse` gives you

`quse --json` and `quse -1` are already implemented in this tree. The meter is the **server's** `usedPct` from `qwencloud subscription tokenplan status`; the store is attribution only. There is exactly **one window: monthly**, anchored on the subscription anniversary — no 5-hour, no weekly.

Facts the rows must respect:

- A missing window prints **nothing**, never `0` — do not render 5h/weekly cells at all, because they do not exist on this plan.
- `cache_write` is `None`; never render it as `0`.
- The money figure in the headline is **server-derived** (`credits / 400`); any locally priced dollar figure is an upper bound and must be labelled, never placed beside the server's.
- Tier is told (`--plan <lite|essential|standard|pro>`), default `essential`, because the CLI's own `specCode` only answers when the API does.

## Deliverable

A `qwen.ts` builder that produces rows in the shape `zen.ts`/`ark.ts` already return — plan/tier, the monthly window with its own reset, credits used of total, and the local attribution line — wired into `data.ts` so the panel shows it when `quse` is present and shows nothing (not zeros) when it is absent or unauthenticated.

## Rules

- `rg`, never `grep`/`find`; `fd`, never `find`; explicit paths.
- Foreground only; never watch CI; never commit, push, tag or publish.
- Gate: `cd opencode-plugin && bun test && bun check && bun fmt --check && bunx biome lint`. The Rust tree may be mid-edit by another lane — if `cargo` is needed, say so and skip it rather than blocking.
- Tests must assert: absent `quse` renders no rows rather than zeros; a `null` window never becomes `0`; the server figure and any local bound are distinguishable.

## Report

`docs/plan/qwencloud-usage/lane-qwen-sidebar-report.md`; reply with the row shape and the gate output.