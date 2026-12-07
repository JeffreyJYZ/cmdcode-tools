# Lane report: dashboard docs (cmduse README + man page)

Status: done. Both owned files updated, documentation gate green.

## Files

- `cmduse/README.md`
- `cmduse/cmduse.1`

No source, no `AGENTS.md`, no other package touched. Nothing committed.

## What changed

### README

- **Quick start**: the old three-line frame is replaced with the current
  `cmduse` frame, and the per-model panel is shown as its own example
  (`By model (local sessions)` / `MODEL REQS TOKENS COST` / a `TOTAL` row).
  The paragraph now says a window with no reading prints its note or `—`,
  never `0%`, and points at the new dashboard section. The account-vs-local
  gap sentence is gone: the current adapter prints no such line.
- **New `## The dashboard` section** (between Quick start and Usage):
  one renderer backs all five dashboards and each binary supplies only its own
  rows; the layout order (header, headline window, secondary windows, gauge,
  period summary, per-model table, footnotes, error last); the per-binary table
  columns; and the four rules (a window per percentage, server percentages
  verbatim, a missing reading is `—` never `0%`, every figure names its
  source).
- **quse example** refreshed to the current frame (`Qwen Cloud · Essential ·
  ends …`, `Models`, the credit-rate footnote).
- **ocuse paragraphs**: the `LOCAL` column claim became `USE`, and "reuse
  `cmduse/src/render.rs`" became the shared frame renderer. Their pre-existing
  em dashes on the touched lines were replaced with commas, parentheses and
  colons.

### Man page

- `.SH SUBCOMMANDS`: "closes with" became "carries … followed by one footnote
  per fact", and the claim that the panel is the same one `ocuse`/`arkuse` show
  became a cross-reference to the shared frame, since their columns differ.
- `.SH THE LIVE DASHBOARD`: the "clipped to width" sentence now describes word
  wrapping for prose and unwrapped table rows.
- New `.SS The shared frame`: the same facts as the README section at man-page
  level (one renderer, layout order, per-binary columns, four rules).
- `.SS Layout (default)`: rewritten to the current frame, with a real frame
  example, the `By model (local sessions)` table shape, and no account-vs-local
  gap claim.

## Evidence used

- The adapter code in the working tree (`cmduse/src/render.rs`,
  `ocuse/render.rs`, `arkuse/render.rs`, `oduse/render/dash.rs`,
  `quse/render/dash.rs`, `quse/render/models.rs`) and `cmduse/src/frame/`.
- The measured frames in `lane-adapter-cmd-qwen-report.md` (cmduse and quse,
  `-1 --width 80`).
- `docs/plan/dashboard-core/BRIEF.md` for the layout contract and rules.

The arkuse/oduse/ocuse adapter migrations were still in flight while this lane
ran, so the column lists come from the adapter code as it stood; if a lane
changes a column, the per-binary table in both files is the one place to update.

## Gate

`bun test` in `website/` (the structure test `website/test/readmes.test.ts`
pins every README skeleton):

```
$ cd website && bun test test/readmes.test.ts
bun test v1.4.5 (a7733435c)

 7 pass
 0 fail
 102 expect() calls
Ran 7 tests across 1 file. [14.00ms]
```

No doctest references `cmduse/README.md` or `cmduse/cmduse.1`
(`rg -n 'README|cmduse\.1' --glob '*.rs' cmduse core` returned nothing), so
`cargo test -p cmd-usage --doc` has nothing to check against them; run anyway:

```
$ cargo test -p cmd-usage --doc
   Doc-tests cmd_usage

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

`mandoc -T lint cmduse/cmduse.1` reports only STYLE notes for input lines over
80 bytes, the same class the existing page carries; no structural error.

## AGENTS bullet (not applied by this lane)

- **A new dashboard binary must supply a `Frame` and never draw its own rows**: one renderer owns the layout, so a second drawing path is how the five dashboards drift apart.
