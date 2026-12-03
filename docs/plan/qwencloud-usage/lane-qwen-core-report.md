# Lane A report — `core/qwen.json` + `cmduse_core::qwen`

Status: **done**. Gate green: `cargo test -p cmduse-core` (41 unit + 6 integration tests, 0 failed), `cargo fmt --all -- --check` clean, `cargo clippy -p cmduse-core --all-targets -- -D warnings` clean. `cargo check -p cmd-usage` also clean once the sibling lanes' `status.rs`/`store.rs` landed.

## Files touched

- `core/qwen.json` (new)
- `core/src/qwen.rs` (new)
- `core/tests/qwen.rs` (new — integration test pinning the JSON against the statics)
- `core/src/lib.rs` — one line, `pub mod qwen;`
- `cmduse/src/quse/mod.rs` (new) — declares `pub mod status;` and `pub mod store;` only
- `cmduse/src/lib.rs` — one line, `pub mod quse;`

No other file. `cmduse/src/quse/status.rs` and `store.rs` were never opened for writing.

## JSON schema (`core/qwen.json`)

```json
{
  "extractedAt": "2026-12-02",
  "source": "…where each figure came from…",
  "currency": "USD",
  "creditUnit": "1 credit = $0.0025 …",
  "creditsPerUsd": 400,
  "creditsPerUsdDerived": true,
  "creditsPerUsdSource": "Derived, not published. …",
  "notes": ["8 strings: monthly-only window, anniversary month, null cache rate, reasoning-at-output, cache_write always absent, peak block, catalogue-vs-bill"],
  "tiers": [
    { "id": "lite",      "name": "Lite",      "credits": 20000,  "listUsd": 8,  "promoUsd": 3  },
    { "id": "essential", "name": "Essential", "credits": 45000,  "listUsd": 16, "promoUsd": 10 },
    { "id": "standard",  "name": "Standard",  "credits": 80000,  "listUsd": 25, "promoUsd": 18 },
    { "id": "pro",       "name": "Pro",       "credits": 200000, "listUsd": 51, "promoUsd": 43 }
  ],
  "models": [
    { "id": "deepseek-v4.1-flash-1017", "inputUSDPerM": 0.3, "outputUSDPerM": 1.2,
      "cacheUSDPerM": null, "offPeakFraction": 0.5, "peakWindow": "08:00-22:00 UTC+8", "note": "…" },
    { "id": "qwen4-max", "inputUSDPerM": 1.5, "outputUSDPerM": 4.5,
      "cacheUSDPerM": null, "offPeakFraction": null, "note": "…" },
    { "id": "glm-5.3",   "inputUSDPerM": 1.4, "outputUSDPerM": 4.4,
      "cacheUSDPerM": null, "offPeakFraction": null, "note": "…" }
  ]
}
```

`creditsPerUsdDerived: true` is an explicit boolean rather than something a reader has to infer from prose, and a test asserts it is present and true — the brief's "mark it `derived`" is machine-checkable, not just a note.

## Rust API landed (`cmduse_core::qwen`)

```rust
pub const CREDITS_PER_USD: f64 = 400.0;
pub const QWEN_JSON: &str = include_str!("../qwen.json");

pub struct Tier { pub id, pub name: &'static str, pub credits: u64,
                  pub list_usd: f64, pub promo_usd: f64 }
pub struct ModelRate { pub id: &'static str, pub input_usd_per_m: f64,
                       pub output_usd_per_m: f64,
                       pub cache_usd_per_m: Option<f64>,
                       pub off_peak_fraction: Option<f64> }

pub fn tiers() -> &'static [Tier];
pub fn tier(id: &str) -> Option<&'static Tier>;
pub fn models() -> &'static [ModelRate];
pub fn model(id: &str) -> Option<&'static ModelRate>;

pub struct Tokens { pub input, pub output, pub reasoning, pub cache_read: u64,
                    pub cache_write: Option<u64> }
pub struct Priced { pub usd: f64, pub credits: f64, pub conservative_cache: bool }
pub fn price(tokens: &Tokens, rate: &ModelRate, peak: bool) -> Priced;

pub fn monthly_credits_used(pct: f64, tier_credits: u64) -> f64;
pub fn usd_left(credits_left: f64) -> f64;
```

`Tokens` and `Priced` derive `Default`, so a caller can fill one field and let the rest be zero, and a turn with no cache write is `cache_write: None`.

## Decisions worth reviewing

1. **Statics beside the JSON, pinned by a test.** The brief's API exposes `&'static str` ids, which a runtime-parsed value cannot produce without leaking, and `cmduse-core` has no runtime `serde_json` dependency (only `build-dependencies`/`dev-dependencies`). So the table exists twice: as JSON (the human-edited source, with the provenance prose) and as Rust statics (what the API returns). `core/tests/qwen.rs` parses `QWEN_JSON` and asserts every field of every tier and model against the statics, plus the derived-ratio flag and the absence of a modelled weekly/5-hour window. Editing one side alone fails the gate; this is the same guarantee `build.rs` gives `plans.json`, without adding a runtime dependency.
2. **Cache read priced at the input rate, always flagged.** `price` returns `conservative_cache: true` whenever it had to use the input rate because `cache_usd_per_m` was `None`. When a model ever publishes a cache rate the flag goes false and the rate is used as published.
3. **`cache_write` priced at the input rate too.** It is `Option` because the provider never reports it; if a future payload ever carries one, the same conservative direction applies (no write rate is published either). `Some(0)` and `None` price identically today, and a test pins that.
4. **A model without peak pricing ignores the `peak` flag** rather than treating `peak: false` as an error. `qwen4-max`/`glm-5.3` have `off_peak_fraction: None`, so `factor` is 1.0 either way; a test asserts peak and off-peak pricing are byte-identical for them.
5. **Unknown ids return `None`, never a default.** A missing rate would silently misprice every turn, so the caller must print the turn as unpriced instead.

## Tests

Unit (`core/src/qwen.rs`): every tier round-trips · unknown tier/model id → `None` (including a near-miss `glm-5`) · every model round-trips · reasoning bills at the output rate (1M output $4.50, 1M output + 1M reasoning $9.00) · unpublished cache priced at input and flagged · off-peak halves both rates exactly · a model without peak pricing ignores the flag · `None` and `Some(0)` cache write agree · credits = usd × 400 · `monthly_credits_used`/`usd_left` are inverse (25% of 45,000 = 11,250 credits = $28.125) · zero tokens price to zero.

Integration (`core/tests/qwen.rs`): every tier field, every model field (`cacheUSDPerM` read as nullable f64), the derived-ratio marker, no published cache rate on any model, only the DeepSeek model halves off-peak, and no weekly/5-hour key in the JSON.

## Not done, by design

- No credits → dollars *display* helper for the derived ratio beyond `CREDITS_PER_USD` and `usd_left`; the renderer owns labelling it "derived".
- No peak-window predicate (i.e. an `is_peak(at_ms)`). The brief gives peak as a `bool` argument to `price`, and the UTC+8 08:00–22:00 rule is stated in the JSON's `peakWindow` and note; a caller that needs a clock-derived answer can add one when the store lane's turn timestamps are being priced. Flagging it here rather than inventing an unexercised function.
