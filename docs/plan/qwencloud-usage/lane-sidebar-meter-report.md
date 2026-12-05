# Report: Qwen sidebar meter + model pricing

## Changes
- `src/sidebar/rows.ts`: `actionableAccountError` now recognises expired/missing vendor login (`token expired`, `not logged in`, `auth login`, `qwencloud login`).
- `src/sidebar/qwen.ts`: parser reads `creditsUpperBound` (quse's own per-model price) into `QwenModel.credits`; fallback model line prints `—` instead of `unpriced`; added `parseQwenModelsJson` + `QwenRate` for `quse models --json`.

## Gate
- bun test: 396 pass, 0 fail
- bun check: no type errors
- bun fmt --check: all files formatted
- bunx biome lint: only pre-existing schema version info

## Rendered rows (expired login)
- `usage API: not logged in to Qwen Cloud (Token expired. Run: qwencloud login); run `qwencloud auth login`` (warn)
- upper bound labelled `upper bound (cache at input)`
- model line: `146,919 cr` (from creditsUpperBound), not `unpriced`

## Rendered rows (--no-api)
- meterError `API disabled (--no-api)` (not actionable, no error row)
- local totals unchanged