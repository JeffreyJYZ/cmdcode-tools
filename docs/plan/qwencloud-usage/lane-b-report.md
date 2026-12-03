# Lane B report — what the local store can honestly say about the Qwen Cloud Token Plan

Scope: `~/.local/share/opencode/opencode.db`, provider `qwencloud-token-plan-tmp`.
No API probes beyond one `say hi` (described at the end). No commits.

## 1. Rows found

Store layout followed from `cmduse/src/ocuse/db.rs` (`session_message`, `type='assistant'`,
`data.model.providerID`, `data.tokens.*`) — no new query shape invented. The `oduse` reader
(`cmduse/src/oduse/db.rs`) was read too but it targets the Open Design app's own SQLite file, not
this store, so its SQL does not apply here; `cmduse/src/stores.rs` shows `pi`/`dsh` are separate
log formats, and neither contains a row for this provider (checked: 0 hits in `~/.pi/agent/sessions`
and 0 in `~/.dsh/sessions`).

```sql
SELECT json_extract(data,'$.model.id')      AS model,
       json_extract(data,'$.model.variant') AS variant,
       COUNT(*)                             AS turns,
       SUM(json_extract(data,'$.tokens.input'))       AS input,
       SUM(json_extract(data,'$.tokens.output'))      AS output,
       SUM(json_extract(data,'$.tokens.reasoning'))   AS reasoning,
       SUM(json_extract(data,'$.tokens.cache.read'))  AS cache_read,
       SUM(json_extract(data,'$.tokens.cache.write')) AS cache_write,
       SUM(json_extract(data,'$.cost'))               AS cost_usd
FROM session_message
WHERE type='assistant'
  AND json_extract(data,'$.model.providerID')='qwencloud-token-plan-tmp'
  AND json_extract(data,'$.tokens') IS NOT NULL
  AND time_created <= 1796220300000   -- 2026-12-02T14:05:00Z, so the numbers below are reproducible
GROUP BY model, variant;
```

| model | variant | turns | input | output | reasoning | cache_read | cache_write | cost_usd |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| deepseek-v4.1-flash-1017 | high | 83 | 948,217 | 19,317 | 17,140 | 22,552,064 | 0 | 0 |
| deepseek-v4.1-flash-1017 | default | 18 | 251,625 | 8,897 | 24,854 | 5,136,000 | 0 | 0 |
| **total** | | **101** | **1,199,842** | **28,214** | **41,994** | **27,688,064** | **0** | **0** |

Derived: prompt = input + cache_read = 28,887,906 · completion = output + reasoning = 70,208 ·
provider-convention total = 28,958,114. One further row is in flight (`tokens` null) and is
excluded, which is the same rule `read_v2` applies.

Three sessions hold rows (`ses_dc9280524…`, `ses_e55d55e6…`, `ses_ed1eb1a9…`), so a reader must not
assume one session is the whole month. **Grouping by model alone is a defect here** — the same model
appears under two variants (`high`, `default`) and merging them hides that they bill differently.

## 2. Which token fields are trustworthy

| field | present | real? |
| --- | --- | --- |
| `tokens.input` | 101/101 | yes — positive on every row |
| `tokens.output` | 101/101 | yes — positive on every row |
| `tokens.reasoning` | 101/101 | yes, but genuinely **0 on 41 of 101 rows** (non-thinking turns). Zero here means "no reasoning", not "absent". |
| `tokens.cache.read` | 101/101 | yes — real and dominant; 0 on exactly the first turn, which is the expected cold-cache miss |
| `tokens.cache.write` | 101/101 | **no — a fabricated zero.** Always 0 for this provider, and opencode maps an absent provider field to 0, so "no writes" and "provider does not report writes" are indistinguishable. Machine-wide only `opencode-go` ever records a non-zero cache write (4 rows), so this field is not populated for this endpoint at all. A reader that prints "cache writes: 0" is inventing a measurement. |
| `tokens.total` / `tokens.total_tokens` | **0/101** | absent — the key does not exist in any row |
| `providerMetadata` | **0/101** | absent — the provider's raw usage object is not retained |
| `usage` (top level) | **0/101** | absent |
| `cost` | 101/101 | present, **always 0** — opencode has no price row for this provider, so this is "unpriced", not "free" |

