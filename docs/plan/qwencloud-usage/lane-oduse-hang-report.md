# Lane K report — `oduse --no-wallet -1` takes 33 s; it used to answer in about a second

## Root cause

Not a hang. Not a child process, not a lock, not a retry loop. `odusedev
--no-wallet -1` finished with `rc=0` and the right figure; it just spent 33 s of
wall clock (22 s user CPU) in the JSON reader.

`oduse` reads `opencode.db` as a second spend source (`oduse::opencode::read_rows`
→ `ocuse::db::read_with`). That read was bounded by a **flat 120-day cutoff**
(`args.last.unwrap_or(120)`), whatever the report period actually was, and it
deserialized **every** `type = 'assistant'` row in that window with full `serde_json`,
filtering to the `open-design*` family only *after* parsing.

Measured on this machine:

- `session_message`: 335k rows, store 6.1 GB.
- Assistant rows in the 120-day window: **273k rows / 2.1 GB of JSON**.
- Rows for this plan (`providerID` starting `open-design`): **20.9k rows / 71 MB**.

So ~97% of the parse was foreign turns that were then thrown away.

`sample <pid> 5` on the live process put **100% of samples inside
`ocuse::db::read_v2` → `serde_json::from_str::<V2AssistantData>`**, walking
`ignore_str` byte by byte over that 2.1 GB. That is the whole defect.

Reproduced before any change:

```
$ time ./target/debug/odusedev --no-wallet -1
22.22s user 2.19s system 73% cpu 33.189 total
```

Regression source: `624f022` "fix(oduse): count the turns that actually spend the
allowance" — the commit that added the `opencode.db` source to `oduse`. Before it,
`oduse` read only the small app store, which is why this was fast.

Also confirmed regardless of period: `--window 3d` was **27.7 s**, because the
cutoff did not follow the window.

### Suspects from the brief, checked

1. **Child with no timeout — no.** `vela_run::run_with_workspace` polls
   `try_wait` against a deadline, kills and reaps on expiry. Bounded, and not
   where the time went.
2. **`--no-wallet` not skipping — no.** `meter::resolve` returns
   `Resolved::default()` immediately on `no_wallet`, before any credential read or
   HTTP/daemon call. Genuinely local-only.
3. **Store lock — no.** The read is `SQLITE_OPEN_READ_ONLY` in WAL; it never
   blocked. The cost was CPU, not waiting.
4. **Retry loop — no.** One query, one pass.

## Fix

Two changes, both in `oduse`'s read path.

**1. Push the provider family into SQL as a narrowing hint**
(`cmduse/src/ocuse/db.rs`). New `read_with_payload(path, since, payload, keep)`
takes an optional `LIKE` body; `read_with` keeps its old signature and passes
`None`. `oduse::opencode::PAYLOAD_HINT = "%\"providerID\":\"open-design%"` skips
rows before their JSON is parsed, so only this plan's ~71 MB is deserialized
instead of 2.1 GB.

The hint only narrows, never decides: `is_plan_provider` still runs on every
parsed row's provider, so an over-broad pattern can cost a little extra parse but
can never add a wrong turn. The pattern is spliced into the statement (not bound,
which would leave the planner no cheaper) and therefore validated as a literal —
a quote, semicolon or NUL is refused outright, and every call site passes a
`&'static str`. Shared `ocuse`/`arkuse`/`quse` readers are unaffected: they call
`read_with`, which passes `None`.

**2. Derive the read cutoff from the period** (`cmduse/src/oduse/period.rs`,
`cli/mod.rs`). New `period::read_since(now, period, days)`:

- a calendar month, `--window Nd`, `--period-start`, `--since` → read from the
  period's own start, but never later than `now − 7d` (the rolling weekly cut can
  begin after a month boundary, on the 1st/2nd);
- `--infer-anniversary` → the full 120-day lookback, because the heuristic asks
  for the *oldest* turn it was handed (`window::anniversary::month_start`);
- `--window all` → everything;
- an explicit `--days N` → exactly `now − N` as before (that flag is a truncation
  the user chose, and stays one).

