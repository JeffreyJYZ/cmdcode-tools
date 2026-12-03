# Brief H report — parity script, docs, and the repo memory entries

Status: **done**. Gate green. Nothing committed, pushed, tagged or published.

## Files touched

- `scripts/check-parity.ts` — `quse` added to `BINS`; allow-list differences declared with reasons; the PASS line now derives its binary count instead of hardcoding `4`
- `cmduse/README.md` — new `### quse — Qwen Cloud Token Plan (same crate, fifth binary)` section, plus "all four" → "all five" where the statement is a family fact
- `cmduse/cmduse.1` — `quse` in `NAME`/`DESCRIPTION`/`SEE ALSO`, a `QUSE` section (synopsis, commands, options, data and windows, files), "all four" → "all five" on the shared statusline/`--width`/MCP statements
- `AGENTS.md` — layout (`qwen.json`, `quse, qusedev`, `src/quse/`), six parity/contract bullets widened to five binaries, eight new `quse` bullets, release-list bullet generalised
- `cmduse/Cargo.toml` — **not touched**; the plumbing lane had already added both `[[bin]]` entries (`quse`, `qusedev`), verified before editing

No `src/` file was written by this lane.

## AGENTS.md bullet count

`rg -c '^- ' AGENTS.md`: **77 before (HEAD) → 86 after**, a rise of exactly 9 (`git diff -U0 AGENTS.md` shows 17 `+-` lines against 8 removed, 9 net). The nine are the `quse` fact bullets: credits-and-derived-ratio, `usage summary` banned, one monthly window, no published cache rate, a local price never beside the server's, no cache write/total/cost in the store, `reasoning` as its own counter, no `--profile`/`--infer-anniversary`, and the `--gated`/`--cache`/`--no-cache` no-ops. Every other edit in that file changes an existing bullet in place (parity rule, MCP parity, five readers registered, machine-readable surfaces, report envelopes, `pi`/`dsh` readers, release-list sibling bullet, Homebrew `bin.install`).

## Parity

Flags `quse --help` advertises, measured against `ocuse`:

```
--bar-width --bursts --cache --csv --days --db --dismiss-update --gated --help
--hours --interval --json --last --no-api --no-cache --once --period-start
--plain --plan --rows --since --tz --verbose --version --watch --width --window
```

Only three differences from the four existing binaries, each source-forced:

| flag | why |
|---|---|
| `--infer-anniversary` absent | the anniversary is the server's own `individual.period`; there is no local period to infer, and inferring one from history would guess a boundary the source publishes |
| `--no-cache` present | accepted beside `--cache` for the same reason `quse` accepts the cache pair at all: it has no cache to turn off, and a user reaching for the shorthand should not hit an unknown-arg error for a family flag |
| `--no-catalog` absent | Qwen's rates are baked in `core/qwen.json` with nothing to fetch, so the flag would be meaningless |

`--gated`, `--db`, `--no-api`, `--plan`, `--window` and `--period-start` were already allow-listed for the other binaries; their `binaries` sets were widened to include `quse` and each `reason` extended to say why `quse` has the same flag. `--cache`'s reason was rewritten because `quse`'s `--cache` is a no-op rather than a catalogue TTL — leaving the old wording would have stated something false about `quse`.

Result:

```
PASS parity check: 5 binaries, 34 flags, 15 allowed differences
```

