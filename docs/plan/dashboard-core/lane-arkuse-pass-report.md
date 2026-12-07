# Lane report: arkuse dashboard pass

Status: done in the working tree. `cargo test -p cmd-usage` 600 passed / 0 failed, `cargo fmt --all -- --check` exit 0, `cargo clippy --all-targets -- -D warnings` exit 0.

## File

- `cmduse/src/arkuse/render.rs`: `frame_of` (the Daily row and the month headline), `dashboard_notes` (the plan line and the AFP formula split into one fact per footnote), the affected tests, and one new table test.
- Nothing outside it: no JSON emitter, no aggregation, no window code, no pricing, no shared frame.

## The five fixes

### 1. The Daily window is back

`short` now always carries the `day` row: the account's daily meter when arkcli published one, else this store's daily cut, else an empty `Totals`, which prints `day —` because a window with no reading prints a dash, never `0%`.

Before: `5h 36.6% (reset 1h 48m) · wk 42.1% (reset 4d 23h)` (no daily cell at all)
After (empty store): `5h — · day — · wk —`

The two tests that asserted "no Daily cell" now assert the cell is present, and the meter test asserts `day 1% (reset ...)`.

### 2. The plan line no longer wraps into a leading separator

The plan line was one footnote, `plan: ... · windows 5h 10% · day 50% · wk 35% · month 100%`. At width 80 the wrap put `·` at the head of the next row, because `·` is its own word to the wrapper. The note is now two footnotes, so a wrapped segment can never begin with a separator:

```
plan: Medium ¥200.00 · 100,000 AFP/mo · CNY
windows 5h 10% · day 50% · wk 35% · month 100%
```

The AFP formula failed the same way at width 60 and is split the same way:

```
AFP = (input + cache read + output) × coef / 10,000
1 AFP = ¥0.002
```

### 3. The per-model table, proven on two models

The table only renders when models carry AFP, which is right for an empty store. On a seeded store with two `agent-plan` turns it draws the full MODEL / COEF / AFP / REQ table (real binary, `-1 --no-api --width 80`):

```
Models
MODEL                COEF AFP REQ
kimi-k3             10.00   6   1
deepseek-v4.1-flash  1.25   2   1
```

The unit test `the_model_table_carries_every_model_with_its_coef_afp_and_requests` builds two models through `window::build` and asserts the header, each id's coefficient, a positive AFP and one request per row. The two runs show different deepseek coefficients because the model carries a promo today (1.25 until 2026-12-30); the unit test pins its own `now`, so it does not depend on the date.

### 4. The headline no longer counts down an unmeasured window

Before: `no usage yet · resets in 24d 11h`
After: `no usage yet · not started yet`

The reset countdown is attached only when the month has a reading. With no turns in the window there is nothing to count down, so the note says the window has not started (the same wording oduse uses). Turns with no published quota still print their AFP estimate with the period countdown, because that window really ran.

## Widths

Width 80:

```
Volcengine ARK · Medium · calendar month · ends 2027-01-01
no usage yet · not started yet
5h — · day — · wk —
0 requests · 0 AFP · 0 tokens
plan: Medium ¥200.00 · 100,000 AFP/mo · CNY
windows 5h 10% · day 50% · wk 35% · month 100%
AFP = (input + cache read + output) × coef / 10,000
1 AFP = ¥0.002
windows: this store's rolling cuts (local)
usage API: API disabled (--no-api)
```

Width 60:

```
Volcengine ARK · Medium · calendar month · ends
2027-01-01
no usage yet · not started yet
5h — · day — · wk —
0 requests · 0 AFP · 0 tokens
plan: Medium ¥200.00 · 100,000 AFP/mo · CNY
windows 5h 10% · day 50% · wk 35% · month 100%
AFP = (input + cache read + output) × coef / 10,000
1 AFP = ¥0.002
windows: this store's rolling cuts (local)
usage API: API disabled (--no-api)
```

Width 120:

```
Volcengine ARK · Medium · calendar month · ends 2027-01-01
no usage yet · not started yet
5h — · day — · wk —
0 requests · 0 AFP · 0 tokens
plan: Medium ¥200.00 · 100,000 AFP/mo · CNY
windows 5h 10% · day 50% · wk 35% · month 100%
AFP = (input + cache read + output) × coef / 10,000
1 AFP = ¥0.002
windows: this store's rolling cuts (local)
usage API: API disabled (--no-api)
```

TTY path, `script -q /dev/null arkuse -1 --no-api --width 80 | cat -v` (SGR kept: bold title, cyan headline, dim rows; the pty's `^M` and `script`'s own `^D^H^H` prefix are not ours; `cat -v` mangles the multibyte glyphs):

```
^D^H^H^[[1mVolcengine ARK^[[0m^[[2m · Medium · calendar month · ends 2027-01-01^[[0m^M
^[[36mno usage yet · not started yet^[[0m^M
^[[2m5h �M-^@M-^T · day �M-^@M-^T · wk �M-^@M-^T^[[0m^M
0 requests · 0 AFP · 0 tokens^M
^[[2mplan: Medium ¥200.00 · 100,000 AFP/mo · CNY^[[0m^M
^[[2mwindows 5h 10% · day 50% · wk 35% · month 100%^[[0m^M
^[[2mAFP = (input + cache read + output) �M-^W coef / 10,000^[[0m^M
^[[2m1 AFP = ¥0.002^[[0m^M
^[[2mwindows: this store's rolling cuts (local)^[[0m^M
^[[2musage API: API disabled (--no-api)^[[0m^M
```

No gauge on this frame because a gauge needs a reading; a measured frame draws it (seen at width 80 with two models: `  ╱╱╱╱╱╱╱╱╱╱╱╱╱╱╱╱╱╱╱╱`).

## Machine surface

`--json` is untouched: no JSON emitter is in the diff and every JSON test passes. Sample from the two-model store: `{"source":"opencode","meterSource":"local","summary":{"afp":7.5,...},"models":{"deepseek-v4.1-flash":...,"kimi-k3":...}}`, and the empty store still reports `"daily":null`, `"meterSource":"none"`, because the frame row is presentation, not a new JSON field.

## Gate (foreground)

```
$ cargo test -p cmd-usage
test result: ok. 600 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 91.28s

$ cargo fmt --all -- --check
exit 0 (no output)

$ cargo clippy --all-targets -- -D warnings
Finished `dev` profile [unoptimized + debuginfo] target(s) in 4.39s (no warnings)
```

## Notes

- The one-shot CLI path wraps the frame text a second time by UTF-8 bytes (`arkuse/cli.rs`), while the frame already wraps by display columns. That double wrap is what turned a column-fitting row into an over-byte one. This pass keeps every arkuse footnote short enough to survive it at 60 columns, but the general fix belongs to `cli.rs`, which this lane does not own.
- `--verbose` is unchanged: `GOLDEN_VERBOSE` and `GOLDEN_VERBOSE_NO_PROFILE` still pass byte for byte.
