# Recon: port the six usage-reader CLIs to Blood

Repo `/Users/jyz/dev/cmdcode-tools`, one tree, no worktree. Recon only. This report is the only file written.

## 1. Blood 0.0.23 toolchain basics

- Binary: `/Users/jyz/.blood/bin/blood` (version `0.0.23 (#d1b78d0b, store vintage #ce5d0f30)`); not on `PATH`.
- Top-level verbs: `new`, `check`, `test`, `build`, `run`, `lint`, `map`, `show`, `profile`, `bench`, `pkg`, `toolchain`.
- Flags: `--db DIR`, `--store-branch NAME`, `--json`, `--color WHEN`, `--no-color`, `--frozen`, `--self-profile`, `-V`.
- `blood new [PATH]` with `--lib` or `--workspace`.
- `blood check` typechecks and ownership; `blood test` runs tests; `blood lint` soundness/style/dead-code; `blood build ENTRY -o BIN`; `blood run ENTRY -- ARGS`.
- Tests: sibling `*_tests.blood`, `*_spec.blood`, `tests.blood`, or inline `test`. Attributes `@tag`, `@skip`, `@timeout(ms:)`, `@target(os:)`. Seeds: `(seed: u64)` runs seeds 0..7.
- Test layers: `std.r#test.TempDir`, `std.sys.MemFs`, `Clock.Test`, `Env.Test`, `Stdio.Capture`, `Random.Fixed`.
- Capabilities declared in `package.blood` (`caps`, `test_caps`) and granted to deps (`Dep { caps }`, `Grant { via, caps }`). Host capabilities: `.Fs .Net .Process .Env .Stdio .Tty .Clock .Random .Db .Scheduler`.
- Workspace: `workspace.blood` with `members: ["app", "pkg/*"]` or `pkg/**`.
- Package names: up to 128 ASCII letters/digits/`_`/`-`/`.`; each dot-part starts with letter or `_`.
- Multiple binaries: every public `fn main()` is a program (`blood run app.tools.main`). `entry` sets default.
- `blood pkg add csv`, `blood pkg add http`, etc. Then `blood pkg lock`. `.Blood` sources fetch at compiler's `vX.Y.Z` tag.
- `blood map`, `blood show` inspect symbols.
- `blood guide <topic>` has exact std signatures.

Manifest shape:

```blood
Package {
    name: "cmduse"
    entry: "cmduse.main"
    caps: [.Fs, .Net, .Process, .Env, .Stdio, .Tty, .Clock, .Random]
    test_caps: [.Fs, .Process, .Env, .Stdio, .Tty, .Clock, .Random]
    deps: [
        Dep { name: "http", caps: [.Clock, .Fs, .Net, .Process, .Random, .Scheduler] }
        Dep { name: "json", source: .Blood }
        Dep { name: "jsonrpc", source: .Blood }
        Dep { name: "bsqlite", caps: [.Clock, .Fs, .Stdio] }
        Dep { name: "csv", source: .Blood }
        Dep { name: "ansi", source: .Blood }
        Dep { name: "terminal", source: .Blood }
        Dep { name: "time", source: .Blood }
        Dep { name: "regex", source: .Blood }
        Dep { name: "cache", source: .Blood }
        Dep { name: "toml", source: .Blood }
        Dep { name: "config", source: .Blood }
    ]
}
```

Traps relevant to a port:

- No `dyn`, associated types, generic trait methods. Use enums, `<T: Trait>`, or services with layers.
- No imports; use full paths (`std`, `bind`, `cli`, `abi`).
- No implicit sharing: `Box<T>` owns one value.
- No `String`/`Substring`; use `str` or `std.bytes.Bytes`.
- No `Map.iter()`/`Vec.iter()`; use `for_each`, `Vec.map`/`filter`/`fold`.
- Closures cannot name failures.
- Integer conversions wrap; clamp before converting.
- `utf8_boundary` on bad `str` slicing.
- `std.sys.Fs` gated by capability; `MemFs` for tests.
- `blood check`/`test`/`build` exit 2 outside a project tree.
- `--frozen` needs an accepted head (`blood check` first).
- Native test prints `blood trap: <code>` and exits 1; built programs exit 101 on traps.
- 200-line cap per `.blood` file (battle-draw lesson).

## 2. Capability availability

### HTTP/HTTPS

Package `http` (early, unaudited TLS). Provides HTTP/1.1 and HTTP/2 clients/servers, TLS 1.3 over `pkg/tls`.

Client API:

