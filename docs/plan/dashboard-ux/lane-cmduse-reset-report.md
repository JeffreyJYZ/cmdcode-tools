# Lane report — `resetAt: 0` sentinel

Brief: `docs/plan/dashboard-ux/cmduse-reset-brief.md`. Branch `main` at `62896fb`, 0.8.9.
Nothing committed, staged, tagged or published.

## Layer used: the wire boundary (`core/src/wire.rs`)

`Window::reset_at` now goes through `deserialize_with = "plausible_epoch"`, which
drops anything that cannot be an instant — absent, `null`, `0`, negative,
non-finite, or below `MIN_PLAUSIBLE_EPOCH_MS` (1e12, i.e. 2001-09-09T01:46:40Z).
That is the layer the brief asked for first, and it is the honest one: the
sentinel is a wire artefact, so no consumer may ever see `Some(0.0)`.

Three reasons it is the wire and not `api.rs`:

- `arkuse`/`ocuse`/`oduse` and the Zed extension also read `core::wire`, so one
  fix covers every consumer rather than cmduse alone.
- A `normalize()` called from `cmduse/src/api.rs` would leave every hand-built
  `Window` (tests, `monthly_window`, future callers) able to carry the sentinel.
- The helper is shared: `cmduse_core::wire::plausible_reset` is the single
  predicate the deserializer and each renderer use, so there is no second rule
  that can drift.

Belt-and-braces at the render layer, because a hand-built `Window` bypasses
serde: `render::reset_countdown`, `render::rel_time`, `window_line`,
`plain_window_line` and `render_json`'s `win()` all pass through
`plausible_reset`. `elapsed_pct`/`pace_eta` receive the normalized value, so no
elapsed share or pace ETA can be derived from a sentinel. A real instant is
untouched, in the same units, and `"now"` is kept for a genuinely passed real
instant.

## Absence is legible, never invented

- Compact frame: `5h 0.0%` — the parenthetical is omitted entirely (it printed
  `(reset now)` before). `windows_line` already dropped a `None` reset; the bug
  was that `0` arrived as `Some`.
- Verbose frame: `5-hour: 0.0% ($0.00 / $14.00)` — the `· resets in <x>`
  segment is omitted rather than printing `rel_time(None) == "unknown"`, which
  reads as a value the source never gave.
- `--json`: `"resetAt": null` (already the `None` shape), never `0`.
- `reset_countdown(None | 0 | negative | < 1e12)` returns `None`; a real
  sub-minute instant still returns `"now"`, a real future instant its duration.

## Before / after

Before (installed 0.8.9 and the pre-change `./target/debug/cmdusedev -1`):

```
Command Code · GOAT, ends 2026-12-05
$68.72 of $70.00 monthly credits used (account) · resets in 2d 17h
5h 0.0% (reset now) · wk 24.3% (reset 1d 23h)
```

```json
"fiveHour": {"cap":14.0,"exceeded":false,"resetAt":0.0,"used":0.0}
"weekly": {"cap":35.0,"exceeded":false,"resetAt":1796385191420,"used":8.5088135664}
```

After (`./target/debug/cmdusedev -1`, rebuilt):

```
Command Code · GOAT, ends 2026-12-05
$68.72 of $70.00 monthly credits used (account) · resets in 2d 16h
5h 0.0% · wk 24.3% (reset 1d 23h)
```

```json
"fiveHour": {"cap": 14.0, "exceeded": false, "resetAt": null, "used": 0.0}
"weekly": {"cap": 35.0, "exceeded": false, "resetAt": 1796385191420.0, "used": 8.5088135664}
```

Weekly keeps its real epoch and its countdown; only the unreported 5-hour reset
lost its fabricated one.

After (`--verbose`, same run):

```
5-hour: 0.0% ($0.00 / $14.00)
Weekly: 24.3% ($8.51 / $35.00) · resets in 1d 23h · window 71.7% elapsed
```

(Was `5-hour: 0.0% ($0.00 / $14.00) · resets in resetting… · window 100.0% elapsed`.)

## Tests added

`core/src/wire.rs`:

- `a_zero_reset_sentinel_is_absence_not_the_epoch` — `resetAt: 0` → `None`.
- `every_implausible_reset_is_absence` — `null`, `-1`, `0.0`, `-1796385191420`,
  `999999999999`, and an absent key all → `None`.
- `a_real_reset_instant_survives_unchanged` — a real epoch is kept, and the
  `1e12` boundary is still accepted.
- `window_limits_normalize_both_windows` — both windows through `WindowLimits`.

`cmduse/src/render_tests.rs`:

- `reset_countdown_refuses_a_sentinel` — `0`, `-1`, `1_000` → `None`; a real
  future instant → `2h 0m`; a real sub-minute instant → `<1m`; a passed real
  instant → `now`; `None` → `None`.
- `a_sentinel_window_prints_no_countdown_on_the_frame` — fixture 5h set to
  `Some(0.0)`; the line keeps `5h 19.9%` and exactly one `(reset` (weekly's).
- `a_null_reset_window_prints_no_countdown_on_the_frame` — same with `None`.
- `the_json_carries_null_not_zero_for_an_unreported_reset` — `fiveHour.resetAt`
  is `null`, `weekly.resetAt` still `1789912000000.0`.
- `a_window_with_no_instant_derives_no_elapsed_share_or_pace` — no `resets in`,
  `elapsed`, `on pace` or `by now` for `None` or `Some(0.0)`, on both the
  coloured and plain renderers.

Four existing render fixtures moved from fake 1970 epochs (`now = 1_000_000`) to
plausible seconds (`1_790_000_000`), because a 1970 `reset_at` is itself the
sentinel shape — those fixtures were pinning the defect (a window whose "real"
reset was 12 days after 1970).

`core::rel_time`/`pace_eta`/`elapsed_pct` are unchanged and keep their
conformance vectors (`rel_time(None, …) == "unknown"`,
`elapsed_pct(null) == None`).

## Gate

- `cargo test -p cmduse-core` — 29 passed.
- `cargo test -p cmd-usage` — 470 passed, 0 failed.
- `cargo fmt --all -- --check` — clean.
- `cargo clippy --all-targets -- -D warnings` — clean.

## Files touched

- `core/src/wire.rs` — `MIN_PLAUSIBLE_EPOCH_MS`, `plausible_reset`,
  `plausible_epoch` deserializer on `Window::reset_at`, four tests.
- `cmduse/src/render.rs` — `reset_countdown`, `rel_time`, `window_line`,
  `plain_window_line`, `render_json::win` all refuse the sentinel; countdown
  segments omitted when no instant was reported.
- `cmduse/src/render_tests.rs` — five new tests, four fixtures moved to
  plausible epochs.

`cmduse/src/api.rs` untouched: the wire deserializer made a post-parse
`normalize()` unnecessary.
