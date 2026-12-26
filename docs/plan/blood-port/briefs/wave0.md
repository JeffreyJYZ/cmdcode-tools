# Brief: Blood port wave 0 spike (workspace, shared core, vuse end-to-end)

FIRST: load the `blood` skill (`skill blood`). Blood binary is `/Users/jyz/.blood/bin/blood` (0.0.23, not on PATH).

Repo `/Users/jyz/dev/cmdcode-tools`, one tree, no worktree. Read `docs/plan/blood-port/design.md`, `docs/plan/blood-port/recon-blood.md`, `docs/plan/vuse/design.md`, and root `AGENTS.md` first. Do not edit Rust sources, plugin, or existing docs. Create only `blood/**` and write probe notes/result to `docs/plan/blood-port/wave0-report.md`. Do not commit, push, tag or publish.

Goal: prove the stack end-to-end by creating the additive Blood workspace and porting `vuse` far enough to compare its core JSON surfaces with the Rust `vuse` contract. No other readers in wave 0.

1. Workspace: `blood/workspace.blood` with `members: ["pkg/*"]`; packages `pkg/usage-core`, `pkg/usage-common`, `pkg/vuse`; `package.blood` manifests with minimal needed `caps`/`test_caps` and deps. Add packages only via `blood pkg add`/`pkg lock` (or workspace path deps if supported); record exact dep names/versions.
2. Probe and document Blood 0.0.23 APIs in the report before relying on them:
   - `pkg/http` GET with timeout and bearer header, `http.Client.Stub` test path; status/body/JSON decode.
   - `pkg/bsqlite` read-only open and parameterised query for opencode.db `credential` and `session_message`; temp DB test fixture creation.
   - `std.sys.Process` capture stdout/stderr/status and timeout; fake PATH stub test if needed for later readers.
   - tty/colour detection and `NO_COLOR`; stdout/stderr writing.
   - `std.cli` derive syntax for flags/subcommands; `std.os.args`.
   - `std.json` derive/encode/decode: exact float formatting (`53` vs `53.0`, 0.3510346319999999), field order, `Option` null vs `@std.Json(omit_empty)`, serde-like enum/option behavior. If std.json cannot match required shapes, implement a small encoder for those fields.
   - `std.sys.Fs` rename/atomic write availability; `std.compress` zstd availability; whether `pkg/mcp` exists in the registry/guide and what it offers.
   - How multiple binaries are built and named from packages/entries; `blood check/test/lint/build` on the workspace.
3. `usage-core`: Blood types and constants generated from repo `core/vuse.json` by a checked-in Bun generator `blood/scripts/gen-data.ts` (data tables only; commit generated `.blood`); implement Vercel Token Pass plan/model lookup, multipliers, Token Pass list-price calculator (reasoning at output rate, cache write at input rate), equivalent list coverage, plan inference, shared date/civil/month helpers needed by vuse, and tests.
4. `usage-common`: minimal shared helpers used by vuse: paths (`$OPENCODE_DB`, `$XDG_CONFIG_HOME`/home), JSON config read/write best-effort if needed, colour/tty helper, credential reader that accepts a path for tests, HTTP GET wrapper, basic table/wrap helpers, and MCP stdio line loop skeleton if feasible in wave 0. Keep files <=200 lines and capabilities explicit.
5. `vuse` package spike:
   - CLI args for `-1/--once`, `--json`, `--plain`, `--no-api`, `--plan token-pass|token-pass-plus`, `--db <path>`, `--rows`, `--width`, `--interval`, `--help`, `--version`, `plans`, `models`, `statusline`, `daily`, `hourly`, `model [id]`, `session`, `mcp` (stubs for not-yet-ported subcommands may return a clear error, but `help`, `plans`, `models`, `-1 --json`, `statusline --json` must work).
   - Credential rule from `docs/plan/vuse/design.md`: ONLY env `VERCEL_TOKEN_PASS_API_KEY` or opencode.db active `vercel` credential labelled `Token Pass`; refuse inactive/gateway rows; never read `AI_GATEWAY_API_KEY` or gateway env vars. Tests prove selection/refusal using temp DBs.
   - `GET https://ai-gateway.vercel.sh/v1/credits` with the Token Pass key; parse strings including nulls/idle window; infer plan; compute monthly used/pct and active/idle/none 5h window; clear error on failure, never 0%.
   - Local attribution from opencode.db provider `vercel`, featured models only, priced with chosen plan; totals costUsd/listCostUsd.
   - Emit `vuse -1 --json`, `statusline --json`, `plans --json`, `models --json` matching `docs/plan/vuse/design.md` keys/types as closely as Blood allows; document any gap explicitly.
6. Verification:
   - `~/.blood/bin/blood check`, `blood test`, `blood lint` from `blood/` (targeted per package first); build `vuse` binary.
   - Compare structural JSON (normalize generatedAt/period reset only) against Rust `target/debug/vuse` for `plans --json` and `models --json`, and run Blood vuse `-1 --json` / `statusline --json` against the real read-only local DB with GET-only API to confirm meter populated and source `vercel-token-pass`; never use the gateway credential.
   - Report exact commands and outputs in `docs/plan/blood-port/wave0-report.md`, including any Blood limitation requiring a workaround.

Rules: `rg`/`fd` with explicit paths, never `grep`, `find` or `sed`. Never use `agent-desktop`, never move the cursor or synthesize input on the user's screen. One tree, no worktree.

DO NOT WASTE TURNS: do as much as possible in one turn/response, batch every independent call, chain dependent steps, never yield between them.
