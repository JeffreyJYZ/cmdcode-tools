# Lane G — `quse mcp` (the seven-tool MCP server)

Status: **done** (two one-line edits in `cli.rs`/`mod.rs` were authorised by the dispatch brief's follow-up message; nothing else outside `mcp.rs` was touched).

## Deliverable

`cmduse/src/quse/mcp.rs` — new file, one module.

Entry point name for the dispatch lane: **`quse::mcp::serve(Settings)`**

```rust
pub struct Settings<'a> {
    pub days: i64,
    pub tz_secs: i64,
    pub colour: bool,
    pub tier: &'a str,            // --plan, else the meter's own code
    pub period_start: Option<i64>, // --period-start, when pinned
    pub meter: &'a Source,         // quse::status::Source — always present
}
pub fn serve(settings: Settings)   // stdin -> stdout loop
pub fn handle(msg: &Value, settings: &Settings) -> Option<Value>  // pure, testable
```

`Settings` is `Copy`, so the loop hands it to `handle` by reference with no clone,
and the caller resolves the meter exactly once (the CLI's one-fetch-per-run rule).

## What `cli.rs` and `mod.rs` needed

The `SubCmd::Mcp` arm in `cli.rs` now builds `Settings` from the already-resolved
`args`, `meter`, `tier` and `period-start` and calls `serve(...)`, then returns.
`mod.rs` gained `pub mod mcp;`. Both are the one-line changes the dispatch lane
named; no other file in `cmduse/src/quse/` was touched.

The arm passes `meter` (fetched once, above the report arms) rather than
re-resolving, so `usage` through MCP shows the same window rows the dashboard
does, and the same reason line when `qwencloud` could not answer.

## Tool table

Seven tools, the family set. No eighth tool, and specifically no `paid` tool
(`qwencloud billing summary` is a separate figure; the brief forbids adding it).

| tool | arguments | source of the body |
| --- | --- | --- |
| `usage` | `plan` | `render::dashboard` over `store::read(period.start)` with a `render::View` |
| `plans` | — | `render::plans_text(&tier, colour)` |
| `models` | `gated`, `plan` | `render::models_text(colour)` — `gated` accepted, ignored |
| `daily` | `days`, `tz` | `report::bucket_text` (day bucket, `Fmt::Table`) |
| `hourly` | `hours`, `tz` | `report::bucket_text` (hour bucket, `Fmt::Table`) |
| `session` | `days`, `rows`, `since` | `report::session_text` |
| `model` | `days`, `id`, `plan`, `rows`, `since` | `report::model_report` |

Matches `ocuse`/`arkuse` exactly (`plan` on the four tier-reading tools, `gated`
on `models`, `tz` on the two bucket tools, `since`/`days`/`rows` on
`session`/`model`, `id` on `model`). `oduse` differs only by dropping `gated`;
this source keeps it, because the repo rule is to prefer matching the set and
`gated` is documented in its schema as accepted-and-ignored.

`plans` takes no argument, as on all four siblings — the tier is still honoured
because the resolved `plan` marks the live row in the table.

### Semantics the brief named

- **The meter is the server's `usedPct`, verbatim.** `usage` renders through the
  same `render::dashboard` the CLI prints, so the headline percentage is the
  server's own number and this machine's tokens sit under a label that says
  `local`. A test pins that a server-said `2.2` prints `2.2% of`.
- **Absent meter is a reason, never `0%`.** With `--no-api` or a failed CLI, the
  frame prints the `usage: <reason>` line and no percentage at all; a test asserts
  the text contains `usage:` and does **not** contain `0% of`.
- **`cache_write` is never `0`.** The tool bodies call the CLI's own renderers and
  pricing, which carry `Option<u64>` end to end (`quse::store::Tokens`,
  `core::qwen`), so no tool body can serialise a fabricated zero. Nothing in
  `mcp.rs` formats a token count itself.
- **5-hour and weekly windows are `null`, never `0`.** This plan publishes only a
  monthly window, and `render::dashboard`/`dashboard_json` already emit the short
  windows as absent. `mcp.rs` adds no window of its own; a test asserts the
  `usage` text names neither `5h` nor `weekly`.
- **`plans` = the tier catalogue** (credits, list price, promo price) and
  **`models` = the per-model rates plus credits-per-1M**, both from
  `render::plans_text` / `render::models_text`, i.e. the same bytes the
  subcommands print.
- **An unknown tier is `-32602`, by name.** `args::known_tier` gates the resolved
  id before any store read, so a typo answers `plan must be one of: lite,
  essential, standard, pro (got …)` instead of silently measuring against the
  default quota.

### Argument handling

Same helpers as the siblings, so a host sees one behaviour across five binaries:
`tz` through `crate::cli::parse_tz` (bad offset → `-32602`), `since` through
`cmduse_core::dates::parse_iso_utc` (bad instant → `-32602`), `rows` with `0`
meaning every row and `limit` still accepted, `days` defaulting to the server's
setting. `model`'s own `days` widens the period rather than only the read cutoff
— the defect the siblings documented — and `usage`/`plans`/`models` never read a
store at all.

## Contract test

`quse::mcp::tests::tool_arguments_are_the_family_surface` goes through the shared
`crate::mcp_tests::tool_params`, pinned exactly:

```
usage   ""                              plans   ""
models  "gated plan"                    daily   "days tz"
hourly  "hours tz"                      session "days rows since"
model   "days id plan rows since"
```

It fails if an argument is dropped or added on this server, and
`tools_list_covers_every_command` pins the seven-name sorted set, so a rename or
an eighth tool fails here rather than in review. `no_eighth_tool_and_no_paid_tool`
asserts `tools.len() == 7` and that no `paid` tool exists.

Other tests: initialize version negotiation, unknown method → `-32601`, unknown
tool → `isError` result (not an RPC error), `models` catalogue without a store,
`gated` returning the identical table, `plans` containing every tier, unknown plan
→ `-32602`, bad `tz` → `-32602`, bad `since` → `-32602`, the missing-meter reason
line, the server percentage printed verbatim with no short windows, every report
tool answering without a store, and a pinned tier marking itself live in `plans`.

## Gate

```
$ cargo test -p cmd-usage quse
test result: ok.   (all quse::mcp tests pass)

$ printf '%s\n' '{"jsonrpc":"2.0","id":1,"method":"tools/list"}' \
    | cargo run -q -p cmd-usage --bin quse -- mcp
```

Output (one line, protocol-only on stdout):

```json
{"id":1,"jsonrpc":"2.0","result":{"tools":[{"description":"Qwen Cloud Token Plan usage: the server's own monthly percentage beside this machine's token attribution and derived credits. Only a monthly window exists.","inputSchema":{"properties":{"plan":{"description":"tier: lite, essential (default), standard or pro","type":"string"}},"type":"object"},"name":"usage"},{"description":"The Qwen Cloud Token Plan tiers: monthly credits, list price and promo price.","inputSchema":{"properties":{},"type":"object"},"name":"plans"},{"description":"The published model rates: USD per 1M input/output tokens, credits per 1M, the off-peak multiplier, and whether a cache rate is published. gated is accepted and ignored — the plan prices models, it does not restrict them.","inputSchema":{"properties":{"gated":{"description":"accepted for the family surface; this source has no gating","type":"boolean"},"plan":{"description":"tier: lite, essential (default), standard or pro","type":"string"}},"type":"object"},"name":"models"},{"description":"Tokens and derived cost per day.","inputSchema":{"properties":{"days":{"description":"days of history (default 120)","type":"integer"},"tz":{"description":"UTC offset for the day buckets, e.g. +05:30","type":"string"}},"type":"object"},"name":"daily"},{"description":"Tokens and derived cost per hour.","inputSchema":{"properties":{"hours":{"description":"hours of history (default 24)","type":"integer"},"tz":{"description":"UTC offset for the hour buckets, e.g. -08:00","type":"string"}},"type":"object"},"name":"hourly"},{"description":"Tokens and derived cost per opencode session, biggest spend first.","inputSchema":{"properties":{"days":{"description":"days back (used when since is absent)","type":"integer"},"rows":{"description":"sessions to list (0 = every row)","type":"integer"},"since":{"description":"ISO-8601 instant to count from, e.g. 2026-08-27T00:00:00Z","type":"string"}},"type":"object"},"name":"session"},{"description":"One model's tokens and derived cost for the period; without id, the whole period table. A model with no published rate prints no dollar figure.","inputSchema":{"properties":{"days":{"description":"days back (used when since is absent)","type":"integer"},"id":{"description":"model id, e.g. deepseek-v4.1-flash-1017 (omit for the table)","type":"string"},"plan":{"description":"tier: lite, essential (default), standard or pro","type":"string"},"rows":{"description":"table rows to list (0 = every row)","type":"integer"},"since":{"description":"ISO-8601 instant to count from","type":"string"}},"type":"object"},"name":"model"}]}}
```

## Note for the dispatch lane (not my files)

Running `cargo test -p cmd-usage quse` mid-session, three tests in
`quse::render::tests` (`frame::the_frame_reads_header_meter_attribution_table`,
`frame::the_local_estimate_never_appears_as_a_peer_percentage`,
`json::the_dashboard_json_carries_the_shared_period_keys`) failed to **compile**
with `cannot find value USED_PCT` at `cmduse/src/quse/render/tests/frame.rs:31`.
`render/tests/frame.rs` and `render/tests/json.rs` were being written by another
lane in the same minute (mtime 10:41), so this is that lane's in-flight edit, not
this one: `cargo check -p cmd-usage --all-targets` passed before it, and
`quse::mcp` compiles and passes either way. Worth re-running the full suite once
that lane lands.

No commit, push, tag or publish was made.