This removes the other half of the cost: a month dashboard no longer
deserializes three months it then discards.

### Honesty rules untouched

Server percentage is still the meter, local is still attribution, `vela stale` on
a held reading, no `0%` for an absent window. The change affects only *which rows
are read*, and row selection was already decided by `providerID` and the period
predicate — the two rules moved earlier, they did not change.

Verified continuity against the full-read path, same minute:

| command | month credits |
| --- | --- |
| `--no-wallet -1` (new, period cutoff) | `$11.77` |
| `--no-wallet -1 --window all` | `$24.45` |
| `--no-wallet -1 --infer-anniversary` (120-day lookback) | `$24.44` |

The period figure is the calendar month (the plan's own month comes from
`vela`'s `billing summary`, printed as `billing month, ends 2026-12-16`); the
`all`/lookback figures include the earlier months, so they are larger by design.
Before the fix the same command printed `$11.65`–`$11.74`, tracking live spend —
the number did not move, only the time to reach it.

## Before / after

```
before:  33.19s total   22.22s user   2.19s sys   73% cpu
after:    2.44s total    0.25s user   0.04s sys
```

33.2 s → 1.2–2.4 s (wall varies with the SQLite page cache warming). User CPU,
the actual work, 22.2 s → 0.25 s — an ~89× drop. The residual is one bounded
`sqlite3_step` stream over the ~71 MB this plan actually owns plus the `vela`
child; a second `sample` shows it all inside `read_v2`'s `sqlite3_step`
(`sqlite3BtreePayload`), i.e. reading real rows, no longer parsing foreign ones.

Required paste:

```
$ time ./target/debug/odusedev --no-wallet -1 | head -4
OpenDesign · billing month, ends 2026-12-16
$11.77 of $120.00 monthly credits used · 9.8%
5h 17.5% (reset 1h 55m) · wk 97.2% (reset 4d 9h) (Flash caps · vela)

MODEL SPEND
deepseek-v4.1-flash $11.77
real 2.44
user 0.25
```

(`head -4` truncates the MODEL SPEND block here; the full one-shot prints it.)

## Regression tests

`cmduse/src/oduse/tests/window.rs::the_read_window_is_the_period_not_a_flat_lookback`
— fails if the cutoff goes back to a flat constant wider than the period. Pins
all five branches: month reads from its own start; a week period that begins
before the boundary reads the week; `all` reads from 0; `--infer-anniversary`
takes the lookback; `--days N` stays exactly `now − N`.

`cmduse/src/oduse/tests/sources.rs::the_payload_hint_narrows_the_store_read`
— a fixture store with this plan's rows and a foreign `opencode-go` row. Asserts
the hinted read returns only the two plan rows, and that the *unhinted*
`read_with` returns the same count, so the hint cannot have changed which turns
count.

Both are hermetic: no network, no real binary, `tempfile` fixtures only.

## Gate

- `cargo test -p cmd-usage oduse` — **170 passed, 0 failed** (includes the two new tests).
- `cargo test -p cmd-usage --lib` — **568 passed, 0 failed** (shared `ocuse`
  reader change exercised by the whole suite).
- `cargo fmt --all -- --check` — clean.
- `cargo clippy --all-targets -- -D warnings` — clean.

## Files touched

- `cmduse/src/ocuse/db.rs` — `read_with_payload`, `payload_filter`, the two
  readers take the optional payload hint.
- `cmduse/src/oduse/opencode.rs` — `PAYLOAD_HINT`, `read_rows` uses it.
- `cmduse/src/oduse/period.rs` — `read_since`.
- `cmduse/src/oduse/cli/mod.rs` — `report_window` comes from `read_since`.
- `cmduse/src/oduse/tests/window.rs`, `cmduse/src/oduse/tests/sources.rs` — tests.

Nothing outside `cmduse/src/oduse/` and the shared `ocuse/db.rs` read path was
touched. No changes to `lib.rs`, `Cargo.toml`, `src/bin/*` or `opencode-plugin/`.
Not committed.
