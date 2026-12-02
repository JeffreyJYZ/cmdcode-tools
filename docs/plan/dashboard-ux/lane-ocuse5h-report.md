# Lane report — the `5h 0% (reset 5h 0m)` window on ocuse

## Verdict: candidate 1 — a real rollover, rendered uselessly

The instant is real and the zero is real. Nothing was fabricated; the render
said `0%` where the fact was "this window has had no usage yet".

Evidence, from the live endpoint at 2026-12-02T11:12:15Z:

```json
"rolling": {"status": "ok", "percent": 0, "resetsAt": "2026-12-02T15:21:16.000Z"}
```

`15:21:16Z − 11:12:15Z = 4h09m` ahead, with a 5-hour window: the block opened at
`10:21:16Z`, 51 minutes earlier, and had zero spend in it. The figure the brief
saw as `5h 0m` is that same block a little later in its run.

The code path that proves it:

- `cmduse/src/ocuse/api.rs::Meter::reset_ms` returns `Option<i64>` straight from
  the server's `resetsAt`. There is no `unwrap_or_default()` / `unwrap_or(0)`
  anywhere on this path — `rg 'reset_ms\(\).*unwrap_or|resets_at.*unwrap_or'`
  over `cmduse/src/ocuse/` finds nothing, so candidate 2 is out.
- `cmduse/src/ocuse/window.rs::build` cuts the 5-hour window at the *account's*
  bounds when it answered: `(reset - FIVE_HOUR_SECS * 1000, reset)`. Nothing is
  rounded to the query instant, and `render.rs` reads `meter.reset_ms()`, not
  `five_start`. So candidate 3 is out: the reset is the server's `reset`, not
  `now + 5h`.
- `cmduse/src/ocuse/render.rs::render_dashboard` fed the account's own
  percentage through `given_pct`, which prints `0` for zero, and paired it with
  `crate::render::reset_countdown(reset_ms, now_ms)`, which prints the remainder
  of the block. A rolled-empty block therefore printed `5h 0% (reset …)` with
  `…` equal to nearly the whole window — the same digits an invented instant
  would produce, hence the ambiguity.

`--verbose` already got this right: its 5-hour row prints this store's dollars
and the console's share, so it never showed a bare `0%`.

## The fix

`cmduse/src/ocuse/render.rs`, two additions and one call-site change:

- `window_part(label, meter, now_ms)` builds one short window for the compact
  line. When `percent <= 0.0` **and** a reset instant exists, the percentage is
  replaced by `no usage yet` and the real countdown is kept — the window is
  real information, so it stays visible. A missing instant still falls through
  `reset_countdown(Option, …)` → `None`, so no countdown is printed at all.
- `meter_state(meter) -> "usage" | "no-usage" | "unknown"` is the machine view:
  `usage` when it measured spend, `no-usage` when a zero came with an instant,
  `unknown` when a zero came with none. `render_json`'s meter object gains
  `"state"`, so a consumer can tell "window rolled, nothing used" from "no
  instant available" without inferring it from `resetsAt == null`.
- The compact line now calls `window_part` for `5h` and `wk`; the month
  headline was already honest and is untouched.

No countdown is ever derived from a fabricated instant: `reset_ms()` is
`Option`, and both surfaces treat `None` as "say nothing".

## Before / after

Before (2026-12-02T11:12:15Z, first probe in this lane):

```
$ ./target/debug/ocusedev -1
OpenCode Go · Go billing month, ends 2026-12-13
98% of limit used · resets in 10d 22h
5h 0% (reset 4h 11m) · wk 20% (reset 4d 12h)
```

```json
{"rolling": {"percent": 0, "resetsAt": 1796224876000, "status": "ok"}}
```

After (rebuilt, 2026-12-02T11:18:13Z and again at 11:20:57Z — two runs, minutes
apart, same verdict):

```
$ ./target/debug/ocusedev -1
OpenCode Go · Go billing month, ends 2026-12-13
98% of limit used · resets in 10d 21h
5h no usage yet (reset 4h 3m) · wk 20% (reset 4d 12h)

MODEL                SPEND LIMIT LOCAL
deepseek-v4.1-flash $86.77  $100   87%
```

```json
{"rolling": {"percent": 0.0, "resetsAt": 1796224876000, "state": "no-usage", "status": "ok"},
 "weekly":  {"percent": 20.0, "resetsAt": 1796601600000, "state": "usage",    "status": "ok"}}
```

Second after-run at 11:20:57Z: `5h no usage yet (reset 4h 0m)`, same JSON
`state`. The countdown now moves with the block instead of standing in for a
percentage.

`--verbose` is unchanged, still the account's dollars and share:

```
  5-hour   $0.14 of $20 (0.7%) · resets 4h 1m · window 19.6% elapsed
```

## Tests added (`cmduse/src/ocuse/render.rs`)

- `a_rolled_window_reads_as_no_usage_not_as_zero_percent` — zero percent with a
  real instant renders `5h no usage yet` and keeps `(reset 5h 0m)`, never
  `5h 0%`; `--json` agrees with `state: "no-usage"` and a non-null `resetsAt`.
- `a_missing_reset_prints_no_countdown` — zero percent with `resetsAt: null`
  prints no countdown and `state: "unknown"`, `resetsAt: null`.
- `a_measured_window_keeps_its_percentage` — a window that measured spend still
  reads `5h 5%` and `state: "usage"`.

The existing `verbose_renders_yesterday_output_byte_for_byte` golden test still
passes, so `--verbose` is byte-identical.

## Gate

```
$ cargo test -p cmd-usage --lib ocuse
test result: ok. 128 passed; 0 failed; 0 ignored; 0 measured; 336 filtered out

$ cargo fmt --all -- --check        # clean (after `cargo fmt --all`)
$ cargo clippy -p cmd-usage --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 5.31s
```

`cargo test -p cmd-usage --lib` in full was not run: another lane holds
`cmduse/src/oduse/tests/`. The `ocuse` filter covers every file this lane
touched.

Nothing was staged, committed, pushed, tagged or published.