```blood
http.ClientRequest.get("https://api.example.com/x")
http.Client.execute(req)?            // buffers ClientResponse up to max_response_bytes
http.Client.execute_with_redirects(req, RedirectConfig { ... })?
http.Client.execute_with_retry(req, RetryConfig { ... })?
http.Client.open(req)?               // linear OpenedResponse
```

Builders:

```blood
http.ClientRequest.get(url)
    .with_timeout(http.ClientTimeout { total_ms: 5_000 })
    .with_max_response_bytes(64 * 1024)
```

Response:

- `resp.status` (100..999; treat >599 as server error).
- `resp.headers.get(name)` -> `Option<str>`; `get_bytes` -> bytes.
- `resp.json<T>()?` decodes JSON.
- `filter_status_ok()` turns non-2xx into an error.

Timeouts:

```blood
http.ClientTimeout { connect_ms, headers_ms, idle_ms, total_ms }
```

Defaults: 10s connect, 30s headers, 60s total, 30s idle; `0` disables a phase.

Transport modes:

- `http.Client.Host`: full network/DNS/certs/task pool.
- `http.ClientFetch(http.ClientFetchConfig.default())`: single-hop HTTP/1.1, no pooling.
- `http.Client.Reactor(config)`: streaming, keep-alive pooling.
- `http.Client.Stub(.empty())` for tests, with `http.ClientStubCtrl.on_get(path, status, body)`.

Redirects: `RedirectConfig { max_redirects: 10, strip_sensitive_cross_origin: true, allow_https_downgrade: false }`. Retries: `RetryConfig` over `pkg/schedule` for 408/425/429/500/502/503/504.

TLS is pre-alpha and unaudited. For our use, all endpoints are HTTPS public APIs. Readers can shell out to external CLIs (`vela`, `qwencloud`, `arkcli`) instead of direct HTTP for several readers, reducing TLS exposure.

### JSON

Stdlib `std.json`:

```blood
@derive(std.Json)
struct Foo { a: u64, b: Option<str> }

std.json.encode<T: std.Json>(value) -> str
std.json.decode<T: std.Json>(text) -> T fails { std.json.Bad }
std.json.Cursor.new(bytes) -> Cursor
cursor.field("name") -> Cursor
cursor.as_u64() -> u64
std.json.format_pretty(str) -> str fails { std.json.Bad }
```

Field attributes:

```blood
@derive(std.Json)
struct Foo {
    @std.Json(omit_empty) maybe: Option<str>
}
```

JSON-RPC 2.0 codec in `pkg/jsonrpc` (pure, zero-unsafe, zero-FFI, transport-independent):

- Types: `jsonrpc.Id`, `jsonrpc.RpcError`, `jsonrpc.ErrorKind`, `jsonrpc.Request`, `jsonrpc.Notification`, `jsonrpc.Response`, `jsonrpc.Outcome`, `jsonrpc.Message`, `jsonrpc.Incoming`.
- Constants: `ERR_PARSE_ERROR` (-32700), `ERR_INVALID_REQUEST` (-32600), `ERR_METHOD_NOT_FOUND` (-32601), `ERR_INVALID_PARAMS` (-32602), `ERR_INTERNAL_ERROR` (-32603).
- Server: `jsonrpc.Server<H>` with `Handler` trait (`call`, `notify`), `ResultWriter`.
- Client: `jsonrpc.Client`.
- Parsing/encoding: `parse_request_view*`, `parse_incoming*`, `encode_request*`, `encode_result*`, `encode_error*`, `encode_response*`.
- Transport framing (Content-Length, newline-delimited) is caller's responsibility. MCP stdio is newline-delimited JSON-RPC, so a small framing loop around `jsonrpc` is needed.

### CSV

Package `csv`. Available in official list. Use `blood map 'csv.*' --docs` during implementation. Likely readers/writers for CSV/TSV.

### SQLite

Package `bsqlite`: pure-Blood SQLite 3 reader/writer, WAL reader, SQL scripts, typed bindings.

```blood
let db: bsqlite.Database = bsqlite.Database.open("/path/to/app.db")?
defer bsqlite.Database.close(move db)
let params: Vec<bsqlite.OwnedVal> = [bsqlite.OwnedVal.Int(42)]
let rows: bsqlite.RowSet = db.query_params("SELECT id, name FROM items WHERE id = ?", params.view_of())?
```

Capabilities: `Dep { name: "bsqlite", caps: [.Clock, .Fs, .Stdio] }`.

Read-only open and WAL frames are supported. This covers opencode.db v1/v2 schemas and credential table. Need verify exact read-only open API with `blood show bsqlite.Database`.

