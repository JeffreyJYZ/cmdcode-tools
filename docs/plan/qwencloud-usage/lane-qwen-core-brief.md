# Brief A — `core/qwen.json` + `cmduse_core::qwen` (data and credit math)

Part of adding a Qwen Cloud Token Plan reader (`quse`) to cmdcode-tools, at parity with `ocuse`/`arkuse`/`oduse`. This lane owns the **data and pure math** only.

## Files you own (touch nothing else)

- `core/qwen.json` (new)
- `core/src/qwen.rs` (new)
- `core/src/lib.rs` — **one line only**: `pub mod qwen;`
- `cmduse/src/quse/mod.rs` (new) — declares `pub mod status;` and `pub mod store;` only, nothing else
- `cmduse/src/lib.rs` — **one line only**: declare `pub mod quse;`
- tests you add inside `core/src/qwen.rs` (`#[cfg(test)]`) or `core/tests/qwen.rs`

Two other lanes are creating `cmduse/src/quse/status.rs` and `cmduse/src/quse/store.rs` right now. Your `mod.rs` must declare both, and you must not create or edit those files. The tree will not compile until they land — that is expected; do not "fix" it by writing stubs into their files.

## Verified facts to encode (do not re-derive, do not probe)

Read from `qwencloud subscription tokenplan list/status` and `billing summary` on 2026-12-02:

- Tiers, `credits` = monthly quota, USD list and promo price:
  `lite` 20,000 · $8 / $3 · `essential` 45,000 · $16 / $10 · `standard` 80,000 · $25 / $18 · `pro` 200,000 · $51 / $43
- **The only window is monthly.** The weekly quota was removed 2026-09-22; there is no 5-hour window. Do not model one.
- The month is the **subscription anniversary**, given by `individual.period.start` / `.end`, never a calendar month.
- **400 credits per $1 of list-price usage** (1 credit ≈ $0.0025). This is derived, not published — mark it `derived` in the JSON with a `source` string naming the docs page and the worked example it comes from.

Model rates, USD per 1M tokens (Singapore / International list price):

| model | input | output | cache read | notes |
|---|---|---|---|---|
| `deepseek-v4.1-flash-1017` | 0.30 | 1.20 | **unknown** | peak 08:00–22:00 UTC+8; off-peak halves input and output |
| `qwen4-max` | 1.50 | 4.50 | unknown | no peak pricing |
| `glm-5.3` | 1.40 | 4.40 | unknown | no peak pricing |

**`cache_stream` rate is genuinely unpublished for all three.** Do not invent a number: represent it as `null`, and have the credit helper **price a cache read at the model's input rate** while returning a flag saying the figure is conservative. The measured implied rate on this account sat between a quarter and a half of input, so input rate is an upper bound — that is the honest direction to be wrong in.

## API to expose (approximately; use judgement on naming)

```rust
pub struct Tier { pub id: &'static str, pub name: &'static str, pub credits: u64,
                  pub list_usd: f64, pub promo_usd: f64 }
pub struct ModelRate {
    pub id: &'static str,
    pub input_usd_per_m: f64,
    pub output_usd_per_m: f64,
    pub cache_usd_per_m: Option<f64>,   // None = unpublished
    pub off_peak_fraction: Option<f64>, // Some(0.5) for ds1017, None otherwise
}
pub fn tiers() -> &'static [Tier];
pub fn tier(id: &str) -> Option<&'static Tier>;
pub fn models() -> &'static [ModelRate];
pub fn model(id: &str) -> Option<&'static ModelRate>;
pub const CREDITS_PER_USD: f64 = 400.0;

pub struct Tokens { pub input: u64, pub output: u64, pub reasoning: u64,
                    pub cache_read: u64, pub cache_write: Option<u64> }
pub struct Priced { pub usd: f64, pub credits: f64, pub conservative_cache: bool }
pub fn price(tokens: &Tokens, rate: &ModelRate, peak: bool) -> Priced;
```

`reasoning` bills at the output rate (CoT and answer are one output bucket). `cache_write` is `Option` because this provider never reports it — a `Some(0)` would be a fabricated measurement.

Add `pub fn monthly_credits_used(pct: f64, tier_credits: u64) -> f64` and `pub fn usd_left(credits_left: f64) -> f64` if they make call sites cleaner.

## Rules

- `include_str!` the JSON the way `build.rs` does for `plans.json`; no runtime file IO in core.
- `rg`, never `grep`/`find`; `fd`, never `find`; explicit paths.
- Foreground builds; never watch CI; never commit, push, tag or publish.
- Tests: every tier parses; `price` bills reasoning at output rate; cache priced at input rate when unpublished and flagged; off-peak halves both rates; unknown model id returns `None` rather than a default rate.
- Gate: `cargo test -p cmduse-core` and `cargo fmt`/`cargo clippy -p cmduse-core --all-targets -- -D warnings`.

## Report

`docs/plan/qwencloud-usage/lane-qwen-core-report.md`, and reply with the JSON schema plus the function list you landed.