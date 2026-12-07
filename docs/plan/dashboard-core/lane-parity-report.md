# Lane report: cross-binary frame parity test

Status: done. `cmduse/tests/frame_parity.rs` exists and its 9 tests pass; `cargo clippy --all-targets -- -D warnings` is clean. `cargo fmt --all -- --check` reports no diff in this lane's file but exits 1 on sibling files it does not own (see Gate).

## Files

- `cmduse/tests/frame_parity.rs` (new, the only path touched): one integration test target in the `cmd-usage` package, driving the crate's public surface (`cmd_usage::frame`, the public per-binary render modules, and the built `cmduse` binary).

No source file was edited. The `cmduse/tests/` directory already existed (`signals.rs`).

## Assertion list

Every assertion is against the public API, the public render entry points, or the built binary's plain output; nothing parses a coloured terminal frame.

1. `every_binary_dashboard_is_a_frame_drawn_by_the_shared_renderer`
   - One fixture per binary (`cmduse`, `ocuse`, `arkuse`, `oduse`, `quse`) is annotated as `Frame` and passed to `frame::render`, so the type path is `Frame -> frame::render -> String` at compile time.
   - Render is deterministic for each fixture, and the first line is the frame's own title.
   - The fixture function has an exhaustive match with a panic arm, so a new binary must be added here.

2. `a_source_word_cannot_disagree_with_the_row_it_labels`
   - For each binary fixture, the headline row's `pct_source.word()` must be the trailing source on the headline (`· server`, `· local`).
   - No other source word may appear on the headline lines, so a word can never describe a different row's figure.

3. `a_window_without_a_reading_prints_its_note_or_a_dash_never_zero`
   - A window with `pct: None` and no note prints `—`; with a note it prints that note.
   - Neither case may print `0%` anywhere.

4. `a_server_percent_prints_verbatim_and_a_local_one_to_one_decimal`
   - `PctSource::Server` prints verbatim: `53.0` -> `53%`, `53.5` -> `53.5%`.
   - `PctSource::Local` prints one decimal: `36.66` -> `36.7%`.
   - `PctSource::Blended` uses multiply-rounding: `2.25` -> `2.3%` (what `{:.1}` would print as `2.2`).

5. `plain_output_carries_no_escapes_and_ascii_uses_hash_and_dash`
   - Plain output contains no `ESC`.
   - Coloured output does contain SGR, and stripping SGR gives back the plain text byte for byte.
   - ASCII mode fills the gauge with `#`, leaves `-`, and contains no `━`/`╱`.

6. `quse_dashboard_is_exactly_a_frame_render`
   - Builds a real `View` from public `Source::Cli(Meter)`, `store::Report::default()` and the public `View` fields, then rebuilds the frame from the public accessors (`meter`, `catalog_tier`, `server_credits_used`, `server_usd_used`, `usd_cap`, `period_end_ms`).
   - Asserts `quse::render::dashboard(&view) == frame::render(&expected, &RenderOptions::at(0))`, so if quse stops handing a `Frame` to the shared renderer the strings diverge. It also contains the `server` source word.
   - This is the concrete type-path proof for a binary: the finished string is the shared renderer's output.

7. `ocuse_arkuse_oduse_public_dashboards_are_plain_and_fabricate_no_zero`
   - Calls the public `render_dashboard` of `ocuse`, `arkuse` and `oduse` with empty, hermetic reports (and the real Go plan from `oduse::od::catalog()`).
   - Each output starts with its frame title, contains no escape byte, and contains no `0%` where no window had a reading.

8. `cmduse_binary_plain_dashboard_is_the_shared_frame`
   - `cmduse`'s dashboard is only reachable through its binary, so it runs `CARGO_BIN_EXE_cmduse --once --width 80` hermetically: temp `HOME` and all four XDG dirs, `CMD_API_KEY`/`OPENCODE_DB` unset, and a temp config with `check_updates: false`. No network and no home-directory read.
   - The stdout must equal `wrap_text(frame::render(expected_frame), 80)` exactly, where the expected frame is the empty account's: title, free plan, the credit-source footnote and the actionable error line. It also asserts no escape byte and no `0%`.

9. `a_model_table_rides_the_same_frame`
   - A `ModelTable`/`ModelRow` set through `Frame` still renders through the same entry point, keeping the table types in the parity contract.

## Per-binary coverage

| binary | exact frame equality | frame rules on its fixture | public dashboard rules |
|---|---|---|---|
| cmduse | yes, via the built binary's plain output | yes | n/a (dashboard is private) |
| ocuse | no (`frame_of` is private) | yes | yes (plain / no `0%` / header) |
| arkuse | no (`frame_of` is private) | yes | yes (plain / no `0%` / header) |
| oduse | no (`frame_of` is private) | yes | yes (plain / no `0%` / header) |
| quse | yes, `dashboard == frame::render(expected)` | yes | yes (source word) |

Nothing is pending from the sibling adapter lane: the tree compiles and all five binaries answered the public calls. Exact frame equality for `ocuse`/`arkuse`/`oduse` would need their `frame_of` to be reachable from outside the crate; this lane may add one file only, so it pins the rules those outputs must obey instead.

## Gate (foreground)

```
$ cargo test -p cmd-usage --test frame_parity
running 9 tests
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.25s
```

```
$ cargo clippy --all-targets -- -D warnings
Finished `dev` profile [unoptimized + debuginfo] target(s) in 16.74s
(exit 0)
```

```
$ cargo fmt --all -- --check
(no diff in cmduse/tests/frame_parity.rs)
exit 1: diffs in cmduse/src/main_tests.rs and cmduse/src/oduse/render/dash_tests.rs,
neither of which this lane owns or touched
```

## Notes

- `cmduse/tests/frame_parity.rs` is 502 lines. The repo's 200-line cap normally means splitting a file, but this lane owns exactly one new path, so the cap and the one-file constraint cannot both hold; the file is split by test responsibility instead.
- Mistake to record: one shell command in this session contained `sed -n` while inspecting `oduse/window/totals.rs`. The shell guard blocked it, nothing ran, and the file was read with `read` instead.
