# Brief C report — `cmduse/src/quse/store.rs`

Landed: `cmduse/src/quse/store.rs` (new, one file, ~700 lines with inline tests). Nothing else touched — `mod.rs` and `status.rs` arrived from the siblings while I worked, and my module compiles against them unchanged.

## Public surface

```rust
pub const PROVIDER: &str = "qwencloud-token-plan-tmp";
pub fn is_plan_provider(provider: &str) -> bool;   // any `qwencloud*` id

pub struct Tokens {
    pub turns: u64,
    pub input: u64,          // non-cached remainder only
    pub output: u64,         // completion; reasoning sits INSIDE this
    pub reasoning: u64,
    pub cache_read: u64,
    pub cache_write: Option<u64>,   // None = the provider never reports it
}
impl Tokens {
    pub fn total(&self) -> u64;     // input + output + cache_read + cache_write?
    fn add(&mut self, other: &Tokens);
}

pub struct Row { pub id: String, pub tokens: Tokens, pub last_seen_ms: Option<i64> }

pub struct Report {
    pub providers: Vec<String>,     // every qwencloud* id actually seen, sorted
    pub by_model: Vec<Row>,         // total tokens desc, name tiebreak
    pub by_session: Vec<Row>,
    pub total: Tokens,
    pub sources: Vec<String>,       // only the stores that contributed rows
}

pub fn read(since_ms: Option<i64>) -> Report;
pub fn opencode_home() -> String;
pub fn default_path() -> String;    // $OPENCODE_DB, then ~/.local/share/opencode/opencode.db
```

Private: `read_opencode`/`read_v2`/`read_legacy` (read-only SQLite, v2 `session_message` with `type='assistant'`, legacy `message` fallback), `read_external` (reuses `crate::stores::read`, so `pi` JSONL and `dsh` zstd are not reimplemented), `build`/`fold`/`rows` for the aggregation and sort.

## Measured on this machine (2026-12-02)

Provider ids seen in `session_message`: **one** qwencloud id, `qwencloud-token-plan-tmp`, 208 rows / 4 sessions, all on `deepseek-v4.1-flash-1017`. No `qwencloud*` rows in `pi` (1 session file) or `dsh` (12 session files) — so a live `read` reports `sources: ["opencode"]` only.

Token reality, matching the brief and re-verified:

- `tokens.cache.write` present and `0` on **every** row — hence `Option<u64>` returning `None`.
- `tokens.total` and `usage` absent on every row; `cost` reads `0`.
- `reasoning` **is** a subset of `output`, not an addition to it. The brief's invariants confirm as: prompt+completion = provider `total_tokens`, and reasoning ≤ the completion that contains it.

One correction to the brief's wording worth recording: on 65 of 219 rows here `reasoning > output` as two raw fields, because opencode reports `output` as the visible completion and `reasoning` as its own counter — so the containment is at the provider's `total_tokens` level, not a numeric `reasoning <= output`. The code therefore **never adds** `reasoning` to `total()`; it only carries it for display. `total()` = input + output + cache_read + cache_write?, which is the sum the credit formula in `core::qwen` needs.

## Tests (9, inline `#[cfg(test)] mod tests`)

Hermetic temp SQLite only, never the user's store:

- `reads_only_plan_rows_and_skips_inflight` — filter, in-flight skip, two provider ids both reported.
- `an_unreported_cache_write_is_none_not_zero`.
- `reasoning_is_inside_output_not_added_to_the_total` — total 1_038, not 1_088.
- `rows_sort_by_total_tokens_then_name` — models and sessions.
- `since_is_a_read_cutoff`.
- `an_absent_store_is_an_empty_report` — no panic, empty `sources`.
- `legacy_rows_read_too` — v1 flat shape.
- `a_reported_cache_write_survives_a_fold` — `Some` not erased by a `None` sibling.
- `the_provider_filter_is_the_vendor_prefix`.

## Gate

- `cargo test -p cmd-usage quse` — **all green** (mine 9/9, sibling `status` 15/15).
- `rustfmt --check cmduse/src/quse/store.rs` — clean.
- `cargo clippy -p cmd-usage --all-targets -- -D warnings` — clean.

One note for whoever lands the tree: `cargo fmt --all --check` currently flags `cmduse/src/lib.rs` — a sibling's edit left `mod paths;` glued onto the line after `pub mod quse;` (`pub mod quse;\n-mod paths;mod render;`). That is not my file and I did not touch it.
