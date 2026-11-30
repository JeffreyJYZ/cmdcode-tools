# Lane Y — the same dashboard on `cmduse`, `arkuse`, `oduse`

Repo `/Users/jyz/dev/cmdcode-tools`. `ocuse`'s default dashboard was just redesigned (uncommitted, in the tree:
`cmduse/src/ocuse/render.rs`, `cmduse/src/cli.rs`, README, man page). Read its brief
`docs/plan/dashboard-ux/lane-x.md` and the two reports next to it (`lane-w.md`, `lane-x.md`) before you start —
they carry the shape and the reason.

## Why

This repo's rule is that a user-facing capability lands on all four binaries in the same effort. Right now
`ocuse` prints the compact default and the other three print yesterday's wall of text.

## The shape (identical contract, per-binary source)

```
<bin> · <period label>, ends <date>
<console percent>% of limit used · resets in <duration>          <- the vendor meter, unqualified

MODEL                    SPEND    LIMIT    LOCAL
<model>                  $x.xx    $y        z%
```

- One console/account percentage at the top — from the account API where that binary has one. **Where a binary
  has no account meter** (arkuse's AFP comes from `arkcli`, oduse has no per-window usage API, cmduse's numbers
  are account totals), use that binary's own authoritative figure and name it precisely: never invent a
  percentage, and never present a local estimate in the same position with the same styling as a vendor meter.
  If the only honest option is dollars, print dollars, not a fake percentage — say which in the report.
- Per-model rows: spend, documented limit, and the local share under a `LOCAL` column. A row without a limit
  prints spend and blanks.
- No `TOP 3 MODELS`, no bar column, no pace line, no legends, no footnotes — warnings only, one dim line each.
- `--verbose` restores each binary's current output **byte-for-byte**; a golden test per binary pins it.

## Constraints

- Own `cmduse/src/cmduse/**`, `cmduse/src/arkuse/**`, `cmduse/src/oduse/**` render paths, `cmduse/src/cli.rs`
  (the two flags), `cmduse/README.md`, `cmduse/cmduse.1`, and your docs paths.
- **Do not touch `cmduse/src/ocuse/**`** — it is finished; read it for the shape, do not edit it.
- `bun parity` must pass: the flag surface stays equal across the four (`--verbose` on each, and any source-forced
  difference gets a reasoned `ALLOW` entry in `scripts/check-parity.ts`).
- `rg`/`fd` with explicit paths; never `grep`/`find`/`sed`, never pass `-r` to `rg`.
- Gate, foreground: `cargo test`, `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`,
  `bun parity`.
- Uncommitted. No version bump, tag, publish, `AGENTS.md`, CI watch or PR watch.

Report to `docs/plan/dashboard-ux/lane-y.md`: the rendered default and `--verbose` for each of the three, the
authoritative figure each uses and why, every test name, and the parity verdict.

## Lane Y report — 2026-11-30

### Authoritative figure each binary uses, and why

- `cmduse` — the account API's monthly credit pool: `$ (cap − remaining monthly credits) of $cap monthly credits used (account)` with the subscription end as the reset. No console percentage exists here, so **no percent is invented**. A per-model table appears only when this machine actually recorded spend (a row rounding to `$0.00` is not data), under a header naming the source: `MODEL SPEND (local sessions)`. A gap against the account total prints both figures and attributes it only to `usage outside this store (another harness or machine)` — this source has no per-model limits that could move. The account's `summary.total_cost` supplies the gap figure; nothing is hardcoded.
- `arkuse` — the control plane's monthly meter from `arkcli usage plan`: `{}% of limit used` printed as served (`53`, never `53.0`) with its own reset. With no profile/API answer, the headline is `{} AFP this month (local estimate)` — the plan's own currency, not a fabricated share. ARK caps the plan, not a model, so the table prints only `MODEL SPEND`; no blank `LIMIT`/`LOCAL`, no footnote, and no account-vs-local gap line.
- `oduse` — the account's own `billing/snapshot` 5-hour window (or weekly when that is the only one): `{}% of 5-hour credits used` from the server's remaining/limit credits, with the server's `resetsAt` as the countdown. With no session cookie there is no per-window usage API, so the headline is `$X credits this month (local estimate)` — dollars, not a fake percentage. Caps are per model class, so the table prints only `MODEL SPEND`; no blank columns, no footnote, no account-vs-local gap line.