### Time/date

Package `time`: pure TZif reader, POSIX TZ footer, named time zones. Fixed-offset constructors:

```blood
std.time.Timestamp
time.TimeZone.utc()
time.TimeZone.fixed(offset_secs, abbrev)
time.TimeZone.offset_at(unix_secs)
time.TimeZone.date_time_at(t)
```

Stdlib also has `std.time`? Guide std says `std.time.Timestamp` maybe. For simple epoch/UTC formatting, stdlib `std.sys.Clock` and `std.time` may suffice. Need implement ISO UTC formatting and calendar month math. Blood has no direct `chrono` equivalent in stdlib? Package `time` handles time zones. For civil date arithmetic, can implement or use `time` package for offsets and implement calendar math manually.

Stdlib `std.text`, `std.bytes`, `std.num` provide parsing/formatting.

### Filesystem/config/cache

Stdlib `std.sys.Fs`:

```blood
std.sys.Fs.read_text(str) -> str fails { IoError, Malformed }
std.sys.Fs.read(str) -> Vec<u8>
std.sys.Fs.write(str, Vec<u8>)
std.sys.Fs.write_text(str, str)
std.sys.Fs.list(str) -> Vec<DirEntry>
std.sys.Fs.exists(str) -> bool
std.sys.Fs.make_dir_all(str)
```

Env:

```blood
std.sys.Env.var(str) -> Option<str>
std.os.args() -> Vec<str>   // needs std.sys.Env
```

Paths: `std.path.join`, `parent`, `normalize`, `OsPath.from_str`.

Config files: can use `pkg/config` (settings merged from `.env` and TOML) or `pkg/toml`. JSON config can be read/written with `std.json` + `std.sys.Fs`.

Cache: `pkg/cache` provides LRU/TTL caches, but for disk cache can implement simple file cache. Atomic writes not explicitly seen; can write temp then rename? `std.sys.Fs` no rename listed. Need check `std.sys.Fs` or `std.os` for rename. Could use `std.sys.Fs.write_text` directly; atomicity may be best-effort. Need inspect `blood show std.sys.Fs` during implementation.

### Subprocess

Stdlib `std.sys.Process`:

```blood
std.sys.Process.run(std.sys.command(str)) -> std.sys.Output fails { IoError, Nonzero }
std.sys.spawn_io(...)  // does not wait
```

`std.sys.command` builder likely has args/env/cwd/timeout. Need inspect `blood show std.sys.Process`, `std.sys.command`. For `vela`, `qwencloud`, `arkcli`, use subprocess with timeout and capture stdout/stderr. Blood `std.sys.Process.run` can fail on nonzero; need capture status. There may be a lower-level spawn. Need investigate during implementation. The Rust readers shell out to these CLIs and parse JSON/error envelopes.

### MCP stdio JSON-RPC

Blood's package list includes `pkg/mcp`, but it is not present in this local source tree (`/Users/jyz/dev/resources/blood`). Verify with `blood pkg add mcp` and `blood map 'mcp.*'` during implementation. `pkg/jsonrpc` is available and pure. If `pkg/mcp` provides a stdio server, use it; otherwise implement stdio framing (newline-delimited JSON-RPC) manually using `std.sys.Stdio.read_in`/`write_out` and `jsonrpc.Server`/`jsonrpc.parse_*`/`encode_*`. This is feasible but requires careful framing. Since only seven tools and simple requests, a hand-rolled loop is acceptable, but using `jsonrpc` gives validation. Need decide.

### Terminal/ANSI

Packages:

- `ansi`: terminal control sequence scanner.
- `color`: color spaces, corrections, LUTs.
- `terminal`: cell model, diff frame encoder, streaming input decoder, sync host layer. Includes `color_caps`, `sanitize`, `encode`, `scroll`, `screen`, `host`, `wake`.
- `tui`: full-screen/inline terminal apps.

For a non-interactive refresh loop, `terminal` host and diff encoder can be used, but Rust's watch frame uses ANSI cursor movement and clearing. Need inspect `terminal.encode`/`screen` API. Blood `terminal` may support diff frames. Alternatively manually emit ANSI escape sequences via `std.sys.Stdio.write_out` strings, which is simpler and exact for parity. ANSI styling can be manual. Color detection: `std.sys.ColorMode` has `.parse`, and `std.sys` likely has tty/color detection. Need inspect `std.sys` guide. Rust readers use color flag/NO_COLOR/tty detection. Blood likely has `std.sys.ColorMode` and maybe `std.sys.Stdio.is_tty`? Need check. Could use env vars `NO_COLOR`, `FORCE_COLOR`, `TERM`, and `std.sys` APIs. Need inspect during implementation.