Binaries were rebuilt with `cargo build --bins` first, so parity resolved `target/debug/qusedev` rather than any installed copy (confirmed in the run's own header line).

## Docs written

The `quse` README section follows the file's existing shape (an `### <bin> — <product> (same crate, Nth binary)` block per binary) and documents only what the lane reports and the source establish:

- one window, monthly on the subscription anniversary; 5-hour and weekly absent as `null`, never `0`
- the meter is `qwencloud subscription tokenplan status --format json` → `individual.tiers[0].usedPct`, and `usage summary` is named as forbidden with the reason (team product code, `subscribed: false`)
- `400 credits = $1` marked **derived**, in the prose and in `creditsPerUsdDerived: true`
- no cache rate published → the local price is an upper bound, kept out of the frame and present only as `usdUpperBound` with its label in `--json`; `cacheWrite` `null`, never `0`; `reasoning` summed once at the output rate; DeepSeek halves off-peak `22:00–08:00 UTC+8`
- tier prices, and the fact that what was actually paid is only knowable from `qwencloud billing summary`
- `--profile`/`--infer-anniversary` absent with the reason; `--gated`, `--cache <dur>` and `--no-cache` documented as accepted no-ops (a Token Plan gates no model, and its rates are baked with no cache to expire)

Two doc statements written earlier in this lane were **corrected against the built binary and the code**, not left as guesses: the frame prints no local dollar figure (the model block is `MODEL TURNS TOKENS`), and `--json` carries `usd` (server-derived) plus `usdUpperBound` (local, labelled) plus `planCost` — so `usd.conservative` and `summary.usd` do not exist and are not documented. The same check found that `quse/cli.rs` lifts `--cache`/`--no-cache` and discards them (`let (argv, model_id, _cache, cache_error)`), so an earlier draft that called them "the TTL of the store scan" was **wrong** and is now documented as a no-op in the README, the man page, the parity reason and the AGENTS bullet. `statusline --json` carries `creditsPerUsd` and `localTurns` only (no `usdUsed`/`usdCap`), which is what the docs now say.

## Live values used, all read from this tree's build

```
QwenCloud · Essential · month ends 2027-01-02
3.3% of 45,000 credits used (1,496) · $3.74 of $112.50 used · resets in 30d 13h · server
255 turns · 70.1M tokens · local

MODEL TOKENS
MODEL                    TURNS TOKENS
deepseek-v4.1-flash-1017   255  70.1M
```

The statusline JSON's shared keys carry `fiveHourCap`/`fiveHourSpent`/`weeklyCap`/`weeklySpent` as `null` and `monthCap: 45000`, matching what the docs claim.

## Gate

```
bun parity                                  PASS parity check: 5 binaries, 34 flags, 15 allowed differences
cd opencode-plugin && bun test               396 pass, 0 fail
bun check                                    ✓ No type errors in 83 files
bun fmt --check                              All 92 files are formatted.
bunx biome lint                              exit 0
cargo test                                   562 + 41 + 6 tests, 0 failed
cargo fmt --all -- --check                   clean
cargo clippy --all-targets -- -D warnings    clean
```

Two notes on the gate, both re-run to settle:

- `bun test` is **intermittently red on the sibling-spawn tests** in this environment. Measured across eight runs: five came back 0 fail, and three reported exactly one failure from the `real spawn: produced argv cannot start the watch loop` family (`oduse -1 --no-wallet did not exit within 30000ms` and once the `sidebar settings rows` display-order assertion). Each of those tests passes alone (`bun test test/sidebar-settings-rows.test.ts` → 6/6) and the last four consecutive full runs were 396/396, so this is the 30-second spawn budget and ordering assertions going red under machine load — not a regression from this lane, whose five files no plugin test reads.
- `mandoc cmduse/cmduse.1` renders the whole page (exit 0, no diagnostics) and prints the `QUSE` section under both `NAME` and the body. `man -l` is unavailable here and `groff`/`nroff` are not installed, so mandoc is the renderer that proves the roff is well formed.

`bun fmt --check cmduse/README.md` reports the file needs formatting, and `git show HEAD:cmduse/README.md` does too — the README was already non-conforming at HEAD, so this is the repo's pre-existing state, not a markdown dialect this lane introduced. It is left alone rather than reformatted: a formatting sweep over someone else's 400-line file in a docs lane is a bigger diff than the change itself, and no gate in the brief runs `bun fmt` over `md`.
