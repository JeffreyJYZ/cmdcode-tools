# Recon brief: add sixth usage reader `vuse` with full parity

Repo: `/Users/jyz/dev/cmdcode-tools` (one tree, no worktree).

Goal: map every place that must change to add a sixth usage reader `vuse` (Vercel Token Pass) at full parity with `cmduse`, `ocuse`, `arkuse`, `oduse` and `quse`. Do not implement anything, this is recon only.

Use the newest sibling `quse` and `oduse` as templates. Read the root `AGENTS.md`, `cmduse/AGENTS.md` if present, and actual source. Cover:

1. Binary and module wiring: `Cargo.toml` workspace, `cmduse/Cargo.toml` bins, `cmduse/src/bin/*`, `cmduse/src/lib.rs` dispatch, `src/<name>/mod.rs`.
2. Core data: how `core/qwen.json` / `core/od.json` / `core/zen.json` / `core/ark.json` are loaded and consumed, whether `core/build.rs` needs changes, and the shape its tests expect.
3. Full CLI surface parity: every flag and subcommand the five binaries share, plus the source-forced exceptions quse and oduse use. List exact flags and which ones are no-ops or allowed to differ, with the file and symbol that owns each.
4. Machine contracts: exact JSON envelopes for dashboard `-1 --json`, `statusline --json`, `plans --json`, `models --json`, `daily`/`hourly`/`model`/`session --json`/`--csv`, `--rows`, report `source` word, `periodStart`/`periodEnd` keys, `REPORT_*_KEYS`, dashboard JSON keys, `ledger` or cache keys. Quote the shared constants and test assertions that pin them.
5. MCP parity: the seven tools and exact arguments they accept, the shared `mcp_tests::tool_params` assertion, and how each binary registers its own server.
6. Rendering: the shared `cmduse/src/frame/` API and how a sibling supplies a `Frame` without drawing its own rows. List the struct fields and render entry points, plus any colour flag and renderer tests each sibling has.
7. Local reports and watchers: how quse/oduse store, report, watch, notify, update-check and statusline modules are laid out. Which files are shared under cmduse/src and which are per-binary.
8. Repo plumbing: `scripts/check-parity.ts` and its `ALLOW` shape, `.github/workflows/release.yml` BINS and artifact paths, `scripts/bump-tap.sh`, Homebrew formula install line, root and per-binary READMEs, `cmduse/cmduse.1`, website tests, any other test or doc that enumerates the five binaries.
9. Sidebar plugin: how `opencode-plugin/src/sidebar/` adds a section for each reader (rows.ts, zen.ts, ark.ts, od.ts, qwen.ts, data.ts, panel.tsx, useRows.ts, prefs/settings, tests). List exact files and the data shape each section receives from its binary. State which sidebar tests exist and how to add a new section without breaking host-block or divider tests.
10. OpenCode global config: which MCP server entries the readers need and their exact shape in `~/.config/opencode/opencode.json` (read only, do not edit).

Deliverable: write a complete report to `docs/plan/vuse/recon-arch.md` with concrete file paths, symbol names, signatures and exact JSON shapes to copy. Include a "files to touch" table grouped by feature area and suggest clean ownership boundaries for parallel implementation lanes with disjoint files. Do not modify any repo source other than creating that report file.

Gate: none. Do not commit, push, tag or publish.

Rules: `rg`/`fd` with explicit paths, never `grep`, `find` or `sed`. Never use `agent-desktop`, never move the cursor or synthesize input on the user's screen. One tree, no worktree.

DO NOT WASTE TURNS: do as much as possible in one turn/response, batch every independent call, chain dependent steps, never yield between them.
