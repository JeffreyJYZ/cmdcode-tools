# Brief: the Qwen sidebar must say why its meter is missing, and price its own models

Work in `~/dev/cmdcode-tools/opencode-plugin`. Scope: `src/sidebar/` and its tests. Do not touch `cmduse/`, `core/` or any other package.

## What is wrong, measured now

`qwencloud auth status` answers `{"authenticated": false, "reason": "token_expired"}`, so `quse -1 --json` returns:

```json
"meter": null,
"meterSource": null,
"meterError": "not logged in to Qwen Cloud (Token expired. Run: qwencloud login); run `qwencloud auth login`",
"periodLabel": "calendar (inferred)"
```

The rendered section in the TUI is therefore:

```
Qwen Cloud
Plan: Essential · credits plan
Period: 3.7K turns · 1212.6M tokens
  upper bound (cache at input)
  $365.48
  paid $10 (list $16)
─────────────────────────────────────
Model: deepseek-v4.1-flash-1017
Credits (this model): unpriced
  3.7K turns here
```

Two defects, both in our code:

1. **The meter failure is silent.** `meterError` is present and actionable (the user can run one command and fix it), yet no row appears. `actionableAccountError()` does not recognise this class. It must recognise an expired or missing vendor login the way it recognises a missing or expired API key, and the section must print one line naming the fix, e.g. `usage API: token expired — run qwencloud auth login`. A caller reading the sidebar must never be left believing the local numbers are the plan's.
2. **`Credits (this model): unpriced`** comes from looking pricing up in the mpc catalogue, which carries no Qwen model ids. Price from `quse`'s own catalogue instead (`quse models --json`, or the `models` array in `quse -1 --json`), and keep `—` with a stated reason only when the rate genuinely does not exist.

## Constraints

- The local totals are correct and must not be "fixed". `quse -1 --json` reports 3,685 turns and 1,213,441,990 tokens for Dec 1 to now, and `opencode.db` holds 3,705 `qwencloud-token-plan-tmp` assistant rows in that window. Do not change aggregation, windows, or the conservative `usdUpperBound` maths.
- With no server meter, the block must not lead with the local upper bound as though it were plan spend. Label the source in the same words `quse` uses (`upper bound (cache at input)`, `local estimate`), and make the missing meter explicit.
- Keep every existing rendering with a live meter byte-identical apart from the added error row when there is no error (which there is not, in that case).
- Never invent a cache rate, a percentage, or a quota. A window with no reading prints `—` or a stated reason, never `0%`.
- `rg`, never `grep` or `find`; explicit paths, never a sweep from `/` or `~`.

## Tests

- Fixture built from the real `quse -1 --json` above (meter null plus that `meterError`): assert the fix line renders, assert no percentage or credits figure is invented, assert the upper bound is labelled.
- Fixture with a live meter: assert the section is unchanged and no error row appears.
- A `quse models --json` fixture: assert the model line prices `deepseek-v4.1-flash-1017` from its own rate, and that an id with no published rate renders `—` and not `unpriced`.

## Gate

Run in the foreground and wait for each: `bun test`, `bun check`, `bun fmt --check`, `bunx biome lint` (in `opencode-plugin`). Also run the real `quse -1 --json` and `quse -1 --json --no-api` against the installed binary and paste the rendered rows for both.

Do not commit, push, tag or publish. Do not run an interactive `qwencloud login`.

Report to `docs/plan/qwencloud-usage/lane-sidebar-meter-report.md`, and reply with the before/after rows and the gate output.