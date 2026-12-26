# Blood port design

Authority: `docs/plan/blood-port/recon-blood.md` (capability findings) and root `AGENTS.md` / `docs/plan/vuse/design.md` (CLI/JSON contracts). Target: all six readers (`cmduse`, `ocuse`, `arkuse`, `oduse`, `quse`, `vuse`) in a new `blood/` workspace inside `/Users/jyz/dev/cmdcode-tools`, alongside Rust, same CLI surface and contracts.

Blood binary is `/Users/jyz/.blood/bin/blood` (0.0.23, not on PATH). Every Blood implementation lane must load the `blood` skill first.

## Workspace layout

```text
blood/
  workspace.blood            members: ["pkg/*"]
  scripts/gen-data.ts        bun generator for data tables from repo core/*.json
  pkg/
    usage-core/              pure math, types, constants, generated provider data; no host caps
    usage-common/            I/O + shared render/MCP/report plumbing; caps Fs Net Process Env Stdio Tty Clock Random
    cmduse/                  Command Code reader package + pub fn main()
    ocuse/
    arkuse/
    oduse/
    quse/
    vuse/
```

Dev twins: one thin package per `*dev` binary (`cmdusedev`, `ocusedev`, `arkusedev`, `odusedev`, `qusedev`, `vusedev`) or a single build script invoking the same entrypoint with the dev name; decide in wave 0 after verifying Blood multi-entry works.

## Shared packages

`usage-core` (no caps):
- `types.blood`: shared `Tokens`, `Priced`, `Totals`, `Window`, `Period`, `Meter`.
- `dates.blood`: ISO UTC parse, epoch ms, `civil_from_days` equivalent, month start/previous month math, local bucket labels.
- `reports.blood`: buckets, spend sort (desc, name tiebreak), `--rows` cap semantics, shared report envelope keys.
- `plans_cmd.blood`, `plans_oc.blood`, `plans_ark.blood`, `plans_od.blood`, `plans_qwen.blood`, `plans_vuse.blood`: plan/tier/window math and provider rates, generated from repo `core/*.json` where a JSON source exists. Source JSON remains canonical; `scripts/gen-data.ts` emits checked-in `.blood` constants and tests assert them.
- `gating.blood`: model categories/min plans for Command Code plugin parity.

`usage-common`:
- `http_client.blood`: wrapper over `pkg/http` with timeout, headers, bearer auth, status/body parsing and stub-friendly seam. Only read-only GET endpoints; never a spending endpoint.
- `sqlite_reader.blood`: `pkg/bsqlite` read-only opencode.db v1/v2 (`message` + `session_message`), credential table, oduse app.sqlite if needed.
- `subprocess.blood`: run external CLIs (`vela`, `qwencloud`, `arkcli`, optional `zstd -dc` for dsh, curl fallback) with timeout and stdout/stderr/status capture; test via fake PATH scripts.
- `paths.blood` / `config.blood`: `$XDG_*` and env overrides, `~/.config/<bin>/config.json`, shared keys/default 5s, write best-effort.
- `ansi_color.blood`: colour flag, `NO_COLOR`, tty detection, plain byte-identical, shared Ink/bar helpers.
- `frame.blood`: shared Frame/WindowRow/ModelTable/RenderOptions/wrap/render matching `cmduse/src/frame/`; per-binary adapters only.
- `report_render.blood`: table/JSON/CSV/template shared helpers and `REPORT_*_KEYS` constants.
- `mcp_stdio.blood`: newline-delimited JSON-RPC 2.0 stdio loop over `pkg/jsonrpc`; seven tools per provider; shared tool-param assertion.
- `update_check.blood` / `notify.blood`: shared update notice and cap crossing logic.

Each binary package owns `args.blood`, `help.blood`, `cli.blood`, `status.blood`, `store.blood`, `window.blood`, `report/*.blood`, `render/*.blood`, `mcp.blood`, `mod.blood`; mirrors the Rust split with files kept <=200 lines.

## Decisions on recon gaps

- HTTP/TLS: use `pkg/http` directly, documented as pre-alpha unaudited; tests use `http.Client.Stub`. No curl dependency unless TLS proves unusable in the wave-0 probe.
- MCP: prefer `pkg/mcp` if it adds cleanly and supplies stdio framing; otherwise `pkg/jsonrpc` plus a small stdin/stdout line loop. Verify in wave 0 and record which was used.
- Data embedding: no include_str; generate Blood constants from `core/*.json` with `blood/scripts/gen-data.ts`; commit generated files; `usage-core` tests assert values.
- zstd dsh logs: probe `std.compress`/`pkg/zstd`; if absent, shell out to `zstd -dc` via the subprocess helper, and degrade cleanly when the binary is absent.
- Subprocess capture/timeout/status, tty/colour detection, atomic rename: verify exact APIs in wave-0 probe before building common helpers on them.
- JSON parity: use `std.json` derives first; add golden tests and, if float formatting or null/absent shape differs, implement a small custom encoder for those fields. Aim for parsed-JSON parity plus byte-exact golden tests on critical plain/CSV/statusline outputs.
- Language constraints: no dyn/associated types/String/Map.iter; use enums, Vec/for_each, `str`, explicit pub/priv; pre-alpha syntax may change, keep to 0.0.23.

## Testing and parity harness

- Per-package sibling `*_tests.blood`; temp SQLite fixtures via `TempDir`/`MemFs`; fake CLI scripts for subprocess; `http.Client.Stub` for HTTP; JSON-RPC line fixtures for MCP.
- Golden fixtures under `blood/tests/golden/`: normalized volatile fields (`generatedAt`, now-dependent reset/period) and compare structure; plain/table/CSV fixtures fixed tz/width/clock where possible.
- Cross-check against Rust binaries for the same fixtures: JSON structural equality and statusline key sets; CLI flag parity script compares both Rust and Blood --help surfaces and allows only documented source-forced differences.
- Full gate per wave: `blood check`, `blood test`, `blood lint` at `blood/` workspace root; build each binary with `blood build`.

## Waves and ownership

- Wave 0 (single lane): create workspace, `usage-core`, `usage-common` skeleton, CLI arg plumbing spike, and one provider end-to-end (`vuse` first because its contract is fresh and tests credential/HTTP/JSON/frame/statusline/MCP). Gate: `blood test` green and `vuse -1 --json` structurally matches Rust output on the same fixture.
- Wave 1 (single lane, extends wave 0): complete `vuse` and port `quse` as second template (CLI subprocess seam).
- Wave 2 (parallel lanes, disjoint provider packages): `cmduse`, `ocuse`, `arkuse`, `oduse` packages using shared core/common; each lane owns only its `pkg/<name>/**` files; shared changes requested through coordinator instead of cross-editing.
- Wave 3: dev twins, parity harness, docs (`blood/README.md`, root README section), CI optional, final gate and manual smoke on real read-only stores.

Never overwrite Rust code; Blood is additive. No commits/pushes without coordinator.

## Open items to verify in wave 0 probe

- Exact `blood pkg add` names/versions and lockfile; whether `pkg/mcp` exists for 0.0.23.
- `std.sys.Process` capture/nonzero/timeout API; `std.sys.ColorMode`/tty; `std.sys.Fs` rename; `std.compress` zstd; `std.cli` derive syntax; multi-file package imports (no import syntax; module resolution by package/file name).
- JSON float formatting (`53` vs `53.0`), enum encoding, `@std.Json(omit_empty)` behavior.
- Build output naming for six binaries and ability to run tests per package.
