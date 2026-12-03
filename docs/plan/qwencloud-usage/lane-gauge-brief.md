# Brief N — the gauge must not be glued to the source word

`quse`'s live frame appends the progress gauge to the end of the meter line, after the source word:

```rust
line.push_str(" · server");
if ink.colour {
    line.push_str(&format!(" {}{}{}", ink.for_pct(...), gauge(...), ink.reset));
}
```

Real output pasted from a terminal at a normal width:

```
5.4% of 45,000 credits used (2,427) · $6.07 of $112.50 used ·
resets in 30d 10h · server ━
╱╱╱╱╱╱╱╱╱╱╱╱╱╱╱╱╱╱╱
```

The gauge wrapped, so a quarter-filled bar rendered as one `━` at the end of the text line and a line of `╱` underneath. It reads as a stray glyph row, not as a meter, and `server ━` looks like a truncated label.

It also only appears with colour on, so `-1` and piped output never show it and no test caught the layout.

## Fix

1. The gauge gets its **own line**, never appended to the meter line. Indent it to sit under the percentage, or place it directly after the meter line as a standalone row.
2. It must never wrap: if `bar_width` plus indentation exceeds the frame width, shrink it to fit, and below some floor drop it entirely rather than emit a partial bar.
3. Keep `-w/--bar-width` honoured, keep ASCII mode (`#`/`-`) working, and keep it colour-only (a piped frame stays plain) — those are existing behaviours, do not change them.
4. The source word ends the text line. No bar may appear after it.

## Tests

- the meter line contains no gauge characters, in colour and plain modes;
- the gauge line, measured in display width, never exceeds the frame width for widths 40/60/80 with `bar_width` 24, and is absent below the floor;
- a piped (no colour) frame carries no gauge at all;
- the percentages and money on the frame are unchanged.

## Rules

- `rg`, never `grep`/`find`; `fd`, never `find`; explicit paths.
- Foreground only; never watch CI; never commit, push, tag or publish.
- Files: `cmduse/src/quse/render/dash.rs` and its tests. Do not touch `status.rs`, `report/`, `cli.rs` or `core/`.
- Gate: `cargo test -p cmd-usage quse`, `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`. Paste the frame at width 80 with colour forced on, so the wrapped case is visible.

## Report

`docs/plan/qwencloud-usage/lane-gauge-report.md`; reply with the before/after frame at width 80.