So the provider's own accounting is **not recoverable locally**: `usage.total_tokens` is never stored,
and neither is the raw body. Only the normalised four counters survive.

## 3. What a local reader can and cannot state

**Can state, exactly:** turns per model and per variant; fresh input, visible output, reasoning and
cache-read tokens per turn and per window; the fraction of the prompt served from cache (95.4% over
the window above); and that the provider reports no cache writes and no cost for this endpoint. These
are direct sums of stored integers, with no assumption in them.

**Cannot state without inventing something:** any credit or dollar figure. The store holds tokens
only — `cost` is 0 on every row, so there is no local money figure at all, and credits are a separate
unit the store never records. Converting tokens to credits needs a per-model credit rate, and the
docs publish only a *worked example for a different model* (`qwen3.6-plus`, Team Edition). Applying
that example's rate to this window gives 84 credits against a server reading of 998 — it explains
8.4% of the bill, so it is not the schedule for `deepseek-v4.1-flash-1017` and must not be used.
There is also **no 5-hour and no weekly window to estimate**: this plan has a single monthly window
(the weekly quota was removed 2026-09-22), and its boundary is the subscription anniversary, which
the store does not record either. A "5h pace" or "weekly left" line for this provider would be
entirely fabricated.

**On the cache rate specifically — a correction worth recording.** The brief's figure of
"cache-read bills at ~$0.169/M, ~56% of the $0.30 input rate, cache = 94.9% of spend" is
*arithmetically correct but basis-dependent*. It falls straight out of holding input and output at
list price and converting at **400 credits per list-dollar**, the rate implied by the docs'
`qwen3.6-plus` example: that gives 947.7 cache credits out of 998.4 (94.9%), i.e. $0.169/M. Converting
instead at the plan's own price (**$10 buys 45,000 credits** → 4,500 credits per dollar) puts the same
window at 949 credits total — 95% of the server figure — with cache at $0.0068/M, i.e. essentially
the published flat $0.006/M cache rate, and cache at 42.9% of spend rather than 94.9%.

Both bases are internally consistent and they differ by ~28x on the cache rate. The local store cannot
adjudicate between them, because it holds no credits and no per-model credit schedule. What can be
said without inventing anything is narrower and more useful: **cache-read dominates the token count
(95.4% of prompt tokens), the provider charges *something* for it, and the local data cannot tell you
what.** The 94.9%-of-spend and $0.169/M figures should be recorded as *derived under the 400
credits/USD assumption*, not as a measurement — a reader that prints them as fact would be off by an
order of magnitude if the plan-price basis is the right one.

Consequence for a usage reader: report **tokens consumed, per model and variant, against the
server's `usedPct`** as two independent facts. Never derive a percentage, a credit count or a dollar
amount locally. The honest unit here is tokens; the server's percentage is the only authority on
how much of the month is gone.

## 4. The one live probe

One request, `{"messages":[{"role":"user","content":"say hi"}],"max_tokens":8,"stream":false}`.
Response `usage` was:

```json
{"prompt_tokens":32,"total_tokens":40,"completion_tokens":8,
 "prompt_tokens_details":{"cached_tokens":0,"image_tokens":0,"text_tokens":32},
 "completion_tokens_details":{"text_tokens":7}}
```

Three things it settles:

- `total_tokens` = 40 = `prompt_tokens` + `completion_tokens` exactly. It is **input + output**, not
  input + output + reasoning — reasoning sits *inside* `completion_tokens` (7 text tokens of 8), which
  matches opencode's own contract (`outputTokens` inclusive of reasoning, `visibleOutputTokens` =
  output − reasoning). So the stored counters reconstruct the provider total as
  `input + cache.read + output + reasoning`, and a reader that adds reasoning a second time over-counts.
- `cached_tokens` is a **subset of** `prompt_tokens`, not an extra line. So `tokens.input` in the store
  is the non-cached remainder, and fresh input plus cache-read is the full prompt — the store's
  `input` alone understates the prompt by ~95% here.
- The response carried **no `reasoning_tokens` and no cache-write field**, which is the concrete reason
  the store's `cache.write` reads 0 and must not be reported as a measurement.