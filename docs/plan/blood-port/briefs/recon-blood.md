# Recon brief: port all six usage-reader CLIs to Blood

Repo `/Users/jyz/dev/cmdcode-tools`, one tree, no worktree. Recon only. Write only the report `docs/plan/blood-port/recon-blood.md`; do not edit repo source, do not edit or build in other repos, do not commit or push.

Goal: the user wants all six usage readers (`cmduse`, `ocuse`, `arkuse`, `oduse`, `quse`, `vuse`) ported from Rust to the Blood language (Blood binary `/Users/jyz/.blood/bin/blood`, version 0.0.23, not on PATH) in a NEW `blood/` workspace inside this repo alongside the Rust implementation. Same CLI surface and JSON contracts. Read `docs/plan/vuse/design.md`, root `AGENTS.md`, and `docs/plan/vuse/recon-quse.md` for the existing contracts.

Reference material (read-only, never build or edit there):
- Blood skill base `/Users/jyz/.agents/skills/blood` (examples, references language/errors/traps).
- Blood source/docs at `/Users/jyz/dev/resources/blood` (`AGENTS.md`, `docs/compiler-workflow.md`, `docs/style.md`, `docs/invariants.md`, `docs/language.md`, `pkg/*/README.md`, examples).
- Existing Blood port at `/Users/jyz/dev/apps/battle-draw/blood-rewrite` (`AGENTS.md`, `package.blood`, module and test layout, patterns).
- Blood binary can print guides and signatures: `/Users/jyz/.blood/bin/blood guide ...`, `blood --help`, `blood guide packages`, etc. Do not create or compile a project in another repo; if a temp probe is needed use a private temp dir under the approved OpenCode temp directory and remove it after.

Cover:

1. Blood 0.0.23 toolchain basics: `blood new`/workspace manifests, package layout, deps/caps, std-store, build/test/check/lint commands, target/platform constraints, how multiple binaries are produced (one package per binary vs multi-entry package/workspace), naming/naming lint rules, relevant pitfalls from traps.
2. Available packages/std for every capability the six readers need, with exact API signatures or README paths:
   - HTTP/HTTPS client (timeouts, headers, bearer auth, status/error bodies), TLS
   - JSON encode/decode, deriving types, omitted/null fields, string numbers
   - CSV output/parsing
   - SQLite read-only (opencode.db, both v1/v2 schemas, credential table) or direct SQL/bsqlite packages
   - time/date parsing and formatting, UTC ISO, timezone offsets, calendar math
   - filesystem read/write, config paths, env vars, cache, atomic writes if any
   - subprocess spawn/capture/status/timeout (vela for oduse, qwencloud CLI for quse, arkcli for arkuse; check which are needed by each reader)
   - MCP stdio JSON-RPC server or jsonrpc package
   - terminal/ANSI styling, width wrapping, colour flag/NO_COLOR/tty detection, watch-frame redraw with cursor movement, if any pkg/tui or pkg/terminal APIs fit a non-interactive refresh loop
   - testing: test layout (`*_tests.blood`), assertions, fixtures, temp dirs, MemFs, golden snapshot options if any, running only selected tests
   - regex or text parsing if needed (e.g. model-name/id checks, version parsing, ANSI width)
   - hashing/random if needed for caches/tokens
3. Reference architecture lessons from `battle-draw/blood-rewrite`: files, module boundaries, tests, how it structures models/state/UI, anything on FFI/OS integration, build commands, pitfalls it records in its AGENTS.md. Also search `~/dev` for any other Blood CLI port or command-line Blood example (non-UI) to learn CLI arg parsing and stdout/stderr handling; report the best small CLI example paths.
4. Port contract inventory for all six readers: list the shared surfaces every binary has (CLI flags/subcommands, dashboard JSON/plain/colour, statusline JSON, plans/models catalogues, daily/hourly/model/session reports JSON/CSV/tables, MCP seven tools, config, update check, notify, watch loop, provider-specific flags) and the provider-specific differences/data sources/capabilities for cmduse, ocuse, arkuse, oduse, quse, vuse, citing the Rust modules and shared AGENTS contracts. Identify which contracts are pinned by tests and which need golden fixtures when porting.
5. Architecture proposal for `blood/`:
   - workspace/package layout, shared library package(s) vs per-binary packages, names for binaries (`cmduse`, `ocuse`, `arkuse`, `oduse`, `quse`, `vuse`, dev twins if needed)
   - module decomposition mirroring the Rust core/shared/per-binary split (core plan/window math/data, report aggregation/bucketing, schema/DTOs, HTTP/API adapters, store readers, config, frame rendering, MCP, CLI parsing, each binary entry)
   - how to keep JSON/CSV/statusline contracts byte-compatible with Rust (float number formatting, key order if tests compare parsed JSON vs text, string vs number, null)
   - test strategy and a parity harness that compares Blood vs Rust outputs on fixtures and real read-only stores
   - feasible phased plan/waves with disjoint file ownership and rough effort/risk per wave, calling out anything missing in Blood that needs FFI or a workaround, or that would block exact parity.
6. Any gaps/risks that need a user decision before coding (for example missing package, unsupported TLS/HTTP feature, lack of dynamic linking, pre-alpha limitations).

Deliverable: `docs/plan/blood-port/recon-blood.md` with concrete file paths, exact Blood signatures, code snippets, package/dep names, capability table, architecture proposal and risks. Be complete and specific.

Rules: `rg`/`fd` with explicit paths, never `grep`, `find` or `sed`. Never use `agent-desktop`, never move the cursor or synthesize input on the user's screen. One tree, no worktree.

DO NOT WASTE TURNS: do as much as possible in one turn/response, batch every independent call, chain dependent steps, never yield between them.
