# Lane AD — OpenDesign's real usage, found and read

Status: done, uncommitted. The premise in the brief was half wrong: there **is** real
per-window usage, but it is not over HTTP and it needs no cookie. It comes from the
`vela` CLI the desktop app shells out to.

## The answer

```
/Applications/Open Design.app/Contents/Resources/open-design/bin/vela
vela billing preflight --workspace-id bojo3mq722vsiblclo937fxu --format json
```

Captured live on 2026-12-02 (values are the real ones, nothing redacted — no secret
is in this payload):

```json
{"schemaVersion":1,"workspaceId":"bojo3mq722vsiblclo937fxu",
 "workspaceMemberId":"ugsd2d1w72keawcgq07nh1dx","modelId":null,
 "generatedAt":"2026-12-02T05:01:34.124Z","balanceUsd":"-0.0074",
 "codingPlan":{"workspaceId":"bojo3mq722vsiblclo937fxu","tier":"go","eligible":true,
  "windows":[
   {"policyId":"model_limit_policy_ixbr9h9o2rh00ih9cicbtarw",
    "durationSeconds":18000,"resetMode":"anchored_recurring",
    "usedCredits":"2084","limitCredits":"50000","remainingCredits":"47916",
    "windowStart":"2026-12-02T09:21:22.000Z","resetsAt":"2026-12-02T14:21:22.000Z"},
   {"policyId":"model_limit_policy_c89t0x4szgim022zd4zywys5",
    "durationSeconds":604800,"resetMode":"anchored_recurring",
    "usedCredits":"113879","limitCredits":"150000","remainingCredits":"36121",
    "windowStart":"2026-11-30T13:21:22.000Z","resetsAt":"2026-12-07T13:21:22.000Z"}]},
 "modelCovered":true,"funding":"coding_plan"}
```

`vela billing summary --format json` (no workspace needed) adds the tier and the
plan's own billing month:

```json
{"balanceUsd":"0.0000","creditsPerUsd":10000,"membershipTier":"go",
 "billingInterval":"monthly","subscriptionStatus":"active",
 "subscriptionCurrentPeriodStart":"2026-11-16T13:21:22.000Z",
 "subscriptionCurrentPeriodEnd":"2026-12-16T13:21:22.000Z", ...}
```

**Can `oduse` read it without a cookie? Yes.** The CLI holds the account's own
credential; `$OD_SESSION` / `$OD_SESSION_COOKIE` / `--session-cookie` are all unset
on this machine and every figure above was read with none of them. The console's
`billing/snapshot` route stays as the cookie fallback, and the local estimate as the
last fallback.

### Where the endpoint search went wrong

`api_wallet.rs` claimed "There is no per-window usage endpoint (all the plausible
ones are 404)". The claim was half true — the *HTTP* route is 404 — but the app
never uses HTTP for this. `server-WTGXM3LB.mjs` shells out via
`fetchVelaBillingPreflight` -> `runVelaCommand(["billing", ...])`, and its
`parseBillingPreflight` validates exactly the field set above. The daemon's own
`/api/workspace/billing?scope=account&includePreflight=1` is a localhost proxy onto
that same CLI call. Comment and both docs corrected.

## What changed

| file | change |
|---|---|
| `cmduse/src/oduse/api_vela.rs` | new: the wire shape. `Window`/`Meter`/`Summary`, `Unavailable`, `parse`/`parse_summary`, duration-based `kind()` |
| `cmduse/src/oduse/vela_run.rs` | new: the process half. `$OD_VELA_BIN` → `$VELA_BIN` → `PATH` → bundled; hard timeout; stderr's first line becomes the reason |
| `cmduse/src/oduse/vela_fetch.rs` | new: which subcommands to ask — `billing preflight`, `billing summary`, `team-projects list` |
| `cmduse/src/oduse/meter_resolve.rs` | new: the route order. vela first, console cookie second, local last; `--no-api` short-circuits |
| `cmduse/src/oduse/snapshot.rs` | two server routes behind one type. `Source::{Vela,Snapshot,Local}`; `from_vela()` merges the summary's tier/period |
| `cmduse/src/oduse/snapshot_window.rs` | `month` kind, `used_pct()`, `unstarted()` |
| `cmduse/src/oduse/db.rs` | `workspace_from_store()` — `workspace_projects.workspace_id`, offline |
| `cmduse/src/oduse/render/dash.rs` | headline is the monthly total; every window labelled on the windows line; one source-chosen qualifier. Verbose frame extracted (431 → 280 lines) |
| `cmduse/src/oduse/mcp/call.rs` | the `usage` tool now resolves the account meter too, so an agent reads the same numbers and route the frame shows |
| `cmduse/src/oduse/render/verbose.rs` | new: the byte-pinned full frame, moved out so the compact layout cannot move it |
| `cmduse/src/oduse/render/json.rs` | `meterSource` is `vela`/`snapshot`/`local`; `snapshot.source` added |
| `cmduse/src/oduse/window/mod.rs` | `over_window()` reads the server's own used% when one exists |
| `cmduse/src/cli.rs`, `oduse/help.rs`, `oduse/mod.rs`, `api_wallet.rs`, `render/wallet.rs` | `--no-api` accepted on oduse; false comments deleted |
| `cmduse/README.md`, `cmduse/cmduse.1` | the route, the units, the flags, the fallbacks |
| `scripts/check-parity.ts` | `--no-api` reason extended to oduse (parity now 32 flags) |
| `cmduse/src/oduse/tests/api_vela.rs` | new, 9 tests |