### Testing

`blood test` supports temp dirs, MemFs, capture. Golden snapshot options? `--update` may alter sources. No explicit golden snapshot framework seen. Can implement golden tests by reading expected files from `tests/golden/` and comparing strings. `std.r#test.TempDir` for temp dirs. `std.sys.MemFs` for in-memory filesystem. `Stdio.Capture` for stdout/stderr.

### Regex/text parsing

`pkg/regex` provides full regex engine. `std.text` provides split/replace/find. Good for model-name/id checks, version parsing, ANSI width maybe. ANSI width can use `pkg/ansi` or manual.

### Hashing/random

`std.hash` has hashing (BLAKE3 etc). `std.rand` for random. `pkg/cache` for caches. Could use for cache keys/tokens if needed. The Rust readers use update checks and config; not heavy hashing.

## 3. Reference architecture lessons

### battle-draw/blood-rewrite

- Single package with many `.blood` files in one directory, no subdirectories. `package.blood` minimal: name, version, entry, deps.
- Tests are sibling `*_tests.blood` files.
- Pure Blood only; no FFI for audio.
- Headless testing via `ui.Scene`/`FakeShell`; real GUI launch forbidden.
- 200-line cap per `.blood` file, split by responsibility, never trim.
- Explicit `pub`/`priv` on top-level items; bare match variants (`is .Down`).
- Native rewrite passes applied.
- Build: `blood check`, `blood test`, `blood build main.blood --release -o battle-draw`.
- No worktree; one tree.
- `blood` binary not on PATH; prepend.
- `std` capabilities gated; `ui` requires FFI callbacks.

Lessons for CLI port:

- Keep files <=200 lines; split modules aggressively.
- Use sibling test files.
- Avoid GUI; CLI can run headless.
- Use `blood check` and `blood test` after edits.
- No `sed`/`find`/`grep`; use `read`/`sd`/`fd`/`rg`.
- Shared rules for lanes: targeted tests only; main runs full gate.

### Other Blood CLI examples

Best small CLI examples found via `rg`:

- `/Users/jyz/dev/resources/blood/skills/blood/examples/cli/main.blood` (verify with fd before using)
- `/Users/jyz/dev/resources/blood/apps/blood-loc/main.blood`
- `/Users/jyz/dev/resources/blood/apps/bfzf/main.blood`
- `/Users/jyz/dev/resources/blood/apps/bmd/main.blood`
- `/Users/jyz/dev/resources/blood/apps/blood-sd/main.blood`
- `/Users/jyz/dev/resources/blood/apps/bbat/cli.blood`
- `/Users/jyz/dev/resources/blood/apps/bcsv/main.blood`
- `/Users/jyz/dev/resources/blood/apps/bdu/main.blood`
- `/Users/jyz/dev/resources/blood/apps/bpm/main.blood`
- `/Users/jyz/dev/resources/blood/apps/bterm/args.blood`, `main.blood`
- `/Users/jyz/dev/resources/blood/tools/bsqlite-trust/dst_pkg/main.blood`
- `/Users/jyz/dev/resources/blood/tools/binsec/src/main.blood`
- `/Users/jyz/dev/resources/blood/tools/wycheproof/src/main.blood`
- `/Users/jyz/dev/resources/blood/tools/ctgrind/harness/main.blood`
- `/Users/jyz/dev/resources/blood/tools/bconform/src/main.blood`
- `/Users/jyz/dev/resources/blood/bench/jsonbench/main.blood`
- `/Users/jyz/dev/resources/blood/bench/ingress/main.blood`

Best small CLI examples for arg parsing/stdout/stderr:

- `apps/blood-loc/main.blood` (simple file tool)
- `apps/bcsv/main.blood` (CSV I/O)
- `apps/bpm/main.blood` (likely process manager)
- `apps/bterm/args.blood` + `main.blood` (terminal args)
- `std/cli/parse.blood`, `std/cli/lib.blood` (canonical parser)
- `apps/bdiff/options.blood` (options parsing)

`std.cli` derive is the canonical way to parse args; no hand-rolled `process.argv`.

## 4. Port contract inventory

### Shared surfaces across all six readers

Every binary must have these surfaces (from AGENTS.md and recon-quse):

