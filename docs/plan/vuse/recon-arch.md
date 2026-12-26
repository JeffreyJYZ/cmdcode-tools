# Recon: add sixth usage reader `vuse` (Vercel Token Pass)

Recon only. No source changes except this report. Templates to copy: `quse` (newest) and `oduse`. Full parity with `cmduse`, `ocuse`, `arkuse`, `oduse`, `quse`.

## 1. Binary and module wiring

- Root `Cargo.toml`: workspace stays `["core", "cmduse"]` (no new member; all readers live in the `cmd-usage` crate).
- `cmduse/Cargo.toml`: add two `[[bin]]` blocks, `vuse` (`src/main.rs`) and `vusedev` (`src/bin/vusedev.rs`), mirroring `quse`/`qusedev`.
- `cmduse/src/bin/vuse.rs` and `vusedev.rs`: thin entry points calling `cmduse::vuse::run()`.
- `cmduse/src/main.rs`: dispatch by `Binary::Vuse` (inspect how `quse` is dispatched here).
- `cmduse/src/lib.rs`: add `pub mod vuse;` (like `pub mod quse;`) and `pub use` if needed.
- `cmduse/src/vuse/` new module tree, copying `cmduse/src/quse/`: `mod.rs`, `args.rs`, `cli.rs`/`cli/mod.rs`, `help.rs`, `mcp.rs`/`mcp/mod.rs`, `render.rs` + `render/`, `report/`, `status.rs`, `store.rs`, `window.rs`.
- `core/`: add `core/vuse.json` (or extend an existing plan JSON) with plan tiers, caps, credit/token rates; consume via a `core/src/vuse.rs` module and tests like `core/tests/qwen.rs`.

## 2. Core data

- `core/build.rs` only bakes `plans.json` + `gating.json`; plan JSONs (`zen.json`, `ark.json`, `od.json`, `qwen.json`) are loaded at runtime by their CLI. A `vuse.json` follows the same pattern; no `build.rs` change unless a build-time const is needed.
- `core/src/lib.rs` helpers (`money`, `compact`, `pct`, `duration`, `rel_time`, `pace_eta`, `monthly_window`) are reused. Add `core/src/vuse.rs` for pricing/plan math, with `core/tests/vuse.rs`.
- `opencode-plugin/scripts/extract-*` only if Vercel exposes a live catalogue; otherwise baked JSON is enough (quse pattern).

## 3. CLI surface parity

Shared parser `crate::cli` owns flags. Vuse must accept the family set and use source-forced exceptions:

Common flags (all six): `-1/--once`, `--json`, `--csv`, `--plain`, `--tz`, `--days`, `--hours`, `--since`, `--rows`, `--width`, `--interval`, `--bar-width`, `--bursts`, `--verbose`, `--dismiss-update`, `config set`, `mcp`, subcommands `daily`, `hourly`, `model`, `session`, `plans`, `models`, `statusline`, `notify`.

Allowed differences (per `scripts/check-parity.ts` ALLOW): decide per source. Likely:
- `--plan` (Vercel tier cannot be reported locally) — include.
- `--db` if vuse reads a local store.
- `--no-api` if vuse has a remote meter.
- `--window`/`--period-start`/`--infer-anniversary` if local store periods.
- `--cache`/`--no-cache` only if a fetched catalogue exists; otherwise accept as documented no-ops (quse pattern).
- `--gated` only if Vercel gates models; otherwise accept as no-op.
- `--profile` only if a control-plane profile exists.
- `--workspace`, `--no-wallet`, `--session-cookie` only if those sources exist.

Subcommand parity: `daily`, `hourly`, `model [<id>]`, `session`, `plans`, `models`, `statusline`, `mcp`.

## 4. Machine contracts

- Dashboard `-1 --json`: keys include `source`, `periodStart`/`periodStartAt`/`periodEndAt`, `periodEnd`, `summary`, plus plan/windows/summary/table. Mirror quse's JSON projection in `cmduse/src/quse/render/json.rs`.
- `statusline --json`: shared 14 keys in `STATUSLINE_KEYS` plus allowed extras in `STATUSLINE_EXTRA_KEYS`. Add `vuse`-specific extras only if needed; never drop shared keys. Use `report_render::assert_statusline_keys`.
- `plans --json`: model catalogue object shape (quse/oduse), not cmduse's subscription array.
- `models --json`: per-model catalogue with context/pricing/gating.
- `daily`/`hourly`/`model`/`session --json`/`--csv`: envelopes `{scope, source, total, days|hours}`, `{scope, source, since, sinceMs, models}`, `{scope, source, sessions, projects}`. `source` word should be `"vercel"` (or `"vercel-token-pass"`). Add to `REPORT_*_KEYS` only if new keys; tests assert.
- `--rows`: cap table only; machine formats carry all rows.
- Report sort: by spend desc, name tiebreak (`by_spend`).
- Calendar: `cmduse_core::dates::civil_from_days`.

## 5. MCP parity

Seven tools: `usage`, `plans`, `models`, `daily`, `hourly`, `session`, `model`. Arguments per tool as in AGENTS.md; `rows` canonical (limit alias), `daily`/`hourly` take `tz`, `session`/`model` take `since`/`days`/`rows` plus `tz` on cmduse (vuse likely rows carry tz? follow quse: rows already carry one, so no tz), `model` takes `id`, `usage`/`models`/`model` take `plan` if source cannot report tier. Assert via `crate::mcp_tests::tool_params`. Server registered as `vuse mcp`.