Only `ocuse` has documented per-model limits that can move, so only its two-cause wording
(`usage outside this store, or a limit change not sampled here`) appears, and only a sampled
`capChanges` entry inside the period may be stated as a dated fact. None of these three samples cap
changes, so none prints that line. Each has a test proving no explanatory footnote or cause claim is
rendered in the default output.

### Rendered default — real payload

`cmdusedev -1 -p` (live account API; this machine's only local row rounds to `$0.00`, so no table):

```text
Command Code · GOAT, ends 2026-12-05
$60.88 of $70.00 monthly credits used (account) · resets in 5d 0h
```

`ocusedev -1 -p` (unchanged reference shape):

```text
OpenCode Go · Go billing month, ends 2026-12-13
91% of limit used · resets in 13d 4h

MODEL                SPEND LIMIT LOCAL
deepseek-v4.1-flash $82.62  $100   83%
glm-5.3              $0.36  $200  0.2%
glm-5.3-flash        $0.10   $60  0.2%
console 91% vs 82.6% from this store's spend — usage outside this store, or a limit change not
sampled here
```

`arkusedev -1 -p` (no `agent-plan` arkcli profile on this machine, so the named local estimate):

```text
Volcengine ARK · calendar month, ends 2026-12-01
35,803 AFP this month (local estimate)

MODEL SPEND
deepseek-v4.1-flash 35,803 AFP
usage API: no agent-plan arkcli profile
```

`odusedev -1 -p` (no session cookie, so dollars as the named local estimate):

```text
OpenDesign · calendar month, ends 2026-12-01
$12.68 credits this month (local estimate)

MODEL SPEND
deepseek-v4.1-flash $12.62
deepseek-v4.1-flash-eco $0.06
```

### Rendered `--verbose` — real payload

`cmdusedev -1 -p --verbose` (captured moments later; cents moved):

```text
Command Code Usage · GOAT · active
Period ends 2026-12-05
Credits: $9.22 / $70.00 monthly, $0.09 purchased, $0.00 free
Monthly: 86.8% ($60.78 / $70.00) · resets in 5d 1h · on pace to hit cap in 3d 18h · window 83.2%
elapsed · $58.24 by now
5-hour: 2.2% ($0.31 / $14.00) · resets in 3h 34m · window 28.5% elapsed
Weekly: 1.6% ($0.57 / $35.00) · resets in 4d 7h · window 38.2% elapsed
Period: 34663 requests, $60.79, 8486.0M in/19.8M out tokens · 86.8% of credits

By model (local sessions)
 Model                              Reqs     Tokens       Cost
 deepseek/deepseek-v4.1-flash          1      37.3K      $0.00 100.0%
```

`arkusedev -1 -p --verbose`:

```text
Volcengine ARK usage — agent plan Medium, from ~/.local/share/opencode/opencode.db
period: 2026-11-01 · ends 2026-12-01 · 1.4K requests · 35,803 AFP (¥71.61) · 6.1M in / 431.0K
out tokens
plan: Medium ¥200.00 · 100,000 AFP/mo · CNY · local estimate windows

AGENT PLAN (estimated locally: no control-plane answer, so AFP alone)
   usage API: no agent-plan arkcli profile
  5-hour   0 / 10,000 AFP · 0.0% of limit (est.) · ¥0.00 · 0 requests
  Weekly   0 / 35,000 AFP · 0.0% of limit (est.) · ¥0.00 · 0 requests
  Monthly  35,803 / 100,000 AFP · 35.8% of limit (est.) · ¥71.61 · 1.4K requests · resets 19h
  54m · window 97.2% elapsed · 97,200 by now

TOP 3 MODELS by month AFP          AFP    SHARE     TOKENS    SHARE
deepseek-v4.1-flash             35,803   100.0%       6.6M   100.0%

MODEL                         COEF       AFP     REQ
deepseek-v4.1-flash           1.25    35,803    1.4K

AFP = (input + cache_read + output) × coefficient / 10,000; the coefficient is the plan's own and a
promo halves it until its date.
Windows are rolling 5h / 7d / calendar month cuts, local only — not the control plane's anchors.
```

`odusedev -1 -p --verbose`:

```text
OpenDesign usage — credits, from ~/Library/Application Support/Open
Design/namespaces/release-stable/data/app.sqlite (app + opencode)
period: calendar month · ends 2026-12-01 · 10.1K requests · $12.68 credits · 22.6M in / 2.4M out
tokens
catalogue: cache, 3h old · 46 rows live · 4 in the price list with no published multiplier (not
listed)
wallet: daemon not running at http://127.0.0.1:7456 (Connection refused (os error 61))

DESIGN Go $220.00/month · $55.00/week · $18.00/5h · 10 concurrent (per model: Flash $120.00/mo;
Eco $220.00/mo)
  windows: local estimate — no session cookie
  5-hour   $0.00 · 0.0% of $18.00 · rolling 5h
  Weekly   $0.00 · 0.0% of $55.00 · rolling 7d
  Monthly  $12.68 · 10.6% of $120.00 (Flash caps; Eco would be $220.00) · ends 2026-12-01 · no
  period anchor

MODEL                        MULT    CREDITS   SHARE       5H       WK     REQ
deepseek-v4.1-flash          x0.5     $12.62   99.5%    $0.00    $0.00   10.1K
deepseek-v4.1-flash-eco      x0.27      $0.06    0.5%    $0.00    $0.00      59

credits = list-price $ x the model's multiplier; cache reads priced from Open Design's published
model-prices list. Only a rate with no published source is an estimate, and any turn priced that way
is counted below.
```

### Tests

`cmduse/src/render_tests.rs`: `the_account_total_leads_and_is_the_only_headline_figure`,
`local_model_rows_sit_under_a_column_that_names_them`, `no_explanatory_footnote_in_the_default_dashboard`,
`no_local_rows_print_no_table_and_no_footnote`, `no_legend_or_footnote_prints_without_a_warning`,
`an_unsampled_disagreement_does_not_name_a_cause`, `a_long_model_id_is_not_clipped`,
`verbose_renders_yesterday_output_byte_for_byte` (golden over `render_plain_verbose`).
`cmduse/src/cli_tests.rs`: `verbose_is_shared_by_all_four`.

`cmduse/src/arkuse/render.rs` tests: `the_meter_leads_and_is_the_only_headline_percentage`,
`local_rows_sit_under_a_column_that_names_them`, `no_explanatory_footnote_in_the_default_dashboard`,
`a_long_model_id_is_not_clipped`, `verbose_renders_yesterday_output_byte_for_byte` (golden).
`cmduse/src/oduse/tests/render.rs`: `the_account_meter_leads_and_is_the_only_headline_percentage`,
`local_rows_sit_under_a_column_that_names_them`, `no_explanatory_footnote_in_the_default_dashboard`,
`a_long_model_id_is_not_clipped`, `verbose_renders_yesterday_output_byte_for_byte` (golden; only the
catalogue provenance line is normalized). All hermetic: fixtures over the render structs, no tty,
no network, no store.

### Gates and state

`cargo fmt --all -- --check` clean; `cargo clippy --all-targets -- -D warnings` clean;
`cargo test` **PASS** — 411 tests, 0 failed (the earlier stale `ocuse` assertion was fixed by lane W);
`bun parity` **PASS** — 4 binaries, 32 flags, 13 allowed differences, `--verbose` present on all four
with no new `ALLOW` entry. All four binaries were rebuilt and re-run on the live payload; the outputs
above are the final ones. No `ocuse/**` file was edited by this lane.

Touched: `cmduse/src/cli.rs`, `cmduse/src/render.rs`, `cmduse/src/snapshot.rs`,
`cmduse/src/render_tests.rs`, `cmduse/src/cli_tests.rs`, `cmduse/src/arkuse/render.rs`,
`cmduse/src/oduse/render/dash.rs`, `cmduse/src/oduse/render/mod.rs`, `cmduse/src/oduse/help.rs`,
`cmduse/src/oduse/tests/render.rs`, `cmduse/README.md`, `cmduse/cmduse.1`, this report.
Uncommitted; no version bump, tag, publish, `AGENTS.md`, CI watch or PR watch.
