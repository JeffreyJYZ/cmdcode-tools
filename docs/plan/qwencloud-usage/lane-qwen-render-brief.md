# Brief D — `quse` renderers (compact dashboard, `--json`, statusline)

Adding a Qwen Cloud Token Plan reader (`quse`) to cmdcode-tools at parity with `ocuse`/`arkuse`/`oduse`. This lane owns **presentation only**: it turns the meter + token totals into the frame and the JSON.

## Files you own

- `cmduse/src/quse/render.rs` (dashboard frame, `--json`, statusline)
- tests inline `#[cfg(test)] mod tests` or `cmduse/src/quse/tests/render.rs`

Do not edit `mod.rs`, `status.rs`, `store.rs`, `core/`, `bin/`, `cli.rs`.

## Inputs already built by sibling lanes

```rust
// quse::status
pub struct Meter { pub tier: String, pub tier_name: String, pub status: String,
                   pub used_pct: f64, pub remaining_pct: f64,
                   pub reset_at: Option<i64>, pub period_start: Option<i64>, pub period_end: Option<i64> }
pub enum Source { Cli(Meter), Unavailable(Unavailable) }
pub fn resolve(no_api: bool) -> Source;

// quse::store
pub struct Tokens { pub turns: u64, pub input: u64, pub output: u64, pub reasoning: u64,
                    pub cache_read: u64, pub cache_write: Option<u64> }
pub struct Row { pub id: String, pub tokens: Tokens, pub last_seen_ms: Option<i64> }
pub struct Report { pub providers: Vec<String>, pub by_model: Vec<Row>, pub by_session: Vec<Row>,
                    pub total: Tokens, pub sources: Vec<String> }
pub fn read(since_ms: Option<i64>) -> Report;

// cmduse_core::qwen
pub fn tier(id: &str) -> Option<&'static Tier>;   // Tier { id, name, credits, list_usd, promo_usd }
pub fn model(id: &str) -> Option<&'static ModelRate>;
pub fn price(tokens: &Tokens, rate: &ModelRate, peak: bool) -> Priced; // Priced { usd, credits, conservative_cache }
```

Read the actual files before coding — use their real names and signatures, do not guess past what is there.

## The frame, and its rules

Match the shape `ocuse`/`oduse` settled on — read `cmduse/src/ocuse/render.rs` and `cmduse/src/oduse/render/dash.rs` first.

```
QwenCloud · Essential · month ends 2027-01-02
2.8% of 45,000 credits used · resets in 30d 22h
$3.17 of $112.50 list value · 101 turns · 27.7M tokens

MODEL SPEND
```

Non-negotiable rules, each learned the hard way this week:

1. **The server's `usedPct` is the headline number.** It is the only measured figure; never recompute it from tokens.
2. **Local tokens are attribution, not a meter.** Present them as turns/tokens under a label that says so; never print a local percentage where the server's belongs.
3. **`cache_write: None` prints nothing**, never `0` — the provider never reports it, so a zero would be a fabricated measurement.
4. **One source word per figure, chosen by what produced it** (`server` / `local estimate`), never two stacked qualifiers.
5. **Every percentage names its window.** Only one window exists (monthly). Do not render a 5h or weekly cell — they do not exist on this plan.
6. **A missing value prints `—` or nothing, never `0`** — no reset instant means no countdown, not `reset now`.
7. **Agents bill at the output rate** — when pricing `reasoning`, it is already inside the output bucket; do not add it twice.
8. **`--verbose` must stay byte-identical to today's verbose path** for anything you touch; if this binary has no verbose path yet, add `--verbose` as a superset and say so.

## `--json`

Follow the shared contract in the repo `AGENTS.md` exactly: `source`, `periodStart`/`periodStartAt`/`periodEndAt` (epoch ms) + `periodEnd` (display date), `summary`, and statusline keys `fiveHourSpent`/`fiveHourCap`/`weeklySpent`/`weeklyCap`/`monthSpent`/`monthCap`. **There is no 5h or weekly window on this plan, so those four keys are `null`, never `0`** — a consumer must see absence. Add `credits: {used, total}` and `usd: {used, cap}` derived from 400 credits/$, plus `providers` and `sources` from the store.

`$QWENCLOUD` plan tier is told (`--plan <lite|essential|standard|pro>`), default `essential`, because the CLI's `specCode` is authoritative when it answers and the flag only matters when it does not.

## Tests

- server meter renders its own percentage, and a local estimate never appears beside it as a peer;
- `cache_write: None` produces no zero anywhere in frame or JSON;
- 5h/weekly JSON keys are `null`;
- an unavailable meter renders the reason and no percentage;
- `--verbose` golden unchanged;
- colour flag off produces no ANSI (copy the `every_renderer_respects_the_colour_flag` test pattern).

## Rules

- `rg`, never `grep`/`find`; `fd`, never `find`; explicit paths.
- Foreground only; never watch CI; never commit, push, tag or publish.
- Gate: `cargo test -p cmd-usage quse`, fmt, clippy `-D warnings`.

## Report

`docs/plan/qwencloud-usage/lane-qwen-render-report.md`; reply with the frame you render against the live values.