- CLI parser: same family flags (`-1/--once`, `--json`, `--csv`, `--plain`, `--tz`, `--days`, `--hours`, `--since`, `--rows`, `--width`, `--interval`, `--bar-width`, `--bursts`, `--verbose`, `--dismiss-update`, `config set`, `mcp`, `statusline`, `notify`, `daily`, `hourly`, `model [<id>]`, `session`, `plans`, `models`).
- Watch loop: 5s default refresh, frame redraw with cursor movement, `--interval`, `--once`.
- Dashboard: plain/colour/markdown/JSON, `Frame` shape (`title`, `windows`, `summary`, `table`, `footnotes`, `error`).
- Statusline JSON: shared keys `fiveHourSpent/fiveHourCap`, `weeklySpent/weeklyCap`, `monthSpent/monthCap` plus aliases; `source`, `plan`, `period`, `periodEnd`, `localTurns`, `model`, etc.
- Plans/models catalogues: `plans --json` and `models --json`.
- Reports: `daily`, `hourly`, `model`, `session` with envelopes `{scope, source, total, days|hours}`, `{scope, source, since, sinceMs, models}`, `{scope, source, sessions, projects}`.
- CSV headers per report.
- MCP stdio server with seven tools: `usage`, `plans`, `models`, `daily`, `hourly`, `session`, `model`, with shared argument sets.
- Config: `~/.config/<name>/config.json`, default interval via `config default_for`.
- Update check: `update_check::check_sync`, `--dismiss-update`.
- Notify: cap crossing via `notify::cap`.
- Color: NO_COLOR/tty detection, `--plain` byte-identical.
- `--rows`: `0` = all; table-only trimming with `... N more`; JSON/CSV carry all.
- `--json` leaves watch loop.
- Source word carried per row.

Provider-specific differences:

| Reader | Source word | Data source | Unit | Windows | Provider filter | Special flags |
|---|---|---|---|---|---|---|
| cmduse | command-code | Command Code account API + local pi/dsh/opencode stores | USD credits | 5h/weekly/monthly | command-code* | `--local` |
| ocuse | opencode | opencode.db + pi/dsh | USD | 5h/weekly/monthly | opencode-go/opencode | `--plan go|go-plus`, `--db`, `--no-api`, `--window`, `--period-start`, `--infer-anniversary` |
| arkuse | agent-plan | arkcli usage plan + local stores | AFP (¥0.002/AFP) | 5h/daily/weekly/monthly | agent-plan | `--plan` tier, `--profile`, `--no-api` |
| oduse | open-design | vela billing preflight + local app.sqlite + wallet daemon | credits | 5h/weekly (server windows) | open-design | `--workspace`, `--no-wallet`, `--db` |
| quse | qwencloud | qwencloud CLI + local stores | credits | monthly only | qwencloud-token-plan-tmp | `--plan` tiers, `--db`, `--no-api`, `--window`, `--period-start`, `--gated` no-op, `--cache`/`--no-cache` no-op |
| vuse | vercel-token-pass | Vercel `/v1/credits` + local stores | USD allowance | monthly + optional 5h window | vercel featured | `--plan token-pass|token-pass-plus`, `--db`, `--no-api`, `--window`, `--period-start`, `--gated` no-op, `--cache`/`--no-cache` |

### Pinned contracts and tests

Rust side has:

- `cmduse/tests/cli_tests.rs`, `mcp_tests.rs`, `render_tests.rs`, `main_tests.rs`, `config_tests.rs`.
- `mcp_tests::tool_params` shared assertion for tool argument sets.
- `report_render::REPORT_*_KEYS` shared envelope constants.
- `frame_parity.rs` shared frame shape.
- Per-binary render tests (`quse/render/tests/*`).
- `scripts/check-parity.ts` compares long flags across binaries.
- Core tests parse JSON and assert static fields (`core/tests/qwen.rs`, etc.).

Blood port needs equivalent test layers:

- Unit tests for args, window, status, store, report bucket/model/session.
- JSON envelope key tests.
- MCP tool param tests.
- Frame parity tests.
- Golden output tests for plain/colour/JSON/CSV.
- Flag parity check (could be a Blood test or external script).

## 5. Architecture proposal for `blood/`

### Layout

Create `/Users/jyz/dev/cmdcode-tools/blood/` as a workspace:

```text
blood/
  workspace.blood
  pkg/
    blood-core/
      package.blood
      core.blood
      *_tests.blood
    blood-common/
      package.blood
      http_client.blood
      sqlite_reader.blood
      subprocess.blood
      config.blood
      paths.blood
      cache.blood
      frame.blood
      mcp_stdio.blood
      report_render.blood
      ansi_color.blood
      *_tests.blood
    cmduse/
      package.blood
      main.blood
      ...
    ocuse/
    arkuse/
    oduse/
    quse/
    vuse/
```

