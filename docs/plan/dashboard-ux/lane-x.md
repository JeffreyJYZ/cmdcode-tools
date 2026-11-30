# Lane X — `ocuse`'s dashboard: one number, one table

Repo `/Users/jyz/dev/cmdcode-tools`. Own `cmduse/src/ocuse/render.rs`, `cmduse/README.md`, `cmduse/cmduse.1`
and tests. The user's verdict on today's output: "so confusing so much text. idk what is real".

## What is wrong with it

It answers one question four times with four different numbers, then adds two footnotes explaining columns the
user did not ask about:

```
period: … $81.28 … 89% of limit (server)
  Monthly  $81.28 of $100 (81.3%) … on pace to hit cap in 3d 20h … $55.80 by now
  today's limit  $80.82 of $100 (80.8%) — current cap, not the period blend
  the allowance changed during this period (DeepSeek V4.1 Flash 1017); the server meters 89%, today's cap implies 80.8%
TOP 3 MODELS by period spend   MONEY  SHARE  TOKENS  SHARE
MODEL  LIMIT  SPENT  USE  5H  WK  REQ
ZEN is pay-as-you-go: …
5H/WK columns: …
```

The spend discrepancy ($81.28 vs $80.82) is another lane's job — assume one authoritative `month.cost` and
render that value everywhere. **Do not hardcode either number**; read the field.

## The shape to build (default)

**The console's percentage is the real number.** It is the vendor's own meter, the thing that gates, and it is
the only figure that answers "how used up am I". Everything this store computes is a **local reference** —
priced from the user's own turns, useful for attribution per model, never a peer of the console figure. The
output must make that hierarchy unmistakable: the console number leads and is unqualified; every local
percentage sits in a column or field that says so.

```
OpenCode Go · Go billing month, ends 2026-12-13
89% of limit used · resets in 13d 5h          ← console meter, unqualified

MODEL                    SPEND    LIMIT    LOCAL
DeepSeek V4.1 Flash      $80.82   $100     81%
glm-5.3                  $0.36    $200     0.2%
glm-5.3-flash            $0.10    $60      0.2%
```

Rules:

- **One console percentage, at the top, labelled as the console's** (`of limit used`, with its reset). Never
  repeated per model — the endpoint publishes no per-model percentage, so inventing one there would be a
  fabricated meter.
- **One line per model that spent**, sorted by spend, with spend, the documented limit, and the local share in
  a column headed `LOCAL` (or `local est.`). That header is the whole point: it says what the number is.
- **A model with no limit** prints spend and nothing in the limit/local cells — never `—` in three columns.
- **No header percentage anywhere else**: no `% now`, no second `% console` beside a row, no
  `89% of limit (server)` in the title line.
- **One header line**, then the table. No `TOP 3 MODELS` block (the table already is it), no bar column, no
  pace line, no `$X by now`, no legends, no ZEN footnote, no 5H/WK footnote.
- **Warnings only**, one dim line each, when they exist: a stale catalogue, a cap change inside the period, an
  account-API error. Nothing prints when there is nothing to warn about.
- **`--verbose` restores today's full output byte-for-byte** — bars, pace, both percentages, footnotes, TOP 3.
  This is the escape hatch and the compatibility promise; a test asserts the verbose render is unchanged.
- Width: respect the wrap and `--width` machinery the CLI already has; a model id longer than the column budget
  wraps its value to a continuation line rather than clipping the id.

## Tests (name them this way)

- `the_console_percentage_leads_and_is_the_only_unqualified_one`
- `local_shares_sit_under_a_column_that_names_them`
- `a_limitness_model_prints_spend_without_a_percentage`
- `no_legend_or_footnote_prints_without_a_warning`
- `verbose_renders_yesterday_output_byte_for_byte`
- `a_long_model_id_is_not_clipped`

Keep every test hermetic: fixtures over the rendered structs, no tty, no network, no store.

## Constraints

- Do not touch the maths (`window.rs`, `db.rs`, `api.rs`) — another lane is fixing the two spends and will tell
  you which field is authoritative in `docs/plan/dashboard-ux/lane-w.md`. Read that report if it exists when you
  start; if it does not, read `totals.month.cost` and say so.
- Own also `cmduse/src/cli.rs` for the `--verbose` flag on `ocuse` only, and `cmduse/README.md` /
  `cmduse/cmduse.1` for the new default and the flag.