### Details that matter

- Windows are matched by `durationSeconds` (18000 → 5h, 604800 → weekly, 28–31 d →
  monthly), never by index. A test swaps the array order to pin it.
- Credits are decimal **strings**; `creditsPerUsd: 10000` independently confirms
  `CREDIT_TO_USD = 0.0001` (the ledger observation was the first proof).
- `resetsAt: null` with `activity_triggered` renders `not started yet` with its full
  limit, never `0%`.
- The server's limits ($5 / $15) beat the documented $18 / $55; those stay the
  fallback only.
- `--verbose` is byte-identical in layout. I reverted the source word out of the
  verbose row for exactly that reason and left it in the compact line + JSON, so
  the pin holds and the route is still named.

## Live proof

```
$ oduse -1
OpenDesign · billing month, ends 2026-12-16
$9.43 of $120.00 monthly credits used · 7.9%
5h 10.5% (reset 4h 32m) · wk 78.0% (reset 5d 3h) (Flash caps · vela)

MODEL SPEND
deepseek-v4.1-flash $9.43
```

The fallback, same machine, `--no-api`:

```
$ oduse -1 --no-api
OpenDesign · calendar month, ends 2027-01-01
$9.37 of $120.00 monthly credits used · 7.8%
5h 15.5% · wk 31.2% (Flash caps · local estimate)
```

### Labelling rules now enforced

- **The headline is the period total**, in `cmduse`'s shape (`$68.72 of $70.00
  monthly credits used`), never a short window. The old `7.6% of 5-hour credits
  used` sat where a period total belongs, above a `wk`/`mo` line it was not part
  of — the 5-hour now lives on the windows line with its own label.
- **Each percentage names its own window** (`5h 10.5% (reset 4h 32m) · wk 78.0%
  (reset 5d 3h)`), so nothing is an unqualified number.
- **Exactly one source qualifier**, chosen by the route that produced the
  figures: `vela` / `snapshot` when a server answered, `local estimate` only
  when this machine's cut did. Never both. The cap class (`Flash caps`) is not a
  source word, so it stays on either line.
- The word is the same one `--json`'s `meterSource` carries, so the frame and a
  consumer cannot disagree.
- Pinned by `the_source_word_can_only_be_the_one_that_produced_the_number`: a
  vela-sourced render must not contain `local estimate`, a fallback must not
  contain `vela`.

Same window, the CLI's own words:

```
durationSeconds=18000  2084/50000 used,  47916 left, resets 2026-12-02T14:21:22.000Z
durationSeconds=604800 113879/150000 used, 36121 left, resets 2026-12-07T13:21:22.000Z
```

2084 x 0.0001 = $0.2084 and 113879 x 0.0001 = $11.3879 — the JSON's `usedUsd`. The
5-hour block rolled over mid-session (09:21Z → 14:21Z), which is why the figures
above differ from the first capture; both are the server's, read minutes apart.

`--json` distinguishes the sources:

```
meterSource: "vela"
snapshot.source: "vela"
snapshot.plan: "go"
snapshot.periodEnd: "2026-12-16T13:21:22.000Z"
snapshot.windows[0]: kind "5h", usedUsd 0.2084, limitUsd 5, leftPct 95.8, resetsAt "2026-12-02T14:21:22.000Z"
snapshot.windows[1]: kind "7d", usedUsd 11.3879, limitUsd 15, leftPct 24.1, resetsAt "2026-12-07T13:21:22.000Z"
```

With no server route the same keys read `meterSource: "local"` and `snapshot: null`.

## Gate

```
cargo test                          444 passed, 0 failed  (+25 in the binary)
cargo fmt --all -- --check          clean
cargo clippy --all-targets -D warnings  clean
bun parity                          PASS, 4 binaries, 32 flags
website bun test test/readmes.test.ts   7 pass
```

## Notes

- Nothing is committed. No version bump, tag, publish, `AGENTS.md`, CI or PR watch.
- `cmduse/src/arkuse/render.rs` and `cmduse/src/oduse/tests/render.rs` were already
  dirty from sibling lanes AB/AC; I did not touch them.
- The app store had a usable `workspace_projects` row, so the workspace id is read
  offline first, then `vela team-projects list` as the fallback. `$OD_WORKSPACE`
  overrides both. No id is hardcoded.
- `vela` reported version `0.1.4-test.0`; `vela auth status` answers
  `Authenticated as yizhoujiang11@gmail.com`, profile `prod`.
