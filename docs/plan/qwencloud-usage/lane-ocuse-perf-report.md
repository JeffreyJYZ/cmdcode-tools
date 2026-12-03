# Lane M report — `ocuse` one-shot: the oduse narrowing applied

## Result

`ocuse -1` went from **29.8 s wall** to **1.6–2.5 s**, and `arkuse -1` from **31.9 s** to **0.14 s**
(release binaries, the shipped form). The money figures are byte-identical on both binaries, and
`clients` is restored to the set of stores the reader **opened**.

| binary | before | after | what changed |
| --- | --- | --- | --- |
| `ocusedev -1 --json` (debug) | 22.82 s user / 0.77 s system / **24.950 s total** | 8.02 s user / 0.32 s system / **9.973 s total** | payload hint + period cutoff |
| `ocusedev -1` (table, debug) | 20.74 s user / 1.89 s system / **29.780 s total** | 9.24 s user / 0.31 s system / **10.686 s total** | same |
| `arkusedev -1 --json` (debug) | 22.90 s user / 1.85 s system / **31.894 s total** | 0.28 s user / 0.02 s system / **0.781 s total** | same |
| `ocusedev -1 --json` (**release**) | — | **1.58 / 1.85 / 1.88 / 1.89 / 2.40 / 2.46 s** (6 runs) | same |
| `arkusedev -1 --json` (**release**) | — | **0.14 / 0.14 / 0.14 s** | same |

The debug numbers are the like-for-like pair with the original measurement (the brief's 31.5 s was
`./target/debug/ocusedev`). The release numbers are what a user actually runs, and they are the
ones to quote for the 5 s watch interval: `ocuse` now fits inside it, `arkuse` is 35× inside it.

### The second follow-up: a SQL projection was tried and is **slower** — reverted

The brief for this round asked for `json_extract` projection instead of whole-payload serde. It was
implemented twice and measured on the release binary against the same store:

| read | release wall (best of 5) |
| --- | --- |
| serde, whole payload (shipped) | **1.53 s** |
| 8 × `json_extract` scalars | 2.13 s |
| 3 × `json_extract` blobs (`model`, `cost`, `tokens`) | 1.80 s |

SQLite re-parses the payload once per `json_extract` call, so eight calls cost more than one serde
walk; three blobs are cheaper than eight but still dearer than serde, which walks the bytes once.
The projection was therefore **reverted** rather than shipped as a pessimation. Its correctness was
not in question — a field-by-field diff of `-1 --json` between the projected and serde readers
showed **zero** differences in `summary`, `totals`, `models` or any money field, and two tests
pinned that equality (including awkward rows: no `cache` object, zero cost, in-flight turn, foreign
provider, non-JSON payload). Those tests were removed with the code they covered.

The payload is not the remaining cost either. With the period-derived cutoff the whole store read is
~0.5 s (`--no-api` on a 20-day window); the rest of a one-shot is the account call, which is 0.35–
0.45 s of network when measured on its own with `curl` and with a standalone `ureq` probe.

### `clients` — the regression, fixed

The first pass derived `clients` from the rows, so a period with no turns reported `[]` (arkuse) or
dropped `pi`/`dsh` (ocuse). That is wrong: the field names every source **read**, which is how a
consumer tells "nothing consulted" from "nothing this period".

`db::read_all` now returns a `Read { rows, clients }`, where `clients` is `opencode` plus `pi`/`dsh`
when their session root exists — decided by the reader, not by the rows. `window::build_with_clients`
takes that list; `build` keeps its old signature and falls back to the rows for hand-built test data.
Both CLIs and both MCP servers pass the reader's list through.

Verified on this machine after the fix:

```
ocuse  -1 --json  ->  "clients": ["opencode", "pi", "dsh"]
arkuse -1 --json  ->  "clients": ["opencode", "pi", "dsh"]
```

Pinned by `ocuse::window::tests::clients_is_the_reader_not_the_rows` (empty rows still name three
stores; a row from an unnamed client cannot widen the list) and
`arkuse::db::tests::clients_names_the_stores_not_only_rows`.

