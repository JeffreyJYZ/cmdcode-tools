# Brief C — `cmduse/src/quse/store.rs` (local attribution from the harness store)

Part of adding a Qwen Cloud Token Plan reader (`quse`) to cmdcode-tools, at parity with `ocuse`/`arkuse`/`oduse`. This lane owns **token attribution only** — no money, no plan table, no rendering.

## Files you own

- `cmduse/src/quse/store.rs` (new — one file)
- tests inline under `#[cfg(test)] mod tests`, or `cmduse/src/quse/tests/store.rs` if that directory already exists with a `mod.rs`

A sibling owns `cmduse/src/quse/mod.rs` and declares `pub mod store;`. Do not edit `mod.rs`, `status.rs`, `core/` or `render/`.

## Read these first, and follow them

- `cmduse/src/ocuse/db.rs` — the existing `opencode.db` reader: query shape, `session_message`, `type='assistant'`, `data.model.providerID`, `data.model.id`, the `data.tokens.*` extraction.
- `cmduse/src/oduse/store.rs` — the same store seen from another binary.
- `cmduse/src/stores.rs` — the shared `pi` (JSONL, `PI_SESSIONS_DIR`) and `dsh` (zstd, `DSH_SESSIONS_DIR`) readers. Reuse it; do not reimplement zstd.

Copy their query idioms rather than inventing new ones. The DB path is `$OPENCODE_DB` then `~/.local/share/opencode/opencode.db`, opened **read-only**.

## Provider filter

Rows whose `data.model.providerID` is `qwencloud-token-plan-tmp`. Also accept any provider id starting `qwencloud` so a second profile or a future rename is not silently dropped — but report which provider ids were actually seen.

## What the store does and does not carry (measured 2026-12-02, 101 rows)

| field | reality |
|---|---|
| `tokens.input` | real, but **non-cached remainder only** — `cached_tokens` is a subset of `prompt_tokens` |
| `tokens.output` | real; **reasoning sits inside completion**, so prompt+completion = the provider's `total_tokens` |
| `tokens.reasoning` | real |
| `tokens.cache.read` | real |
| `tokens.cache.write` | present but **always 0 because the provider sends no such field** — model it as `Option<u64>` and return `None`, never `Some(0)` |
| `tokens.total`, `usage`, `cost` | absent on every row; `cost` reads 0 |

That last point is the whole reason this lane exists: the store cannot price anything, so any money figure must come from `status.rs` (server) and `core` (rates). Your job is exact tokens plus honest presence flags.

## Shape to return

```rust
pub struct Tokens {
    pub turns: u64,
    pub input: u64,
    pub output: u64,
    pub reasoning: u64,
    pub cache_read: u64,
    pub cache_write: Option<u64>,   // None = the provider never reports it
}
pub struct Row {                       // one model, or one session
    pub id: String,
    pub tokens: Tokens,
    pub last_seen_ms: Option<i64>,
}
pub struct Report {
    pub providers: Vec<String>,        // every qwencloud* provider id actually seen
    pub by_model: Vec<Row>,            // sorted by tokens, biggest first
    pub by_session: Vec<Row>,
    pub total: Tokens,
    pub sources: Vec<String>,          // "opencode", "pi", "dsh" — only those actually read
}
pub fn read(since_ms: Option<i64>) -> Report;
```

`since_ms` is a read cutoff, not a window. An absent store is an empty `Report` with the reason in `sources`, never an error. Sort by spend-shape (total tokens) descending, name as tiebreak — the repo rule.

## Rules

- Hermetic tests: build a temp SQLite with the same `session_message` shape, insert rows for this provider and for an unrelated provider, assert the filter, the `cache_write: None`, and the reasoning-inside-output invariant. Never touch the user's real DB in a test.
- `rg`, never `grep`/`find`; `fd`, never `find`; explicit paths.
- Foreground only; never watch CI; never commit, push, tag or publish.
- Gate: `cargo test -p cmd-usage quse` (narrow — siblings are editing the tree), plus fmt and clippy `-D warnings`.

## Report

`docs/plan/qwencloud-usage/lane-qwen-store-report.md`; reply with the types and which provider ids were found on this machine.