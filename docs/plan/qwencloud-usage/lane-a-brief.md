# Brief A — Qwen Cloud Token Plan usage/quota endpoints

Goal: find the **exact** way to read this account's Token Plan usage and remaining quota programmatically, so a future `quse`-style reader can show real meters instead of estimates.

## Hard rules — these override everything

- **NEVER send a large prompt.** No repeated words, no padding, no "let's find the context limit" experiments. If a live probe is genuinely required, the entire prompt is `say hi` and `max_tokens` is 8. That is the only permitted shape. **One probe per open question, maximum.**
- **Docs first.** Read the published documentation before touching the network. If the docs answer it, no probe at all.
- **Never print, echo, log or commit the API key.** It lives in `~/.config/qwencloud/env` as `QWEN_API_KEY` (the value is quoted — strip the quotes, or you get a malformed key). Read it inside a script, never into your output.
- No `git add`, `git commit`, `git push`, `git tag`, no publish.
- `rg`, never `grep`/`find`. `fd`, never `find`. Explicit paths only.
- Every build/test in the foreground. DO NOT WASTE TURNS: batch independent calls, chain dependent steps.

## What to read first

- `https://docs.qwencloud.com/token-plan/token-plan-usage-quota`
- `https://docs.qwencloud.com/token-plan/token-plan-faq`
- `https://docs.qwencloud.com/token-plan/overview`
- `https://docs.qwencloud.com/developer-guides/administration/rate-limits`
- `https://docs.qwencloud.com/api-reference/preparation/api-key`
- the console docs index `https://docs.qwencloud.com/api-reference/` for anything billing- or usage-shaped

`docs.qwencloud.com/llms.txt` may be an index; check for it, and prefer a full-text dump if one exists over fetching many pages.

## Questions to answer exactly

1. **Is there a usage/quota HTTP endpoint** for the Token Plan (5-hour / weekly / monthly windows, credits or tokens remaining, reset instants)? Give method, full URL, auth header, and a real response shape.
2. If the only source is the **console web UI**, name the request the console itself makes (path, method, payload, cookie vs bearer), and say which credential it needs. Do not attempt to use a browser cookie.
3. If usage is only visible in the console UI with no API, **say that plainly** — that is a valid and useful answer, and it means a reader must estimate locally from request logs.
4. **Where do per-request token counts come from** — the `usage` object in a chat completion response, and whether streaming needs `stream_options: {"include_usage": true}`.
5. **Rate limits** for the three models this account uses (`deepseek-v4.1-flash-1017`, `qwen4-max`, `glm-5.3`) — RPM/TPM and whether they are request-based or token-based.

## Deliverable

`~/dev/cmdcode-tools/docs/plan/qwencloud-usage/lane-a-report.md`:

- a table of every endpoint found: method, URL, auth, purpose, response fields;
- for each, **the doc URL that states it** — an endpoint you inferred is labelled `inferred`, never presented as documented;
- a short "what a reader would have to do" section: which of these is enough for a 5h/weekly/monthly meter, and what is missing;
- the exact probe you ran, if any (should be at most one `say hi`).

Reply with the endpoint table only, plus a one-line verdict on whether real meters are obtainable at all.