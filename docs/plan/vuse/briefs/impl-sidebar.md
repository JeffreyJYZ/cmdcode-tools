# Brief: sidebar section for `vuse`

Repo `/Users/jyz/dev/cmdcode-tools`, one tree, no worktree. Read `docs/plan/vuse/design.md` first; it is authoritative for the `vuse -1 --json` contract, plan ids and credential rules. Use the existing `qwen` sidebar section as the template (`opencode-plugin/src/sidebar/qwen.ts`, data.ts, useRows.ts, panel.tsx, settings/prefs, constants/sidebar.ts, src/cli.ts, existing sidebar tests).

You own only `opencode-plugin/src/**` sidebar and constants files needed for the new section plus `opencode-plugin/test/sidebar-vuse.test.ts` (and any test fixture inside test/). Do not touch Rust, docs, package.json version or dist. Do not edit unrelated sidebar code.

Deliverable:

- `opencode-plugin/src/sidebar/vuse.ts`: TypeScript types and parser `parseVuseJson` for the dashboard JSON in design.md; safe on null meter (no-api/error), null window (Token Pass Plus), idle window, null remaining/pct; row builder analogous to `qwenRows` showing:
  - monthly Token Pass allowance meter: used % when available, remaining/granted USD, reset time (Singapore time display consistent with other sections);
  - 5-hour window meter on Token Pass: used % and reset, or stated idle/no active window (never 0% when idle/unknown); Token Pass Plus has no 5-hour row;
  - local attribution estimate line from summary (turns, estimated allowance cost) labelled local estimate;
  - meter error shown compactly when present; no gateway balance mixed into Token Pass figures.
- Wire spawn: `runVuse` in `opencode-plugin/src/cli.ts` resolving `VUSE_BIN` then `vuse` (mirror runQuse resolution; also support dev twin if existing helpers do), `vuseArgs(plan)` and `loadVuse(plan)` in `sidebar/data.ts` calling `vuse -1 --json --plan <plan>`; timeout via existing CHILD_TIMEOUT_MS; no SQLite on JS host thread.
- Constants: `VUSE_PLAN_DEFAULT = "token-pass"` and `VusePlan` type in `src/constants/sidebar.ts`.
- Register section in `useRows.ts`, `panel.tsx`, settings/prefs (`prefs.ts`, `prefs-values.ts`, `settings.tsx`, `settings-rows.ts`): plan toggle token-pass/token-pass-plus default token-pass; keep existing sections unchanged.
- Tests: `opencode-plugin/test/sidebar-vuse.test.ts` covers swap/used/idle/plus/error parsing, rows rendering at narrow widths, and settings wiring if pattern exists; run targeted foreground tests: `cd opencode-plugin && bun test test/sidebar-vuse.test.ts` plus existing sidebar-host-block and sidebar-divider tests and any existing qwen sidebar tests. Report exact test counts. Do not run the full repo gate.

Never commit, push, tag or publish. Use `rg`/`fd` with explicit paths, never `grep`, `find` or `sed`. Never use `agent-desktop`, never move the cursor or synthesize input on the user's screen.

DO NOT WASTE TURNS: do as much as possible in one turn/response, batch every independent call, chain dependent steps, never yield between them.