Workspace:

```blood
Workspace {
    members: ["pkg/*"]
}
```

Binaries: each package has `pub fn main()` and dev twin. Dev twins can be separate `*dev` packages depending on main package, matching Rust `*dev` binaries.

Shared library packages:

- `blood-core`: pure data + math. No host caps. Contains plan tables, rates, window math, date civil conversion, bucketing, totals. Data can be Blood structs/constants rather than JSON. Tests parse/compare if JSON data files are used.
- `blood-common`: I/O and shared app logic. Caps: Fs, Net, Process, Env, Stdio, Tty, Clock, Random. Contains HTTP client wrappers, SQLite reader, subprocess runner, config/paths/cache, frame renderer, ANSI/color, report helpers, MCP stdio loop, update check, notify.

Per-binary packages depend on `blood-core` and `blood-common`, plus needed packages (http, bsqlite, csv, time, ansi, terminal, regex, cache, toml, config, jsonrpc). Each binary package has modules mirroring Rust: `args`, `cli`, `help`, `status`, `store`/`db`, `window`, `report/*`, `render/*`, `mcp`, `mod`.

### Module decomposition

Map Rust modules to Blood files (<=200 lines each):

- `core` (Rust `core/`):
  - `core.blood`: shared types (`Tokens`, `Totals`, `Priced`, `PlanTier`, `ModelRate`, `Meter`, `Window`, `Period`).
  - `plans_cmd.blood`, `plans_oc.blood`, `plans_ark.blood`, `plans_od.blood`, `plans_qwen.blood`, `plans_vuse.blood`.
  - `dates.blood`: ISO parse, civil_from_days, iso_instant, now_secs, month math.
  - `reports.blood`: bucketing, totals, by_spend sort.
  - `gating.blood`: model categories/min plans.
- `common`:
  - `http_client.blood`: wrapper over `pkg/http` with timeouts, headers, bearer auth, status/body.
  - `sqlite_reader.blood`: opencode.db v1/v2, credential table.
  - `subprocess.blood`: run vela/qwencloud/arkcli with timeout, capture stdout/stderr/status.
  - `paths.blood`: config/data/cache paths, env overrides.
  - `config.blood`: read/write JSON config.
  - `cache.blood`: disk cache TTL.
  - `ansi_color.blood`: color mode, NO_COLOR, tty.
  - `frame.blood`: Frame types + renderer.
  - `report_render.blood`: shared envelope keys, JSON/CSV/table rendering.
  - `mcp_stdio.blood`: JSON-RPC loop over `pkg/jsonrpc` or manual.
  - `update_check.blood`, `notify.blood`.
- Per binary:
  - `args.blood`: CLI args struct with `@derive(cli.Command)`.
  - `cli.blood`: dispatch, help, config identity.
  - `help.blood`: help text.
  - `status.blood`: meter resolution.
  - `store.blood`: local store reading + pricing.
  - `window.blood`: period resolution.
  - `report/*.blood`: turn, bucket, model, session, totals.
  - `render/*.blood`: dash, status, catalog, json, tests.
  - `mcp.blood`: tool handlers.
  - `mod.blood`: `pub fn run()`.

### JSON/CSV/statusline byte compatibility

- Use `std.json.encode` with `@derive(std.Json)` structs. Field names must match Rust exactly (camelCase).
- Numbers: Rust uses `f64` for money/credits/AFP; Blood `f64` matches. Percent multiply-round to one decimal as Rust: `(x * 10.0).round() / 10.0`, then encode. Need ensure Rust's formatting of `53` vs `53.0`: if server supplies integer percent, Rust prints verbatim `53` (JSON number). Blood `f64` encoding may print `53` or `53.0` depending on serializer. Need test and possibly custom number formatting. This is a risk.
- Key order: JSON object key order generally not semantically significant, but tests may compare parsed JSON or exact bytes. Rust serde_json preserves struct field order. Blood `std.json.encode` likely preserves struct field declaration order. Declare fields in same order.
- `null` vs absent: use `Option<T>` and `@std.Json(omit_empty)` only where Rust omits. Rust uses `Option` with serde `skip_serializing_if` maybe. Need match. For fields that must be null, don't omit.
- String vs number: keep Rust types (ms as numbers, counts as numbers).
- CSV: exact headers and row formatting. Implement manually to match.
- Statusline keys: exact shared set; extras declared.