## What was measured first

`opencode.db` on this machine is 6.1 GB. Inside a 120-day window `session_message` holds **273,401
assistant rows / 2.00 GB**, and by provider:

| provider | rows | MB |
| --- | --- | --- |
| `opencode-go` | 156,149 | 1126 |
| `code-code-openai` | 26,402 | 265 |
| `commandcode` | 38,201 | 226 |
| `opencode` | 14,773 | 140 |
| `openrouter` | 7,878 | 91 |
| `open-design-tmp` | 21,051 | 68 |
| `agent-plan` | 3,358 | 53 |

So `ocuse`'s family (`opencode-go` + `opencode`) is 1.27 GB of 2.00 GB — the other 36% was parsed and
thrown away — and `arkuse`'s family (`agent-plan`) is 53 MB, i.e. **2.5% of the walk**. Since
`arkuse` reports nothing on this machine (no `agent-plan` profile), all 31.9 s was waste.

## The two changes

Both mirror the landed `cmduse/src/oduse/` shape; the shared reader was not restructured.

1. **Payload hint pushed into SQL.** `ocuse::db::read_rows` now calls the existing
   `read_with_payload` with `PAYLOAD_HINT = "%\"providerID\":\"opencode%"`. One prefix covers both
   `opencode-go` and `opencode`, because both start with the stem and opencode writes the ref
   compactly. `read_with`'s signature and behaviour are untouched for every other caller (`oduse`,
   `quse`, the tests).
   `arkuse::db` gained the same pattern (`"%\"providerID\":\"agent-plan%"`) with its two private
   readers taking the spliced filter. It reuses `ocuse::db::payload_filter` (now `pub(crate)`) rather
   than carrying a second copy of the quote/semicolon/NUL validation.

   Verified against the store before landing: the hinted count and the real provider count agree
   exactly — `-"providerID":"opencode%` → 173,312 rows, `json_extract(...providerID) in
   ('opencode','opencode-go')` → 173,312; `-"providerID":"agent-plan%"` → 3,358, exact match → 3,358.

2. **Period-derived cutoff.** `ocuse::window::read_since(now, period_start, inferred, days)` replaces
   the flat `now − 120 d`:
   - explicit `--days N` → exactly `now − N` (unchanged, it is a documented truncation);
   - `--infer-anniversary` → the full 120-day lookback (it asks for the oldest turn);
   - `--window all` → `0`;
   - otherwise → `min(period_start, now − 7 d)`, because the month total cuts at the period start
     while the rolling week can begin later, and the 5-hour block sits inside it.

   `arkuse::window` re-exports the same function, so there is one implementation, not two.

## The money did not move

`ocusedev -1 --json` before/after diffed field by field (excluding `generatedAt` and `catalog`, which
carry timestamps):

```
DIFF /account/rolling/resetsAt 1796286606292 -> 1796288743093
```

- `resetsAt` is the server's 5-hour reset instant, which ticks between runs. Not a code change.
- Everything else is identical: `summary`, `totals`, `models`, `periodStart`, `periodEnd`, `clients`.

`arkusedev -1 --json` is identical apart from `generatedAt` and the same ticking `resetsAt`. Every AFP
figure was 0 before and is 0 after.

An intermediate revision derived `clients` from the rows and did change it (`["opencode","pi","dsh"]` →
`["opencode"]` on ocuse, `["opencode"]` → `[]` on arkuse). That was a regression against the rule the
field exists for, and it is fixed — see the `clients` section above.

## The tests that pin it

- `ocuse::window::tests::clients_is_the_reader_not_the_rows` — **the regression test**: empty rows
  still name all three stores, and a row from a client the reader did not name cannot widen the list.
- `arkuse::db::tests::clients_names_the_stores_not_only_rows` — the same for the single-plan reader.
- `ocuse::db::tests::the_payload_hint_never_drops_a_provider` — reads the same v2 fixture hinted and
  unhinted and asserts the **provider set is identical** (`["opencode","opencode-go"]`), the row count
  identical, and each row's `(provider, model, cost)` identical. This is the correctness test the
  brief asked for: a hint that dropped a provider fails here.