## 6. Rendering

- Shared `cmduse/src/frame/` API: `Frame` struct fields (`title`, `plan`, `period_end`, `windows`, `summary`, `table`, `footnotes`, `error`). Vuse supplies a `Frame` via `frame_of(report, ...)` in its render module; never draws its own rows.
- Renderer entry points: `render::render`, `render::render_plain`, `render::render_json`, `render::dashboard_frame`, `compact_dashboard` pattern per binary.
- Colour flag threaded through all renderers; `render::color_enabled()`.
- Frame parity test fixture in `cmduse/tests/frame_parity.rs`: add a `vuse` arm.

## 7. Local reports and watchers

Per-binary module layout under `cmduse/src/vuse/`:
- `store.rs` (local data source), `window.rs` (billing window), `status.rs` (meter source), `report/` (daily/hourly/model/session), `render/` (dash/json), `cli.rs` (dispatch), `args.rs`, `help.rs`, `mcp.rs`, `mcp/` if split (oduse pattern).
Shared under `cmduse/src`: `cli`, `config`, `notify`, `update_check`, `paths`, `signals`, `snapshot`, `stores`, `report_render`, `render`, `frame`, `watch_tick`, `mcp_tests`.
Watch loop: `watch_tick::refresh_tick`; notify on cap rising edge; update check before output.

## 8. Repo plumbing

- `scripts/check-parity.ts`: add `"vuse"` to `BINS` and allow-list entries for source-forced differences.
- `.github/workflows/release.yml`: add `vuse` and `vusedev` to artifact list and `BINS` string.
- `cmduse/Cargo.toml`: bins (section 1).
- `scripts/bump-tap.sh`: formula install line needs `vuse`/`vusedev` added.
- Homebrew formula: `bin.install ... "vuse", "vusedev"`.
- READMEs: root, `cmduse/README.md`, per-binary sections; `cmduse/cmduse.1` man page; website tests (`website/test/readmes.test.ts`) if project manifest includes vuse.
- `cmduse/tests/frame_parity.rs`: add vuse fixture.
- `cmduse/tests/signals.rs`? Check if enumerates binaries.
- Global `AGENTS.md`: update "five binaries" references to six where relevant (but only if repo docs require; this is a recon report, implementation later).

## 9. Sidebar plugin

Files under `opencode-plugin/src/sidebar/`:
- `vuse.ts` (new) analogous to `qwen.ts`/`od.ts`: projection from `VuseUsage` (parse function).
- `data.ts`: add `runVuse`, `loadVuse`, `vuseArgs`, parse function, cache if needed; wire `VUSE_BIN`/`VUSEDEV` resolution in `opencode-plugin/src/cli.ts`.
- `useRows.ts`: add Vercel section, keyed by provider prefix if applicable.
- `panel.tsx`, `settings.tsx`, `settings-rows.ts`, `prefs.ts`: add Vercel plan/tier settings and rows.
- `constants/sidebar.ts`: add `VUSE_PLAN_DEFAULT`, `VusePlan` type.
- `constants/timing.ts`: TTL if cached.
- Tests: `sidebar-qwen.test.ts` pattern; add `sidebar-vuse.test.ts`. Host-block/divider tests must still pass.

Data shape from binary: `-1 --json` returns dashboard JSON with plan/windows/summary/model table; sidebar parses into `VuseUsage` analogous to `QwenUsage`/`OdUsage`.

## 10. OpenCode global config

`~/.config/opencode/opencode.json` under `mcp.servers`: add `"vuse": { "type": "local", "command": ["vuse", "mcp"], "enabled": true }` (read only; do not edit now). Same shape as other readers.

## Files to touch (grouped)

| Area | Files |
|---|---|
| Binary/module | `cmduse/Cargo.toml`, `cmduse/src/bin/vuse.rs`, `vusedev.rs`, `cmduse/src/main.rs`, `cmduse/src/lib.rs`, `cmduse/src/vuse/*` |
| Core data | `core/vuse.json`, `core/src/vuse.rs`, `core/src/lib.rs`, `core/tests/vuse.rs` |
| Shared contracts | `cmduse/src/cli.rs`, `report_render.rs` (tests), `mcp.rs`, `mcp_tests.rs`, `frame/types.rs` tests |
| Plumbing | `scripts/check-parity.ts`, `.github/workflows/release.yml`, `scripts/bump-tap.sh`, Homebrew formula, READMEs, `cmduse.1`, `cmduse/tests/frame_parity.rs`, website tests |
| Sidebar | `opencode-plugin/src/cli.ts`, `sidebar/data.ts`, `sidebar/vuse.ts`, `useRows.ts`, `panel.tsx`, `settings*.tsx`, `constants/*`, tests |
| Config | `~/.config/opencode/opencode.json` (user action) |

## Suggested parallel lanes (disjoint files)

1. Core + data: `core/vuse.json`, `core/src/vuse.rs`, tests.
2. CLI binary skeleton: `cmduse/src/vuse/*`, Cargo bins, main dispatch, help.
3. Shared contracts: MCP seven tools, report envelopes, statusline keys, frame fixture.
4. Plumbing: parity script, release workflow, bump-tap, formula, docs, man page.
5. Sidebar: `opencode-plugin/src/sidebar/vuse.ts`, data.ts, useRows, settings, tests.
6. Global config: user-run MCP registration (not agent-edited).

Each lane owns disjoint files; merge order: core -> CLI skeleton -> contracts -> plumbing/sidebar.