### Test strategy and parity harness

- Per-module unit tests in sibling `*_tests.blood`.
- Golden fixtures: store `tests/golden/*.json` and compare serialized output after normalization of volatile fields (timestamps, generatedAt). Or use `--now` injection if possible; Rust readers use current time. Parity harness should run both binaries with fixed normalization. Or run with a fixed fake clock? Rust uses system clock. Parity harness can compare structural JSON after replacing volatile fields.
- Real read-only store tests: use temp copies of `opencode.db` (read-only), env overrides (`OPENCODE_DB`, `OD_DB`, etc.), and CLI subprocess fixtures. Blood tests can set env via `std.sys.Env.Test`.
- MCP tests: feed JSON-RPC lines to stdin and assert stdout lines.
- Flag parity: external script or Blood test invoking `--help` and comparing flag sets (allowing documented differences).
- Build/test commands: `blood check pkg/<name>/`, `blood test pkg/<name>/`, `blood lint pkg/<name>/`, `blood build pkg/<name>/main.blood -o /tmp/<name>`.

### Phased plan

Wave 0: toolchain probe and skeleton (1-2 days)
- Create `blood/` workspace, `blood-core`, `blood-common`, one binary package (e.g. `quse` or `cmduse`) as template.
- Implement core types, date math, totals.
- Implement CLI parser with `std.cli`.
- Implement frame renderer minimal.
- Risk: std/cli and Blood capabilities.

Wave 1: common I/O and report engine (2-3 days)
- HTTP client wrapper, SQLite reader, subprocess runner, config/paths/cache, ANSI/color, report bucket/model/session, CSV/JSON rendering.
- MCP stdio loop.
- Tests for each.

Wave 2: port simplest reader (quse) end-to-end (2-3 days)
- Use quse as template (newest sibling, one window, simpler meter).
- Implement args, status, store, window, report, render, mcp.
- Golden tests and parity against Rust `quse`.

Wave 3: port remaining readers in parallel (disjoint packages) (3-5 days each)
- cmduse, ocuse, arkuse, oduse, vuse.
- Each package independent; shared common already done.
- arkuse needs arkcli subprocess; oduse needs vela; quse/vuse need their CLIs.

Wave 4: update check, notify, config, dev twins (1-2 days).

Wave 5: parity harness and golden fixtures, CI integration (2 days).

Total rough: 2-3 weeks for one person; can parallelize readers.

Risks/effort:
- HTTP TLS pre-alpha: use external CLIs where possible; for direct HTTPS (Vercel, Qwen? quse uses CLI, vuse direct HTTPS), accept unaudited TLS or shell out to `curl`. Better to use subprocess to `curl` for HTTPS to avoid TLS risk, but adds dependency. Could use `http` package with warning.
- SQLite API details need verification (`blood show bsqlite.Database`).
- Subprocess capture/status/timeout API needs verification (`blood show std.sys.Process`, `std.sys.command`).
- Color/tty detection needs verification.
- Atomic file writes/rename need verification.
- JSON number formatting and key order need tests.
- No `include_str` equivalent? Need check; data can be Blood constants or use `std.sys.Fs.read_text` at runtime. For hermetic tests, embed data as Blood literals or load from package-relative path. Blood may have `@embed`? Need investigate. Could store data as Blood source constants generated manually or via repo script. Since data changes rarely, hand-maintain structs/constants in Blood. Or load JSON at runtime from a path relative to executable; less hermetic. Recommend embed as Blood constants in `blood-core` and keep JSON in repo for Rust; parity tests compare.
- Time/calendar math: implement civil_from_days equivalent in Blood.
- MCP: implement stdio framing manually.
- 200-line file cap: split aggressively.
- No worktrees per Blood project rules? battle-draw uses one tree; okay.

## 6. Gaps/risks needing user decision

1. TLS risk: `pkg/tls` is pre-alpha unaudited. Options:
   - Use `pkg/http` directly for Vercel `/v1/credits` and any direct HTTPS.
   - Shell out to `curl` for HTTPS, reducing Blood TLS usage but adding external dependency and parsing complexity.
   - Defer direct HTTPS readers (vuse) until TLS matures.
   Recommendation: use `pkg/http` for simplicity; document unaudited TLS; allow `curl` fallback behind `VUSE_HTTP_BACKEND=curl`.

2. Missing `mcp` package: guide lists it but not present in this Blood tree. Use `pkg/jsonrpc` + manual stdio framing. Decision: accept manual framing or wait for mcp package.

