# Lane report — `cmduse/src/quse/status.rs`

Owner: the meter lane. One file written: `cmduse/src/quse/status.rs` (904 lines,
~370 of them tests). Nothing else touched — no `mod.rs`, no `store.rs`, no `core/`,
no `render/`. No commit, push, tag or publish.

Tests live **inline** in `status.rs` under `#[cfg(test)] mod tests`, not in
`cmduse/src/quse/tests/status.rs`: that directory does not exist yet (it belongs to
whoever owns `tests/mod.rs`), and the brief said to inline in that case. Move them
when the directory lands.

## Shape landed

```rust
pub struct Window {                  // one `tiers[]` row
    pub kind: String,                // wire `windowType`; "monthly" today
    pub used_pct: f64,
    pub remaining_pct: f64,
    pub reset_at: Option<i64>,       // epoch ms; None = absent, never the epoch
}

pub struct Meter {
    pub tier: String,                // specCode, e.g. "essential"
    pub tier_name: String,           // "Essential"
    pub status: String,              // "active"
    pub used_pct: f64,               // the server's own number, verbatim
    pub remaining_pct: f64,
    pub reset_at: Option<i64>,       // epoch ms
    pub period_start: Option<i64>,
    pub period_end: Option<i64>,
    pub windows: Vec<Window>,        // every window listed, so a new one is visible
}

pub struct Paid { pub amount: f64, pub currency: String, pub period: String }

pub enum Source { Cli(Meter), Unavailable(Unavailable) }

pub fn resolve(no_api: bool) -> Source;
pub fn paid() -> Option<Paid>;
pub fn parse(body: &str) -> Result<Meter, Unavailable>;      // public for tests
pub fn parse_paid(body: &str) -> Result<Paid, Unavailable>;  // public for tests
pub fn bin() -> String;                                      // resolved CLI path
```

Two additions beyond the brief's sketch, both additive:

- `Meter.windows` — the brief said to surface an unknown `windowType` rather than
  drop it, and a flat `used_pct` alone cannot carry a second window. The flat
  fields remain the plan's primary (monthly) window, so a future weekly quota can
  never silently displace the month a human reads as "usage".
- `Source::meter()` / `Source::error()` — so a renderer never branches on an
  `Option` and never calls a server figure an estimate.

`Unavailable::reason()` returns one actionable sentence; `is_not_logged_in()`
lets a renderer offer the login command without matching on prose.

## Failure variants

| variant | how it is reached | what the user is told |
|---|---|---|
| `CliMissing(path)` | `spawn` returns `NotFound` — `$QWENCLOUD_BIN`, `PATH` and `~/.bun/bin` all failed | `qwencloud CLI not found (<path>)` |
| `Disabled` | `resolve(true)`, i.e. `--no-api`; never spawns | `API disabled (--no-api)` |
| `NotLoggedIn(msg)` | exit code **2** (`AUTH_FAILURE`), or envelope code containing `AUTH`/`TOKEN_EXPIRED`, or the text `not authenticated` / `not logged in` / `token expired` / `auth login` | `not logged in to Qwen Cloud (<msg>); run \`qwencloud auth login\`` |
| `Timeout(ms)` | the child outlived its budget; killed, not merely abandoned | `qwencloud did not answer within 8s` |
| `Malformed(why)` | exit 0 but stdout is not this command's JSON, has no `individual` block, or carries **no usage window at all** | `qwencloud: unreadable answer (<why>)` |
| `Failed(msg)` | any other non-zero exit, with the message lifted from the stderr envelope | `qwencloud: <msg>` |

Measured live on 2026-12-02 (`qwencloud` 0.x from `@qwencloud/qwencloud-cli`):

- healthy: exit 0, JSON on **stdout**, `individual.tiers[0]` monthly;
- not logged in (empty `HOME`): exit **2**, `{"error":{"code":"AUTH_REQUIRED",
  "message":"Not authenticated. Run: qwencloud login","exit_code":2}}` on **stderr**;
- bad flag: exit **1**, `{"error":{"code":"UNKNOWN_OPTION","message":"unknown
  option '--bogus-flag',"exit_code":1}}` on stderr.

So the exit code is the authoritative auth signal, and the stderr envelope's
`message` is the sentence worth showing. `first_message` deliberately skips the
envelope's brace-only lines and falls back to the last non-empty line, so a
message never arrives as `{`.

`--format json` makes every error a JSON envelope on stderr, which is why the
parser reads the `error.message` field rather than scraping prose.

## The two commands

- Meter: `qwencloud subscription tokenplan status --format json`, 8 s cold /
  4 s steady (`TIMEOUT_MS`, `STEADY_TIMEOUT_MS`; `resolve` uses the cold budget —
  the steady constant is exported for the watch loop to use on later ticks).
