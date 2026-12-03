# Brief H — parity script, docs, and the repo memory entries

Adding a Qwen Cloud Token Plan reader (`quse`) to cmdcode-tools at parity with `ocuse`/`arkuse`/`oduse`. This lane owns the cross-cutting bookkeeping.

## Files you own

- `scripts/check-parity.ts` — add `quse` to the binary list and allow-list only real source-forced differences, each with a `reason` string
- `cmduse/README.md` — a `quse` section, same skeleton as the other binaries
- `cmduse/cmduse.1` — a `QUSE` section, matching the file's existing roff style
- `AGENTS.md` (repo root) — the `quse` facts a future session must not re-derive
- `cmduse/Cargo.toml` — **only** if the bins were not added by the plumbing lane; check before editing

Do not edit any `src/` file — other lanes own all of them. If a fact you need is not in the source yet, read it from the lane reports under `docs/plan/qwencloud-usage/` and cite the report in your own.

## What `quse` is (do not invent beyond this)

- Measures a **Qwen Cloud Token Plan** (Individual), unit is **Credits**, one window only: **monthly, on the subscription anniversary**. No 5-hour, no weekly (the weekly quota was removed 2026-09-22).
- The meter is the server's: `qwencloud subscription tokenplan status --format json` → `individual.tiers[0].usedPct`. Never `usage summary` (it queries the team product code and reports `subscribed: false` on a personal plan).
- `400 credits per $1` of list-price usage (`1 credit ≈ $0.0025`), derived from the plan doc's worked example — mark it derived wherever it appears.
- Models and list rates (USD per 1M, Singapore): `deepseek-v4.1-flash-1017` 0.30/1.20 with a 50% off-peak (22:00–08:00 UTC+8), `qwen4-max` 1.50/4.50, `glm-5.3` 1.40/4.40.
- **Cache-read price is unpublished for all three.** The reader prices cache at the input rate and flags the figure conservative; the account's implied rate landed between a quarter and a half of input. Never state a published cache rate.
- Local attribution comes from `opencode.db` provider `qwencloud-token-plan-tmp` plus the shared `pi`/`dsh` readers. It gives exact tokens and **no money**: `cache_write` is absent (so `None`, never `0`), `tokens.total`/`usage`/`cost` are absent, and `reasoning` is not nested inside `output` — both are summed at the output rate.
- Tier prices: Lite 20,000 cr $8/$3 · Essential 45,000 cr $16/$10 · Standard 80,000 cr $25/$18 · Pro 200,000 cr $51/$43. What was **actually paid** is only knowable from `qwencloud billing summary` (this account: USD 5.00 + 0.45 tax).

## Docs rules from this repo

README is the canonical docs page: `# Title` → tagline → flat-square badges → required H2 sections (`What it is`, `Install`, `Usage`/`Commands`, `Links`), every fence language-tagged, **no hardcoded version in prose** (the badge carries it). The man page mirrors the other binaries' sections. Docs move with code, in the same effort — no follow-up "docs" commit.

For `AGENTS.md`, follow its own editing rules: append at a section boundary, reproduce the anchor verbatim, never hard-wrap, and prove the bullet count rose by exactly the number you added. Keep each bullet near 40 words with its one-clause reason.

## Parity script

`bun parity` compares `--help` long flags across the four existing binaries and the new one. Source-forced differences get an `ALLOW` entry with a reason; a difference without one must fail. Expect `--profile` and `--infer-anniversary` to be absent (no profile concept, anniversary comes from the server) — allow-list those two with that reason. Do not allow-list anything else to make it pass.

## Gate

```
bun parity
cd opencode-plugin && bun test && bun check && bun fmt --check && bunx biome lint
cargo test && cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
```

`bun parity` prints `SKIP` when a binary is absent. Build the binaries first (`cargo build --bins`) so it resolves this tree's `target/debug/quse*` rather than any installed copy — a stale installed binary once made parity fail on flags the commit actually had.

## Report

`docs/plan/qwencloud-usage/lane-qwen-docs-report.md`; reply with the parity output and the bullet count before/after.