- `ocuse::db::tests::the_payload_hint_is_not_the_predicate` — the filter is a narrowing clause, `None`
  is no clause, and `payload_filter` refuses a quote/semicolon injection.
- `arkuse::db::tests::the_payload_hint_never_drops_the_plan` — same hinted-vs-unhinted comparison for
  the single `agent-plan` provider.
- `ocuse::window::tests::the_read_cutoff_follows_the_period` — `--days` is exactly `now − N`,
  `--infer-anniversary` is the lookback, `--window all` is `0`, and an ordinary period is the older of
  the period start and the rolling week, never the flat 120 days.

## Files touched

- `cmduse/src/ocuse/db.rs` — `PAYLOAD_HINT`, `Read { rows, clients }`, `read_all` reports what it
  opened, `payload_filter` is `pub(crate)`, three tests.
- `cmduse/src/ocuse/window.rs` — `read_since`, `build_with_clients`, two tests.
- `cmduse/src/arkuse/db.rs` — `PAYLOAD_HINT`, `Read`, filter threaded through both readers, two tests.
- `cmduse/src/arkuse/window.rs` — re-exports `read_since`, `build_with_clients`.
- `cmduse/src/ocuse/cli.rs`, `cmduse/src/arkuse/cli.rs` — `report_window` from `read_since`, and the
  reader's client list handed to `build_with_clients`.
- `cmduse/src/ocuse/mcp.rs`, `cmduse/src/arkuse/mcp.rs` — same, for the five tools that read rows.

Nothing under `cmduse/src/quse/`, `cmduse/src/lib.rs`, `cmduse/src/signals.rs`, `cmduse/src/bin/*` or
`Cargo.toml` was edited.

## Gate status

- `cargo test -p cmd-usage --lib -- ocuse:: arkuse::` — **198 passed, 0 failed**.
- `cargo test` — **575 passed, 0 failed** across the workspace run.
- `cargo fmt --all -- --check` — my eight files are clean (verified per-file with `rustfmt --check`).
  The workspace command still reports diffs, all under `cmduse/src/quse/report/`
  (`bucket.rs`, `mod.rs`, `model.rs`, `session.rs`, `tests.rs`) — the other lane's directory.
- `cargo clippy --all-targets -- -D warnings` — **clean**, no findings anywhere.

The per-file `rustfmt` pass is needed because the crate-level `cargo fmt` aborts on another lane's
half-written `quse/` files; those parse fine now, and the remaining diffs are theirs.

## Verification commands

```
time ./target/release/ocusedev -1 --json    # 1.58-2.46s (was 24.950s debug)
time ./target/release/arkusedev -1 --json   # 0.14s      (was 31.894s debug)
time ./target/debug/ocusedev -1 --json      # 9.973s
time ./target/debug/ocusedev -1             # 10.686s
./target/debug/ocusedev model                # table renders, same totals
./target/debug/ocusedev daily                # 120-day history still readable
./target/debug/ocusedev -1 --window all --json   # all-time summary: $245.26 / 172,556 reqs
```

`--window all` still reports the full history ($245.26 across 172,556 requests), so the narrower
default did not truncate any figure a period actually shows.

## The two follow-ups, in one line each

1. **`clients` regression — fixed.** `read_all` returns `Read { rows, clients }` naming what the
   reader opened; `build_with_clients` consumes it. Both binaries print
   `["opencode","pi","dsh"]` again, and two tests pin it.
2. **SQL projection — measured, reverted as slower.** serde 1.53 s vs 8 extracts 2.13 s vs 3 blobs
   1.80 s on the release binary. The projected reader reproduced every number exactly (zero diffs),
   so this was a performance finding, not a correctness one; the code is out rather than shipped
   slower. `ocuse` now runs in 1.6–2.5 s against the 5 s interval, `arkuse` in 0.14 s.
