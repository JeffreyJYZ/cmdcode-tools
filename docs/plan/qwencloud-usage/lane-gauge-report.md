# Lane N report — the gauge must not be glued to the source word

## What was wrong

`quse`'s live frame appended the progress gauge to the end of the meter line, after the
source word:

```rust
line.push_str(" · server");
if ink.colour {
    line.push_str(&format!(" {}{}{}", ink.for_pct(...), gauge(...), ink.reset));
}
```

`wrap_line` (lib.rs) measures a row with `visible_bytes`, and a gauge glyph is three
UTF-8 bytes, so a 20-glyph bar cost 60 columns of the budget. At a normal width the bar
was pushed onto a row of its own and the `╱` half landed on a second row, under a line
that ended `server ━` and read as a truncated label.

It was colour-only, so `-1` and piped output never showed it, and no test had colour on.

## Before — width 80, colour forced (`script -q /dev/null qusedev --width 80 -1`)

```
QwenCloud · Essential · month ends 2026-12-27
5.4% of 45,000 credits used (2,430) · $6.08 of $112.50 used · resets in 30d
10h · server ━
╱╱╱╱╱╱╱╱╱╱╱╱╱╱╱╱╱╱╱
662 turns · 212.4M tokens · local
```

## After — same command, same width

```
QwenCloud · Essential · month ends 2026-12-27
5.4% of 45,000 credits used (2,430) · $6.08 of $112.50 used · resets in 30d
10h · server
  ━╱╱╱╱╱╱╱╱╱╱╱╱╱╱╱╱╱╱
662 turns · 214.2M tokens · local
```

The source word ends the text line; the bar is its own indented row. The text line still
wraps at 80 (the prose is longer than the frame) — that is the pre-existing word wrap and
is unchanged.

## The fix

`cmduse/src/quse/render/dash.rs` only, plus its tests.

- `gauge_row(used_pct, bar_width, frame, ink)` builds the row and returns `None` when
  there is no room. It is called on the line after the meter line, never inside it.
- Width is `min(bar_width, GAUGE_MAX=30, room)`, where `room` is the frame width less the
  2-column indent, divided by `GAUGE_BYTES_PER_GLYPH=3`. The byte divisor is deliberate:
  `wrap_line` measures with `visible_bytes`, so sizing against display columns alone let
  the wrapper wrap the row it was drawn to fit (measured: a 24-glyph bar at `--width 60`
  wrapped into two rows before this was added).
- Below `GAUGE_MIN=8` glyphs the row is dropped entirely rather than drawn as a stub.
- `frame_width()` is the terminal's own columns, else `COLUMNS`, else `None` (the default
  frame of 100 still draws). A zero column count is treated as no answer. It is only
  reached when colour is on, so a piped or `--plain` frame never shells out to `stty`.
- Unchanged on purpose: `-w/--bar-width` is still the requested width (shrunk only to
  fit), ASCII mode still draws `#`/`-` through the shared `render::gauge`, and the row is
  still colour-only.

## Tests

New file `cmduse/src/quse/render/tests/gauge.rs`, six tests:

- `the_meter_line_carries_no_gauge_in_either_mode` — no `━`/`╱` on the meter line, colour
  and plain, and the source word ends it.
- `the_gauge_is_its_own_row_under_the_meter_line` — the row is separate, indented, and no
  line carrying a bar ends with `· server`.
- `the_gauge_row_never_exceeds_the_frame_width` — display width ≤ frame at 40/60/80 with
  `bar_width` 24, and the row survives `wrap_line` as one line at each width.
- `the_gauge_row_is_absent_below_the_floor` — frames 0/4/9/10 and `bar_width` 4 draw
  nothing; `None` (no answer) still draws.
- `a_piped_frame_carries_no_gauge_at_all` — plain frame has no glyph and no escape.
- `the_percentages_and_money_are_unchanged` — the coloured meter line, escapes stripped,
  is byte-identical to the plain one, with the same `3.0%` and `$3.40` figures.

## Gate

```
cargo test -p cmd-usage quse          99 passed; 0 failed
cargo fmt --all -- --check            clean
cargo clippy --all-targets -- -D warnings   clean
```

Also run by hand, per the frame rule: the one-shot at width 80 with colour forced (above),
the live watch loop under `timeout 8` (gauge on its own row, no wrap, redraw clean), a
piped frame (no gauge), `-1 --json` (no gauge), and `COLUMNS=30 -w 24` (bar shrunk to 9
glyphs, one row).

## Notes

- No commit, push, tag or publish.
- Files touched: `cmduse/src/quse/render/dash.rs`,
  `cmduse/src/quse/render/tests/gauge.rs`, `cmduse/src/quse/render/tests/mod.rs` (one
  `mod` line). `status.rs`, `report/`, `cli.rs` and `core/` untouched.
- The width the renderer can see is the terminal's, not `--width`: `cli.rs` owns the
  `--width` value and was out of scope for this lane. The bar is capped at 30 glyphs
  anyway, so the only case where the two disagree is a frame narrower than 32 columns
  with an explicit `--width`, where the bar is dropped rather than wrapped.