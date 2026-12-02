# Lane AD — find and use OpenDesign's real 5-hour / weekly usage, not a local estimate

Repo `/Users/jyz/dev/cmdcode-tools`, module `cmduse/src/oduse/**` (plus `core/od.json` if a cap field must
change). The owner says OpenDesign publishes real usage for the 5-hour and weekly windows, and `oduse` must
read it instead of estimating.

## Where this stands

`oduse` currently prices local tokens against published caps and labels the result `local estimate`, because
`cmduse/src/oduse/api_wallet.rs` documents **"There is no per-window usage endpoint"** and only calls
`GET /api/v1/wallet/balance`. That comment is the claim to disprove — do not trust it, do not repeat it.

Probes that bounded the search so far:

- `GET /api/v1/wallet/balance` → 401 `{"error":"unauthenticated"}` — needs a console session cookie
- `/api/v1/wallet/usage`, `/api/v1/usage`, `/api/v1/wallet/limits`, `/api/v1/wallet/windows`,
  `/api/v1/plan/usage` → 404
- the app daemon (`/Applications/Open Design.app/Contents/Resources/app/prebundled/daemon/chunks/*.mjs`)
  calls only `wallet/balance`, and its payload carries `balanceUsd`, `billingState`, `planId`, `expiresAt`

So the endpoint exists under a name nobody has guessed yet, or the figure rides inside the balance payload
under a field name nobody has read. Find it.

## How to find it

1. **The balance payload is the prime suspect.** Its keys are only partially known here; read the daemon's
   parse (the validation chain mentions `balanceUsd`, `billingRevision`, `walletRevision`, `billingState`,
   `planId`, `expiresAt`) and list **every** field it accepts. Call the endpoint with the owner's cookie and
   print the full response with values redacted only where a secret would leak — a percentage is not a secret.
2. **The console page is the other suspect.** The web console must fetch the numbers it draws; read the
   bundle's fetch layer (`amr-api.open-design.ai` callers) for paths the daemon does not use, and if that
   fails ask the owner to open the console once and drive `browse` to read the network log.
3. **The app's own store** (`app.sqlite`) may already hold the server's answer rows beside the token events;
   check its tables before concluding the number must be fetched.

## What to change once found

- Read the real per-window figures when a credential exists, exactly as `ocuse` reads Go's meters: real
  percentages, real resets, `metrics` labelled as the console's.
- Keep the local estimate as the fallback, labelled, so a machine with no cookie still gets a number — but the
  two must be distinguishable in the output and in `--json` (a source field, not a sentence).
- Cap-class logic already landed (`Flash 10/30/120` vs plan caps); the server figure overrides it when
  present.
- Update the misleading module comment, `cmduse/README.md` and `cmduse/cmduse.1`.
- Tests: a server payload renders as the console's figure with its reset; a missing credential falls back to
  the estimate; the two are distinguishable in JSON; `--verbose` stays byte-identical.

## Constraints

- Own `cmduse/src/oduse/**`, `core/od.json` only if a field must move, `cmduse/README.md`, `cmduse/cmduse.1`,
  and `docs/plan/dashboard-ux/lane-ad.md`.
- Never log, print or commit the session cookie. Read it from `$OD_SESSION` / `$OD_SESSION_COOKIE` /
  `--session-cookie <path>` only, never scrape a browser.
- `rg`/`fd` with explicit paths; never `grep`/`find`/`sed`, never `-r` to `rg`, and note `rg -h` prints help,
  not filenames — use `--no-filename`.
- Gate, foreground: `cargo test`, `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`,
  `bun parity`.
- Uncommitted. No version bump, tag, publish, `AGENTS.md`, CI watch or PR watch — report and return.

Report the exact endpoint (or field), the raw response shape with values redacted, and whether `oduse` can
read it without a cookie at all.
