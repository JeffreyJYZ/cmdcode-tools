# Brief B — measure what this account has actually spent, from local traces

Goal: work out, **without spending quota**, what a usage reader could compute about the Qwen Cloud Token Plan from data already on this disk — and how that compares to whatever the provider reports.

## Hard rules — these override everything

- **NEVER send a large prompt.** No repeated words, no padding, no context-limit experiments. If one live probe is genuinely needed, the entire prompt is `say hi` with `max_tokens: 8`, once. Nothing bigger, ever.
- **Do not chase limits by probing.** Context and output numbers are published at `https://docs.qwencloud.com/developer-guides/getting-started/text-generation-models` — read them.
- **Never print, echo, log or commit the API key** from `~/.config/qwencloud/env`.
- No `git add`, `git commit`, `git push`, no publish.
- `rg`, never `grep`/`find`. `fd`, never `find`. Explicit paths only; never scan from `~`, `/` or a repo root.
- Every command in the foreground. DO NOT WASTE TURNS: batch independent calls, chain dependent steps.

## What exists on this machine

- **`~/.local/share/opencode/opencode.db`** — opencode's own store. `session_message` rows carry assistant `data.tokens.{input,output,reasoning,cache}` and `data.model.{id,providerID}`. Provider id for this new plan is `qwencloud-token-plan-tmp`.
- The **same DB shape** the `ocuse`/`oduse` readers already parse — read `cmduse/src/ocuse/db.rs` and `cmduse/src/oduse/store.rs` first and follow their queries rather than inventing new ones.
- `cmduse/src/stores.rs` — the shared `pi` / `dsh` session readers.

## Questions to answer

1. **How many turns** on provider `qwencloud-token-plan-tmp` exist so far, per model, and what token totals do those rows carry? (This is your calibration set — it is small, this provider was added today.)
2. **Are the token fields populated** for this provider (some gateways report `0` or omit reasoning/cache fields)? State which fields are real and which are absent — a reader that assumes `cache` exists prints a fabricated zero.
3. **Does `usage.total_tokens` appear in the provider's response body as stored**, and does it equal input + output + reasoning, or only input + output? **This decides whether a local estimate can be reconciled against the provider's own accounting at all.**
4. **What would a monthly/5h/weekly estimate require** that is not in the store — e.g. the plan's window boundaries, which the provider does not publish unless Brief A finds an endpoint.
5. Compare the pricing implication: these are a **token plan**, not per-token billing. Say clearly whether any dollar figure is meaningful here, or whether the honest unit is tokens consumed against a plan allowance.

## Deliverable

`~/dev/cmdcode-tools/docs/plan/qwencloud-usage/lane-b-report.md`:

- a table of the rows found: model, turns, input, output, reasoning, cache — with the SQL you used;
- which token fields are trustworthy for this provider and which are absent;
- a paragraph naming exactly what a local reader can and cannot state without inventing anything;
- at most one `say hi` probe, described, if you needed it.

Reply with the table and the one-line verdict on local measurability.