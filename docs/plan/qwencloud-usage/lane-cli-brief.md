# Brief — read the qwencloud CLI source, extract the usage endpoints

Repo: this is recon only, in `~/dev/cmdcode-tools/docs/plan/qwencloud-usage/`. Do not commit, push, tag or publish.

## Goal

Read the installed `qwencloud` CLI and extract the **exact HTTP endpoints** behind its usage and billing commands, so a reader can call them directly instead of shelling the CLI. This is source reading, not experimentation.

## Where it lives

`qwencloud` is a bun global install: `command -v qwencloud` gives `~/.bun/bin/qwencloud`. Resolve the real package directory (it is a symlink into `~/.bun/install/global/node_modules/@qwencloud/qwencloud-cli`), then read its source. Version is 1.7.0. Upstream is `github.com/QwenCloud/qwencloud-cli` if the published bundle is unreadable.

## Commands whose endpoints matter

1. `qwencloud subscription tokenplan status --format json` — the one that works and reports `usedPct` (~2.8%).
2. `qwencloud subscription tokenplan list --format json` — plan catalogue with `listPrice`/`promoPrice`.
3. `qwencloud billing summary --format json` — actual charge.
4. `qwencloud usage summary --format json` — **broken**, reports `token_plan.subscribed: false` and 0 credits on an active plan. Explain why from the source: a different endpoint, a different tenant, a cached flag, or a parsing bug.

## Deliverable

For each endpoint, in this shape:

```
endpoint   POST https://<host><path>
source     <file>:<line> in the installed package
auth       <how the bearer/token is obtained — which login token, any token exchange>
body       <request JSON, if any>
response   <the fields the CLI reads, and their types>
notes      <pagination, region, tenant, feature flag, anything that would break a reimplementation>
```

Plus a short "why usage summary is broken" section, and one line on whether a cookie/session is needed or the login token alone suffices.

## Rules

- **Do not send any large prompt, and do not run a meter-lag test.** No usage probes at all — the meter is already measured (2.8% of 45,000). You may run the four commands above (they are cheap CLI calls) to compare their output against what the source says.
- Never print, echo or log the API key or any bearer token. Refer to credentials by name and file path only.
- `rg`, never `grep`/`find`. `fd`, never `find`. Explicit paths only; never scan from `~`, `/` or a repo root.
- DO NOT WASTE TURNS: batch independent calls, chain dependent steps.
- Every command in the foreground. Never watch CI.

## Report

Write to `~/dev/cmdcode-tools/docs/plan/qwencloud-usage/lane-cli-report.md` and reply with the endpoint table only.