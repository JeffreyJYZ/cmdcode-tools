# Lane W — one period spend, not two

Repo `/Users/jyz/dev/cmdcode-tools`, `cmduse/src/ocuse/**`. Correctness first; a redesign on top of two
different answers would just move the confusion.

## The number the user sees

`ocuse -1`, one period (2026-11-13 → 2026-12-13), one model dominating:

```
period:  … 100.3K requests · $81.28 …
  Monthly  $81.28 of $100 (81.3%) …
  today's limit  $80.82 of $100 (80.8%)
TOP 3 MODELS  deepseek-v4.1-flash  $80.82  99.4% …
MODEL         deepseek-v4.1-flash  $100.00  $80.82  80.8% …
```

Two spends for the same period, $0.46 apart, and every percentage is computed from whichever one its line
happened to use. That is why nothing on the screen agrees.

## Task

1. **Find where each figure comes from**, with `file:line`: the `period:` header total, the `Monthly` meter row,
   the `today's limit` row, the per-model table row, and `TOP 3 MODELS`. Suspects: different period cuts
   (account month vs local month), a different model filter, reasoning or cache-write terms priced in one path
   and not the other, or a total that includes turns the per-model table drops.
2. **Decide which one is correct and why**, then make every surface read that one value. State the decision and
   the evidence in the report — do not average the two or pick the larger.
3. **Prove the difference is gone**: on this machine, the header total, the meter row, the today's-limit row and
   the model row must agree to the cent, and the percentages must be arithmetically consistent with them. If a
   residual difference is legitimate (for example a model the table hides), it must be named, not absorbed.
4. **Keep `--json` fields stable in meaning**: `totals.month.cost`, `models[].month.cost`,
   `account.monthly.*`. If a field was wrong, say which and correct it; if a field was right and the renderer
   lied, fix the renderer and leave JSON alone.
5. **Tests** named for the invariant, e.g.
   `one_period_spend_feeds_the_header_and_appear_as_an_account_total`,
   `a_model_row_and_its_account_row_agree_to_the_cent`,
   `a_percentage_is_computable_from_the_dollars_beside_it`. If the two figures were legitimately different,
   the test pins the *relationship*, not equality.

## Constraints

- Own `cmduse/src/ocuse/window.rs`, `ocuse/db.rs`, `ocuse/api.rs`, `ocuse/zen.rs` if the maths lives there, and
  their tests. **Do not edit `ocuse/render.rs`** — another lane is redesigning it right now and will read your
  chosen field; publish the decision in your report as "the authoritative spend is X" so the renderer can use it.
- `cmduse-core` changes only if the maths belongs there (pure, unit-tested).
- `rg`/`fd` with explicit paths; never `grep`/`find`/`sed`, never pass `-r` to `rg`.
- Gate, foreground: `cargo test`, `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`.
- Uncommitted. No version bump, tag, publish, `AGENTS.md`, CI watch or PR watch — report and return.

Report to `docs/plan/dashboard-ux/lane-w.md`.

## Lane W report — 2026-11-30

### Where each figure came from

Line numbers are from the files as read this turn. `render.rs` is being edited
by the other lane concurrently, so its lines may move; the expressions named
here are stable.

| Surface | Expression | What it actually is |
| --- | --- | --- |
| `period:` header total | `money(report.month.cost)` (was `render.rs:475`, now `render_verbose` at `render.rs:615`) | Sum of every model's spend in the period, all local clients |
| `Monthly` meter row | `RowSpec.used = &report.month` (`render.rs:746`), dollars at `money(spec.used.cost)` (`window_line`), cap from `window_caps` (`render.rs:249`) = `report.models.first().limit × share` | All-model dollars divided by **one model's** cap: the actual defect |
| `today's limit` | `money(blend.spend)` (`render.rs:775`) | `focus.month.cost`, the biggest spender with a published cap (`window.rs:536`) |
| `MODEL` row | `money(model.month.cost)` (`render.rs:365`) | That model's own spend, built by `entry.month.add` (`window.rs:412`) from the same rows and price as `report.month` |
| `TOP 3 MODELS` | `money(model.month.cost)` and `pct(model.month.cost, total_cost)` with `total_cost = report.month.cost` (`render.rs:315, 338`) | Correct: one model's share of the all-model period total |

Both totals price each turn through the same `catalog.price(...)` call
(`window.rs:365-375`); `Totals::add` puts `reasoning` inside `output` once
(`window.rs:31-37`). There is no cache-write or reasoning term counted in one
path and not the other, and no different period cut between them.

### Decision and evidence

The two figures are different measures, not two versions of one number. On
this machine at 03:29 UTC the JSON read:

- `totals.month.cost` = `81.681159122` — all models;
- `models[deepseek-v4.1-flash].month.cost` = `81.220920402` — one model;
- `glm-5.3` = `0.35898492`, `glm-5.3-flash` = `0.1012538`.

`81.681159122 - 81.220920402 = 0.46023872`, exactly the two GLM models. The
$0.46 is other capped spenders, not rounding, double pricing, or a filter.

What is wrong is the `Monthly` row pairing: it divides the all-model total by
one model's $100 cap, producing `81.5%` beside the same cap whose correct
share is `81.2%`. That single mismatched division is why nothing agreed.

