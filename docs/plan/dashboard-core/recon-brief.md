# Recon brief: what the dashboards lost, and where the renderers duplicate

Read-only. No edits, no commits, no pushes, no GUI launches. `rg` and `fd` with explicit paths only, never `grep`, `find` or `sed`.

## Question

Every installed dashboard was narrowed by two commits in `~/dev/cmdcode-tools`:

- `068d2c9` feat(cmduse): one number and one table on every dashboard (#52)
- `5acc3fa` fix(cmduse): honest, non-duplicated meters on every dashboard (#53)

The owner's complaint is that the info density dropped across `cmduse`, `ocuse` and `arkuse`, when all he asked for was fewer explanation lines in `ocuse`. I need an exact inventory before rebuilding.

## What to produce

`docs/plan/dashboard-core/recon.md` with four sections, each backed by quoted command output or a `file:line` citation:

1. **Field inventory, per binary.** For each of `cmduse`, `ocuse`, `arkuse`, `oduse`, `quse`: every row and figure the dashboard renders at `cdda454` (the commit before #52) versus at `HEAD`. Mark each as kept, dropped, or moved. Get the before state from `git show cdda454:cmduse/src/...` and the after from the working tree, then run the installed binary `-1 --width 80` to see what actually reaches the terminal.
2. **What a reader lost.** Only the rows a user acts on: windows with their resets, the credit or dollar figures, per-model spend against a limit, local-versus-server source words, the warnings that explained a gap. Leave out cosmetic ones.
3. **Renderer map.** For each binary, name the module and functions that draw the frame, the meter rows, the model table and the footnotes, and say which of those are the same algorithm copy-pasted versus genuinely different. Count duplicated blocks with `rg` so the figure is measured, not estimated.
4. **Proposed shared shape.** One core renderer that takes a neutral frame model (header, window rows, a model table, a footer, each row carrying a source word) and renders it once; list exactly which fields each binary must supply, and which additions are source-forced (cmduse's credit pool, ocuse's per-model limit column, arkuse's AFP windows, oduse's credits and wallet, quse's single month). Flag any place where a shared row would have to print a different word per binary, and how the model should carry it.

## Rules

- Quote the command that produced every number.
- No speculation about intent; describe behaviour and files.
- Do not propose code beyond the frame model's field list.