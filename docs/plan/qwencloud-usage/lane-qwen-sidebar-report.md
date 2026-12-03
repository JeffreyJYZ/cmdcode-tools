# Lane I — plugin sidebar parity for `quse`

Branch: working tree only, nothing committed. Uncommitted lane work sits beside the `quse` Rust lane's files (`cmduse/src/quse/`, `core/qwen.json`) — I touched neither.

## What landed

| File | Change |
| --- | --- |
| `opencode-plugin/src/sidebar/qwen.ts` | **new** — `parseQwenJson` + `qwenRows`, modelled on `zen.ts`/`ark.ts` |
| `opencode-plugin/src/sidebar/data.ts` | `qwenArgs(plan)` + `loadQwen(plan)` through `runQuse` |
| `opencode-plugin/src/cli.ts` | `QUSE_BIN` candidate list + `runQuse` (same ENOENT-accumulating contract as the other four) |
| `opencode-plugin/src/constants/binaries.ts` | `QUSE_BIN_CANDIDATES` |
| `opencode-plugin/src/constants/sidebar.ts` | `QWEN_PLANS`, `QwenPlan`, `QWEN_PLAN_DEFAULT = "essential"`, `PREF_DEFAULTS.qwenPlan` |
| `opencode-plugin/src/constants/providers.ts` | `QWEN_PROVIDER_ID` + `isQwenProvider` (prefix `qwencloud`, matching `quse`'s own filter) |
| `opencode-plugin/src/sidebar/prefs.ts` + `prefs-values.ts` | stored `qwenPlan`, `qwenPlanFrom`, `CMD_QWEN_PLAN` override |
| `opencode-plugin/src/sidebar/settings-rows.ts` | a `Qwen plan` cycle row |
| `opencode-plugin/src/sidebar/useRows.ts` | `SessionKind` gains `qwen`; `panelTitle` → `Qwen Cloud`; `rememberQwen`/`seededQwen` last-good cache; poll + render branch |
| `opencode-plugin/test/sidebar-qwen.test.ts` | **new** — 17 tests |
| `opencode-plugin/test/sidebar-session.test.ts`, `sidebar-prefs.test.ts`, `sidebar-settings-rows.test.ts` | extended for the new kind / pref / row |

## Row shape

```
Plan: Essential · credits plan
Monthly: 1.5K/45K (3.3%)            <- the ONE window: server's share of the tier quota
        1.7% elapsed · resets 30d   <- pace from the shared windowRows
        $3.74 of $112.50 · server   <- server-derived usage value, named `server`
Period: 255 turns · 70.1M tokens    <- local attribution, counts only
        by model · this period      (only at 2+ models)
glm-5.3                  9,800 cr
deepseek-v4.1-flash-1017 8,462 cr
        upper bound (cache at input)   <- label FIRST, no number on it
        5.7× server · $21.15           <- the local figure, stated as a ratio
        paid $10 (list $16)            <- third, separate dollar
─────────────────────────────────────
Model: deepseek-v4.1-flash-1017
Credits (this model): 8,462 cr
        255 turns here
```

Rules the builder holds, each with a test:

- **No 5-hour and no Weekly row, ever.** The plan has one window (monthly, subscription anniversary). Both assertions exist.
- **`LIMIT EXCEEDED` is earned by one thing: `usedPct >= 100`.** It is *not* inferred from the status word. This plan's healthy status is `active`, not `ok`; the first version tested `status !== "ok"` and therefore printed `LIMIT EXCEEDED` on a 3 % month — caught by review, now pinned by tests at 3.3 / 99.9 / 100 / 104.2.
- **A near-limit month (>= 90 %) carries the row's own `crit`/`warn` tone and no extra words** — `EXCEEDED` is never printed below 100. A vendor-cut plan (`suspended`/`blocked`) is a separate sentence, `plan suspended`, because a cut plan is not a reached quota.
- **A `null` quota prints no Monthly row at all**, even when the meter answered: without a known tier there is no denominator, and a share against an invented 100 would read as a real measurement. `undefined` usage yields `[]`.
- **`cache_write` is never read.** The parser does not carry the field; a test asserts no `cache write` and no `$0.00`.
- **The local bound is visually subordinate, not the block's headline.** It is labelled before any number, sits *after* the server's line and after the per-model table it explains, carries no `$` on its label row, states its ratio to the server's figure (`5.7× server`), and never shares a row with it. Tests pin the ordering (`bound > server` index) and the absence of a bare figure.
- **Tier is a setting.** `--plan <lite|essential|standard|pro>`, default `essential`, in `/cmd-settings` (`Qwen plan`) and overridable with `CMD_QWEN_PLAN`. The label prefers the server's `tierName` when the meter answered.
- **Three dollars stay three:** the server's usage value (`usd`, named `server`), the local upper bound (labelled, ratio-given), and the subscription's own price (`paid $10 (list $16)`).

## What I got wrong the first time

The sample I reported as the delivered shape printed `LIMIT EXCEEDED · resets 30d 13h` under a 3.3 % meter. I had relaxed the flag after taking that sample and did not re-run the builder or re-read my own quoted output, so the report shipped a claim the code no longer made — and the code was still wrong in the same direction: `exceeded: pct >= 100 || meter.status !== "ok"` treated this plan's healthy `active` as failure. Both the claim and the logic are fixed; the tests now pin the percentages, so neither can regress silently.

## Gate

```
$ cd opencode-plugin && bun test
 392 pass
 0 fail
 1866 expect() calls
Ran 392 tests across 31 files. [30.72s]

$ bun check
✓ No type errors in 83 files [120.27ms]

$ bun fmt --check
All 92 files are formatted.

$ bunx biome lint
Checked 92 files in 29ms. No fixes applied.
Found 1 info.
```

The `info` is the pre-existing `biome.json` schema-version mismatch (2.6.3 vs CLI 2.6.9) — not from this change.

**One caveat on the first full run.** On the first pass `cli.test.ts > real oduse --no-wallet exits` failed at its 30 s bound while two `quse` cargo builds were saturating the machine (`ps -Ao pcpu -r` showed `target/debug/deps/cmd_usage-…` and a `quse model --rows 1` at ~63 % each). That test passes alone (28 s) and the whole suite went green on a quiet machine. It is host load, not this change: I added no spawn and did not touch `cli.test.ts`'s spawn budget.

I skipped `cargo` entirely, as instructed — the Rust tree is mid-edit by another lane.
