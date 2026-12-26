// `vuse --help`.
//
// The shared block is cmduse's, reproduced here for the parity check
// (`scripts/check-parity.ts` compares long flags across all six binaries), so
// every flag the other readers advertise appears in the same style. Extra flags
// are vuse's own and are documented where they sit.
//
// Formatting matches `OCUSE_HELP`/`ARKUSE_HELP`: usage block first, then
// `Options:`, then the config note and one paragraph on what the reader reads.
pub const VUSE_HELP: &str = "vuse — Vercel Token Pass usage (opencode.db + pi, dsh + GET ai-gateway.vercel.sh/v1/credits with the Token Pass key)

Usage: vuse [options]             Live plan dashboard (watch mode)
       vuse -1                    One-shot dashboard
       vuse daily [--days N] [--json]      Usage by day
       vuse hourly [--hours N] [--json]    Usage by hour
       vuse model [<id>] [--since ISO] [--json]  Local USD allowance by model
       vuse session [--json]               Local USD allowance by session
       vuse models                Per-model rates and USD per 1M tokens
       vuse plans                 Token Pass tiers and featured model rates/multipliers
       vuse statusline            Compact one-liner for prompts/tmux
       vuse mcp                   MCP stdio server (usage/plans/models/daily/hourly/session/model tools)
       vuse config set interval=<s> width=<n> burst_on=true burst=40

Options:
  -1, --once            Fetch once, print, exit (no watch)
  -W, --watch           Force watch mode (default; conflicts with -1)
  -p, --plain           No colors / no live redraw (for scripts, pipes)
  -i, --interval <dur>  Refresh interval (default: config or 5s). Accepts a
                        unit suffix: 30s, 5m, 1h (bare number = seconds)
  -w, --bar-width <n>   Progress bar width in chars (default: config or 20)
      --width <n>       Watch frame wrap width in columns (default: tty,
                        COLUMNS, then 100). Wraps whole words; no effect on
                        --json/--csv
  -b, --bursts <n>      Credit-burst sparkline samples (default: 40; hide when
                        idle via config burst_on=false)
      --json            Machine-readable JSON output where supported
      --csv             CSV output for daily/hourly/model/session
      --gated           models: accepted for parity; this plan restricts no model
      --dismiss-update  Ack the current update notice (hides it until a newer
                        version; same as config set dismissed_update=<ver>)
      --tz <±HH:MM>     daily/hourly: bucket by this UTC offset instead of UTC
                        (applies to local logs too)
      -l, --days <n>    daily: days back (same as --last; default 120 because the
                        store is local, max 365)
      --hours <n>       hourly: number of hours back (default 24, max 168)
      --since <ISO>     model/session: count from this instant instead of --days
      --db <path>       opencode store (default $OPENCODE_DB or
                        ~/.local/share/opencode/opencode.db); the pi and dsh
                        session logs are read beside it
      --plan <id>       Token Pass tier: token-pass (default) or token-pass-plus;
                        inferred from the server meter when omitted
      --no-api          Skip GET /v1/credits and stay on the local attribution
      --cache <dur>     store-scan cache TTL: 0 (off), 30s, 15m, 6h (default), 1d
      --no-cache        Rescan the stores on every frame (same as --cache 0)
      --window <w>      report window: month (default, the billing reset when
                        the server answers), all, or <n>d
      --period-start <date>  pin the period start (YYYY-MM-DD)
      --rows <n>        table rows to print (0 = all)
      --verbose         full dashboard: window rows, gauges, pace, figures
                        and legends (default is one line per model)
  -V, --version         Print version
  -h, --help            This help
  Respects NO_COLOR; colors auto-off when stdout is not a terminal.

Config: ~/.config/vuse/config.json
  { \"interval_secs\": 5, \"bar_width\": 20, \"burst_enabled\": true,
    \"burst_samples\": 40, \"notify_on_cap\": true, \"statusline_template\": \"…\",
    \"statusline_colors\": true, \"statusline_ascii\": false,
    \"check_updates\": true, \"dismissed_update\": null }

Vercel Token Pass has a monthly allowance that resets at the server's billing reset,
plus a fixed 5-hour window on Token Pass (20% of the monthly grant; Token Pass Plus has
no 5-hour window). The meter is read with the Token Pass-scoped key from
GET https://ai-gateway.vercel.sh/v1/credits; local tokens from opencode and the pi/dsh
logs are attribution on featured models, priced from core/vuse.json. --no-api keeps
every figure local.";