- Bill: `qwencloud billing summary --format json`, 4 s, `paid() -> Option<Paid>`.
  Every failure there is `None`, never an error folded into the meter. The
  **after-tax** amount of the **newest** cycle is used: it is what left the
  account, where `pretaxAmount` understates it. `202612` is rendered `2026-12`.

`usage summary` is named and banned in a dated code comment at the top of the file,
so nobody wires it later.

## Binary resolution

`$QWENCLOUD_BIN` read on **every** call (so a test can point each case at its own
stub) → `qwencloud` on `PATH` → `$HOME/.bun/bin/qwencloud`. The cached half is a
`OnceLock<Mutex<Option<(path_value, resolved)>>>` keyed by the `PATH` string it
resolved against, not a bare `OnceLock<String>`: a test that rewrites `PATH` (or a
session whose `PATH` changes) must not get yesterday's answer, while a watch tick
reusing the same `PATH` pays nothing. This diverges from `vela_run`'s plain
`OnceLock` on purpose — the first draft used a bare `OnceLock` and the `PATH`-
fallback test failed, which is exactly the staleness a naive cache hides.

## Parsing decisions worth pinning

- Percentages are kept verbatim (`3.021879704948889`), never rounded or recomputed;
  both halves come from the server and still sum to 100.
- A payload with `tiers: []` **and** no `monthlyCredits` is `Malformed`, not `0%`:
  `0%` is a measurement meaning "empty". The error names the payload's own
  `status` (`pending`), so the reason is actionable.
- `monthlyCredits` is the fallback window when `tiers` is absent — same figure,
  flatter shape.
- An absent `resetAt` is `None`, never the epoch: a far-past reset reads as long
  overdue instead of "no reading".
- A numeric string is accepted wherever a number is expected, because this wire
  mixes shapes elsewhere (`aftertaxAmount`, `pretaxAmount` are strings).

## Tests (18, all green)

Hermetic: every process case writes a `sh` stub named `qwencloud` into a
`tempfile::tempdir()`, pointed at by `QWENCLOUD_BIN`; nothing writes into `$HOME`
and nothing reaches the network. A process-wide `Mutex` snapshots/restores
`QWENCLOUD_BIN`, `HOME` and `PATH`, removing an unset variable on drop rather than
restoring the string `"undefined"`.

Covered: the real captured payload; an unknown `windowType` surfaced not dropped;
`monthlyCredits` fallback; absent reset/period instants as `None`; a window-less
payload as an error; garbage / `[]` / no-`individual` as `Malformed`; a string
percentage; after-tax amount + newest cycle + totals-without-cycles; bin resolution
order including the empty-override and `~/.bun/bin` cases; `--no-api` never
spawning; healthy stub end to end; missing binary; timeout (child killed, call
returns promptly); non-zero exit carrying the message; exit 2 as `NotLoggedIn`;
auth classification from text/code without the exit code; `paid()` `None` on
missing binary, auth refusal and garbage; healthy billing stub.

## Gate

Run from the repo root at 2026-12-02 22:5x, with the sibling `mod.rs`/`store.rs`
and `core/qwen.rs` present but `mod.rs` not necessarily final:

- `cargo test -p cmd-usage quse::status` — **18 passed, 0 failed**.
- `cargo clippy -p cmd-usage --all-targets -- -D warnings` — clean.
- `cargo fmt --all -- --check` — clean.
- `cargo test -p cmd-usage quse` (the whole quse slice) — 26 passed, **1 failed**,
  and the failure is `quse::store::tests::rows_sort_by_total_tokens_then_name`
  (`left: Some(2000), right: Some(5000)`), owned by the store lane, not this one.

The module was also type-checked and tested standalone in a scratch crate
(`cmduse-core` + `serde_json` + `tempfile`) before the siblings landed, which is
where the first two defects (stale `PATH` cache, `first_message` swallowing an
empty stderr) were found and fixed.

Live proof against the real CLI on this machine, through the module's own
`resolve`/`paid`:

```
meter: Meter { tier: "essential", tier_name: "Essential", status: "active",
  used_pct: 3.021879704948889, remaining_pct: 96.97812029505111,
  reset_at: Some(1798905600000), period_start: Some(1796215316000),
  period_end: Some(1798905600000), windows: [Window { kind: "monthly", … }] }
error: None
paid: Some(Paid { amount: 5.45, currency: "USD", period: "2026-12" })
```

## Notes for the renderer lane

- The renderer owns labelling. This module never prints a dollar figure and never
  converts a percentage into credits; `core::qwen::monthly_credits_used` is the
  place for that.
- `used_pct` is the server's number, so print it verbatim (`3.0%`, not
  `3.021879704948889` — the rounding policy is the renderer's, and the repo rule is
  one decimal, multiply-rounded).
- A window with no reading is an `Err`, so `Source::Unavailable` is the only
  path that produces no number; never substitute `0.0` at the call site.
