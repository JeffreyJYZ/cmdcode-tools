# Brief B — `cmduse/src/quse/status.rs` (the meter, from the `qwencloud` CLI)

Part of adding a Qwen Cloud Token Plan reader (`quse`) to cmdcode-tools, at parity with `ocuse`/`arkuse`/`oduse`. This lane owns **only** the process call and its parsing.

## Files you own (touch nothing else)

- `cmduse/src/quse/status.rs` (new — one file, no subdirectory)
- `cmduse/src/quse/tests/status.rs` (new) plus the `#[cfg(test)] mod tests;` line belongs to whoever owns `tests/mod.rs` — if that file does not exist yet, put your tests inline in `status.rs` under `#[cfg(test)] mod tests` and say so in your report

Another lane owns `cmduse/src/quse/mod.rs` and declares `pub mod status;`. Do not create or edit `mod.rs`, `store.rs` or anything under `core/`. The tree will not compile until the sibling lanes land — expected, do not stub their files.

## The one command that works

```
qwencloud subscription tokenplan status --format json
```

Real shape (2026-12-02, Essential, active):

```json
{"product":"Token Plan Team Edition","period":null,
 "individual":{
   "edition":"individual","commodityCode":"sfm_tokenplansolo_public_intl",
   "status":"active","type":"token_plan_individual_essential","name":"Essential","specCode":"essential",
   "period":{"start":"2026-12-02T12:41:56.000Z","end":"2027-01-02T16:00:00.000Z","remainingDays":31},
   "tiers":[{"tier":"essential","windowType":"monthly","usedPct":2.8151,
             "remainingPct":97.1849,"resetAt":"2027-01-02T16:00:00.000Z"}],
   "monthlyCredits":{"usedPct":2.8151,"resetTime":"2027-01-02T16:00:00.000Z","remainingPct":97.1849}}}
```

`windowType` is **always** `monthly` — the weekly quota was removed 2026-09-22 and there is no 5-hour window. Do not invent windows; if a future payload carries another `windowType`, surface it as an extra window rather than dropping it.

**Never call `qwencloud usage summary`.** It reports `token_plan.subscribed: false` with 0 credits on this active plan and is useless. Put that in a code comment with the date so nobody wires it later.

## Second, optional command

```
qwencloud billing summary --format json
```

Real shape: `{"currency":"USD","cycles":[{"billingCycle":"202612","pretaxAmount":"5.000000","tax":"0.450000","aftertaxAmount":"5.450000"}],"totals":{...}}`. This is the **only** trustworthy record of what was actually paid — the plan catalogue disagrees with it. Expose it as an optional `Paid { amount: f64, currency: String, period: String }`; a failure here must never fail the meter.

## Resolution and failure

- Binary: `$QWENCLOUD_BIN`, then `qwencloud` on `PATH`, then `~/.bun/bin/qwencloud`. Cache the resolved path in a `OnceLock`; read env per call so tests can stub it.
- Timeouts: 8s cold, 4s steady. A timeout yields `Unavailable::Timeout`, never a zero.
- Distinguish, as named variants: binary missing, not logged in (`auth status` exit code 2 or an auth error on stderr), timeout, malformed JSON, command failed with a message.
- stderr carries the reason; parse the message, not the first `{`.

## Shape to return

```rust
pub struct Meter {
    pub tier: String,          // specCode, e.g. "essential"
    pub tier_name: String,     // "Essential"
    pub status: String,        // "active"
    pub used_pct: f64,         // the server's own number, verbatim
    pub remaining_pct: f64,
    pub reset_at: Option<i64>, // epoch ms
    pub period_start: Option<i64>,
    pub period_end: Option<i64>,
}
pub enum Source { Cli(Meter), Unavailable(Unavailable) }
pub fn resolve(no_api: bool) -> Source;
pub fn paid() -> Option<Paid>;
```

No credits, no dollars, no plan table — the tier's credit allowance and the pricing math live in `core`, another lane. Return the server percentage verbatim and let the renderer label it.

## Rules

- Tests must be hermetic: a fake `qwencloud` script written into a temp dir, pointed at by `QWENCLOUD_BIN`, covering: healthy payload, timeout, missing binary, non-zero exit with a message, malformed JSON. Never write into the user's `$HOME`; never hit the network.
- `rg`, never `grep`/`find`; `fd`, never `find`; explicit paths.
- Foreground commands only; never watch CI; never commit, push, tag or publish.
- Gate: `cargo test -p cmd-usage quse` (narrow, other lanes are editing the tree), plus `cargo fmt`/`cargo clippy -p cmd-usage --all-targets -- -D warnings`.

## Report

`docs/plan/qwencloud-usage/lane-qwen-status-report.md`; reply with the `Meter`/`Source` definitions and the failure variants you classified.