**The authoritative spend is `report.cap_blend.spend`** — currently
`$81.220920402`, the period spend of the focus model
`deepseek-v4.1-flash`. It must be printed only beside
`report.cap_blend.current_cap` (`$100`) and with
`report.cap_blend.current_cap_percent` (`81.2%`). The header share, the
`Monthly` row, `today's limit` and the model row must all read this value.
`report.month.cost` remains the all-model period total for `totals.month.cost`,
`summary` and the `TOP N` share denominator; label it "all models" and never
divide it by one model's cap. The residual `$0.46` is other models' spend and
is named, not absorbed.

### Changes (only `cmduse/src/ocuse/window.rs`)

- `cap_model(report)` (`window.rs:66`) resolves the one capped spender once:
  the biggest spender in the period that publishes a limit. Free and Zen-only
  models cannot supply a cap.
- `build` (`window.rs:441`) now fills `cap_blend.spend`, `.model`,
  `.current_cap` and `.current_cap_percent` from that model. This also fixes
  the MCP path: `mcp.rs` calls `build` without `apply_cap_history`, so its
  cap row previously had `$0` and no cap even when the CLI showed $100.
- `apply_cap_history` keeps the focus consistent with `cap_model`, and no
  longer lets a cap-change sample for a model with no spend in the period
  replace the spend beside the displayed cap.
- The no-spans note now names the model that actually moved. The live note was
  attributing a `kimi-k3.1-pro` change to DeepSeek; it now reads `the
  allowance changed during this period for Kimi K3.1 Pro; the server meters
  89%, today's cap implies 81.2%`.
- No change to `db.rs`, `api.rs`, `zen.rs`, `render.rs` or JSON emitters.

Tests added in `window.rs`: `one_period_spend_feeds_the_account_row_and_the_model_row`,
`a_percentage_is_computable_from_the_dollars_beside_it`,
`the_authoritative_spend_is_ready_before_cap_history_is_applied`, and
`a_change_on_an_unused_model_keeps_the_spending_models_cap`. They pin the
relationship (all-model total = focus spend + named residual) and the
arithmetic (`share_of(spend, cap)` equals both the blend's current-cap
percentage and the model row's `USE`), not an equality between two different
scopes.

### JSON meaning

No key changed meaning or disappeared. `totals.month.cost` and `summary.cost`
stay the all-model total; `models[].month.cost` stays per-model;
`account.monthly.percent` stays the server's number; `currentCapPercent` is
the one computed from the authoritative spend and cap; `capChanges` is
unchanged. The renderer must not repurpose `totals.month.cost` as a per-model
figure to force agreement.

### Proof and gates

A fresh `target/debug/ocusedev -1 -p --json` after the change prints
`currentCapPercent: 81.2`, `currentCap: 100`, `models[0].month.cost:
81.220920402` and `totals.month.cost: 81.681159122`; 81.220920402 ÷ 100 is
81.2% after the family's multiply-round, and the residual equals the two GLM
models to eight decimals. The other lane's new default `render_dashboard`
already prints model spends rather than a second total; the legacy verbose
frame is unchanged and still carries the old pairing, which the renderer lane
owns.

`cargo test` — green (387 library tests in the last run, plus all binaries and
doc tests). `cargo fmt --all -- --check` — clean. `cargo clippy -p cmd-usage
--lib -- -D warnings` — clean. `cargo clippy --all-targets -- -D warnings` —
clean on the final run; an earlier run briefly failed on a warning in the other
lane's in-flight `render.rs:3328` (`manual_range_contains`), which that lane
fixed before this report was written.

### Correction — a gap is a discrepancy, not a diagnosis

The old note asserted `the allowance changed during this period` from a
discrepancy alone. That is a claim, not a fact: the same gap is produced by a
limit change and by usage this store never saw (another machine, another
harness, the web console). `apply_cap_history` now produces exactly two kinds
of note, and `account.monthly.note` in JSON carries the same string:

- No sampled `capChanges` entry for the displayed model, console share and
  local spend share more than a point apart:
  `console 90% vs 82.0% from this store's spend — usage outside this store, or a limit change not sampled here`
- A change this store actually sampled for the displayed model inside the
  period, with the day it was recorded:
  `limit for deepseek-v4.1-flash recorded $80 → $100 on 2026-11-19`

A change sampled for a different model no longer becomes a cause claim on this
row; it falls into the first case. Tests added:
`an_unsampled_disagreement_does_not_name_a_cause` and
`a_sampled_change_is_stated_with_its_date`; the earlier unused-model test now
asserts the exact disagreement string.

`render.rs` (the other lane's file) still has two hardcoded causal phrases that
this lane may not edit: the compact warning at `render.rs:635-640` prints
`allowance changed during this period; the console's share uses the server's
meter` whenever a note exists, and `render_verbose` at `render.rs:880-891`
prints `allowance raised $80 → $100 during this period` for sampled entries.
The first must display `cap_blend.note` verbatim or be removed; the second is a
sampled fact but lacks the recorded date. Its tests at `render.rs:1959-1996`
still expect the old wording and need updating alongside.

Gate status after this correction: `cargo fmt --all` applied cleanly. Test and
clippy runs are blocked by the other lane's in-flight compile break —
`arkuse/render.rs:146` had an unclosed delimiter and `cli.rs:180-181` called
`set_verbose` on modules that do not define it — in files this lane may not
edit. Re-run the full gate once that tree compiles.