3. Data embedding: no compile-time `include_str!` known. Need verify `blood show` for file embedding. If absent, maintain data as Blood constants and generate them with a repo script (not part of Blood build). Decision: allow generated `.blood` data files in `blood-core`, regenerated by a bun script in CI.

4. Subprocess API: need verify timeout/capture. If `std.sys.Process.run` fails on nonzero and doesn't capture stderr, may need `spawn_io` and manual wait. Decision: prototype early.

5. Color/tty detection: need verify `std.sys` APIs. If missing, use env-based heuristic (`NO_COLOR`, `FORCE_COLOR`, `TERM`, `isatty` via libc? Blood has no libc in host maybe). Could use `std.sys.ColorMode` only.

6. Atomic writes: if no rename, config writes are non-atomic. Acceptable for CLI config; document.

7. Exact float formatting: need test. If Blood's `std.json.encode` formats `53.0` differently, implement custom JSON serializer for numeric fields or post-process. Decision: prototype and add golden tests.

8. Binary naming/dev twins: Blood supports multiple `main`s; decide whether dev twins are separate packages or entries. Recommendation: separate `*dev` packages depending on main package, matching Rust `*dev` binaries.

9. Parity scope: byte-identical plain output and JSON key order may be too strict; recommend parsed-JSON parity plus normalized plain output, with a small set of byte-exact golden tests for critical surfaces.

10. Scope: porting all six readers is large. Recommend starting with `quse` (newest, simplest meter) as template, then `vuse`, then `cmduse`/`ocuse`/`arkuse`/`oduse`.

## Capability table summary

| Capability | Blood package/API | Status |
|---|---|---|
| HTTP/HTTPS client | `pkg/http` (`http.Client`, `ClientRequest`, `ClientTimeout`, `ClientFetch`, `Client.Reactor`, redirects, retries) | available; TLS pre-alpha |
| JSON encode/decode | `std.json` (`@derive(std.Json)`, `encode`, `decode`, `Cursor`) | available |
| MCP server | `pkg/mcp` (listed in Blood package guide; not in local source tree) | available per guide; verify during implementation |
| JSON-RPC 2.0 | `pkg/jsonrpc` (`Server`, `Client`, `Handler`, `ResultWriter`, parse/encode) | available; transport framing manual if mcp package absent |
| CSV | `pkg/csv` | available (API not inspected) |
| SQLite read-only | `pkg/bsqlite` (`Database.open`, `query_params`, WAL) | available (exact read-only flag to verify) |
| Time/timezones | `pkg/time` (`TimeZone`, fixed offsets, TZif) + std time | available |
| Filesystem | `std.sys.Fs` | available |
| Env/args | `std.sys.Env`, `std.os.args` | available |
| Subprocess | `std.sys.Process.run`, `spawn_io`, `std.sys.command` | available (timeout/capture to verify) |
| ANSI/terminal | `pkg/ansi`, `pkg/terminal`, `pkg/color`, `pkg/tui` | available |
| Config/TOML | `pkg/config`, `pkg/toml` | available |
| Cache | `pkg/cache` | available (in-memory); disk cache manual |
| Regex | `pkg/regex` | available |
| Hashing/random | `std.hash`, `std.rand` | available |
| Testing | `blood test`, TempDir, MemFs, capture, seeds | available |
| CLI parsing | `std.cli` (`@derive(cli.Command)`) | available |

## Recommended first implementation spike

1. Create `blood/` workspace with `blood-core` and `blood-common`.
2. Implement `blood-core` types for Qwen (`Tokens`, `Totals`, `Priced`, `Tier`, `ModelRate`, `Meter`, `Window`, `Period`) as Blood constants.
3. Implement `quse` package with `std.cli` args and `pub fn main()`.
4. Implement direct HTTPS via `pkg/http` for Qwen? Actually quse uses `qwencloud` CLI; implement subprocess runner and parse JSON.
5. Implement local store reader via `pkg/bsqlite` + pi/dsh? pi/dsh are JSONL/zstd; need zstd? Rust reads zstd for dsh. Blood may not have zstd package. Check `pkg` list: no zstd listed. Could skip dsh or implement zstd via external `zstd` CLI. This is a gap. Need user decision: use external `zstd` CLI or omit dsh in Blood port. Recommend external `zstd -dc` subprocess for `.zstd` files.
6. Implement report bucket/model/session and JSON/CSV rendering.
7. Implement frame and statusline.
8. Implement MCP stdio loop.
9. Run `blood check/test`, compare to Rust `quse -1 --json`.

This spike validates the whole stack before porting the other five.