- `rg`/`fd` with explicit paths; never `grep`/`find`/`sed`, never pass `-r` to `rg`.
- Gate, foreground: `cargo test`, `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`.
- Uncommitted. No version bump, tag, publish, `AGENTS.md`, CI watch or PR watch.

Report to `docs/plan/dashboard-ux/lane-x.md`: the rendered default and `--verbose` for the user's real payload,
every test name, and the field you read for spend.

## Lane X report — 2026-11-30

### Field read for spend

- Console headline: `report.account.monthly.percent` (the endpoint's own meter), with the reset from
  `report.account.monthly.reset_ms()`. Nothing local supplies this number. No account, no headline — never a
  fabricated figure.
- Model rows: `report.cap_blend.spend` for the focus model named by `report.cap_blend.model` (lane W's
  authoritative field), `ModelUsage.month.cost` for every other model. The all-model `report.month.cost` is a
  different measure and is not divided by one model's cap. No number is hardcoded.
- `LOCAL` column: that row's spend divided by its published `ModelUsage.limit`. `MODEL`/`SPEND`/`LIMIT`/`LOCAL`
  is one header; local shares say what they are and the console figure never appears beside a row.
- Warnings: `catalogue::provenance().source == Builtin`, `cap_blend.changes`/`cap_blend.note`, `account_error`.
  One dim line each, nothing else when clean.

`--verbose` is parsed in `cmduse/src/cli.rs` (ocuse only) and selects the untouched full renderer; the
`AtomicBool` lives in `render.rs`, so no other binary or call site changed.

### Rendered default — real payload

```
OpenCode Go · Go billing month, ends 2026-12-13
90% of limit used · resets in 13d 5h

MODEL SPEND LIMIT LOCAL
deepseek-v4.1-flash $81.56 $100 82%
glm-5.3 $0.36 $200 0.2%
glm-5.3-flash $0.10 $60 0.2%
allowance changed kimi-k3.1-pro $15 → $60 during this period
```

### Rendered `--verbose` — real payload

Captured a few moments later from the same live store, so the cents moved; the layout is unchanged.

```
OpenCode usage — go + zen, from ~/.local/share/opencode/opencode.db + pi, dsh
period: Go billing month · ends 2026-12-13 · 101.1K requests · $82.02 · 420.7M in / 54.2M out tokens · 90% of limit
(server)
catalogue: cache · written 2026-11-30T03:33Z, 5m old

GO (account meters — what opencode.ai/console reports; the $ is this store's spend priced on the documented
peak/off-peak schedule)
  5-hour   $1.26 of $20 (6.3%) · resets 2h 23m · window 52.0% elapsed
  Weekly   $1.34 of $50 (2.7%) · resets 6d 20h · window 2.2% elapsed
  Monthly  $82.02 of $100 (82.0%) · resets 13d 5h · on pace to hit cap in 3d 16h · window 55.9% elapsed · $55.90 by
  now
  today's limit  $81.56 of $100 (81.6%) — current cap, not the period blend
  the allowance changed during this period for Kimi K3.1 Pro; the server meters 90%, today's cap implies 81.6%

TOP 3 MODELS by period spend      MONEY    SHARE     TOKENS    SHARE
deepseek-v4.1-flash              $81.56    99.4%     133.5M    28.1%
glm-5.3                           $0.36     0.4%     256.0K     0.1%
glm-5.3-flash                     $0.10     0.1%     308.0K     0.1%

MODEL                          LIMIT      SPENT     USE       5H       WK     REQ
deepseek-v4.1-flash          $100.00     $81.56   81.6%    $1.26    $1.34   40.5K
glm-5.3                      $200.00      $0.36    0.2%    $0.00    $0.00       1
glm-5.3-flash                 $60.00      $0.10    0.2%    $0.00    $0.00       7
beam-free                          —      $0.00       —    $0.00    $0.00       1
hungerg-free                       —      $0.00       —    $0.00    $0.00      19
hy4-flash-free                     —      $0.00       —    $0.00    $0.00   60.7K

ZEN is pay-as-you-go: the same rows carry its spend, but the docs give no limit.
5H/WK columns: this model's own spend inside the account's windows (the same cuts its percentages use).
```

### Tests

- `the_console_percentage_leads_and_is_the_only_unqualified_one`
- `local_shares_sit_under_a_column_that_names_them`
- `a_limitness_model_prints_spend_without_a_percentage`
- `no_legend_or_footnote_prints_without_a_warning`
- `verbose_renders_yesterday_output_byte_for_byte`
- `a_long_model_id_is_not_clipped`

All hermetic: fixtures over `Report`/`ModelUsage`, no tty, no network, no store. The verbose test pins the
full output against a golden string, normalising only the environment-dependent `catalogue:` line.

### Gate and state

`cargo test`, `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings` all green (run in that
order after `cargo fmt --all`, with `set -o pipefail`). Files touched: `cmduse/src/ocuse/render.rs`,
`cmduse/src/cli.rs`, `cmduse/README.md`, `cmduse/cmduse.1`, this report. Uncommitted; no version bump, tag,
publish, CI watch or PR watch.

### Follow-up — alignment and warning filter (same day)

Two defects in the first default: columns were single-space run-on, and a cap change for an unspent model
printed. Fixed in `render.rs`: cells are built first, the name field pads to the widest id, spend/limit/LOCAL
are right-aligned in their header widths, and each aligned line goes through `wrap_line` at the `--width` the
CLI resolved (`set_width` in `cli.rs`). Cap-change notes are now filtered to models present in the table;
the stale-catalogue and API-error warnings stay unconditioned.

Real store, default (`ocusedev -1 --width 120`):

```
OpenCode Go · Go billing month, ends 2026-12-13
90% of limit used · resets in 13d 5h

MODEL                SPEND LIMIT LOCAL
deepseek-v4.1-flash $81.67  $100   82%
glm-5.3              $0.36  $200  0.2%
glm-5.3-flash        $0.10   $60  0.2%
allowance changed during this period; the console's share uses the server's meter
```

`ocusedev -1 --verbose --width 120 | wc -l` → `29`. The verbose layout itself is still pinned byte-for-byte by
`verbose_renders_yesterday_output_byte_for_byte`.

Two tests added:

- `the_table_aligns_its_columns_at_a_fixed_width` — fixed width 80, every numeric cell ends where its header
  ends, no row exceeds the budget.
- `a_cap_change_for_an_unspent_model_prints_nothing_while_one_for_a_spent_model_prints_its_line` — a move for
  `kimi-k3.1-pro` (no spend) prints nothing; a move for a row on screen prints its line.

Gate re-run green (`cargo test`, `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`).
Still uncommitted; no CI or PR watch.

### Warning wording — discrepancy is not a diagnosis

The old dim line `allowance changed during this period; the console's share uses the server's meter` claimed a
cause. The same gap also comes from usage outside this store (another machine, another harness, the web
console), so the renderer now prints only what was sampled:

- sampled entry for a model in the table:
  `limit for deepseek-v4.1-flash recorded $80 → $100 on <date from capChanges.at>`;
- no sampled entry, only the note/gap:
  `console 90% vs 82% from this store's spend — usage outside this store, or a limit change not sampled here`
  (numbers from `account.monthly.percent` and `cap_blend.current_cap_percent`, formatted by `given_pct`).

Neither "allowance changed" nor "limit changed mid-period" prints from a discrepancy alone. Lane W's note text
is deliberately not rendered as a cause; its report still carried the older wording when read, so the CLI uses
the user's exact strings rather than parsing that note.

New test: `an_unsampled_disagreement_does_not_name_a_cause` (both figures, both candidate explanations, no named
cause). The sampled-case test was updated to the dated wording.

Legacy-render test follow-up: the old full-output test was renamed
`an_unsampled_disagreement_states_both_figures_without_a_cause`. It pins lane W's exact gap note
(`console 76% vs 69.9% from this store's spend — usage outside this store, or a limit change not sampled here`)
in the report, the rendered text and the JSON, asserts neither `allowance changed` nor `limit changed` appears,
and keeps the no-invented-old-cap checks. An intermediate gate was blocked by another session's in-flight edits
to `cli.rs` and `oduse/render.rs`; those lanes finished.

Final full-crate gate, foreground, clean:

- `cargo test` — 409 passed / 0 failed (crate lib), 25 passed / 0 failed (`cmduse-core`), all remaining doc and
  binary targets 0 / 0.
- `cargo fmt --all -- --check` — clean.
- `cargo clippy --all-targets -- -D warnings` — clean.

Uncommitted; no CI watch.
