# Brief: plumbing, release and docs for `vuse`

Repo `/Users/jyz/dev/cmdcode-tools`, one tree, no worktree. Read `docs/plan/vuse/design.md` first; it is authoritative (ignore the two wrong claims in recon-api.md that design.md corrects).

The new reader binary is `vuse` with dev twin `vusedev` (Vercel Token Pass). You own only:
- `scripts/check-parity.ts`
- `.github/workflows/release.yml`
- `scripts/bump-tap.sh` (only if it names binary lists)
- root `README.md` (only if it lists the binaries/tools)
- `cmduse/README.md`
- `cmduse/cmduse.1`
- website metadata/tests only if they list the tools and need vuse

Do not touch `cmduse/src/**`, `cmduse/Cargo.toml`, `core/**`, `AGENTS.md`, or `opencode-plugin/**`; sibling lanes own those. Do not bump versions.

Deliverable:

1. `scripts/check-parity.ts`: add `vuse` to the checked binaries. Add `ALLOW` entries for source-forced differences exactly matching quse's pattern: `vuse` and `quse` both have `--cache`/`--no-cache`; check how existing ALLOW handles sibling-only flags and whether existing quse entries cover it or need vuse entries; never loosen checks beyond real source-forced flags. Run `bun check scripts/check-parity.ts` (or the repo's TS check applicable to that file) in the foreground.
2. `.github/workflows/release.yml`: add `vuse` and `vusedev` wherever the binary list lives (`BINS` env, artifact copy/upload paths, install lines). Check all six targets and that no hardcoded five-binary enumeration remains. Parse the YAML locally with `ruby -ryaml -e 'YAML.load_file(".github/workflows/release.yml")'` and report the result.
3. `scripts/bump-tap.sh`: only update if it enumerates binaries; version pin bumping must stay generic.
4. Docs: document `vuse` as the sixth reader. `cmduse/README.md` and `cmduse/cmduse.1` cover: what Vercel Token Pass is (two tiers $5 Token Pass with 5-hour window at 20% of monthly allowance, $20 Token Pass Plus with no 5-hour window), usage endpoints (`GET https://ai-gateway.vercel.sh/v1/credits` with the Token Pass-scoped key; `/v1/models` and endpoint catalogue discovered; `/v1/report` unavailable on Token Pass keys), the hard credential rule (only active `vercel` credential labelled `Token Pass` from opencode.db or explicit `VERCEL_TOKEN_PASS_API_KEY`; never `AI_GATEWAY_API_KEY` or the `Vercel AI Gateway` credential), local attribution from opencode.db provider `vercel` priced with documented Token Pass list prices and tier multipliers (local estimate, server meter wins), commands (`daily`, `hourly`, `model`, `session`, `plans`, `models`, `statusline`, `mcp`, watch, config), and flags/plan values. Root README updates only if it lists the binaries. Follow existing README skeleton rules: no hardcoded version in prose, language-tagged fences, no em dashes, requirement wording plain.
5. If `website` has tests enumerating READMEs/projects and needs a manifest entry for vuse, update it; run `cd website && bun test test/readmes.test.ts` in the foreground and report.

Never commit, push, tag or publish. Use `rg`/`fd` with explicit paths, never `grep`, `find` or `sed`. Never use `agent-desktop`, never move the cursor or synthesize input on the user's screen.

DO NOT WASTE TURNS: do as much as possible in one turn/response, batch every independent call, chain dependent steps, never yield between them.
