# Lane A report — Qwen Cloud Token Plan usage/quota endpoints

Probed 2026-12-02. Sources: `docs.qwencloud.com/llms-full.txt` (15.9 MB full-text dump, searched locally), the published `@qwencloud/qwencloud-cli@1.7.0` tarball (`dist/bin/qwencloud.js`, 679 830 bytes) plus its GitHub sources at `github.com/QwenCloud/qwencloud-cli`, and one permitted `say hi` probe.

## Verdict

**Real meters are obtainable — but not with the `sk-sp-` API key.** The Token Plan quota lives behind the **console session** (OAuth login, `qwencloud auth login`), reached through the console "cs-data" gateway. The API key authenticates inference only. There is **no documented public REST endpoint** for Token Plan usage/quota.

Second important finding: the personal-plan usage endpoint returns **only two windows — `per1WeekPercentage` and `per1MonthPercentage`**. There is **no 5-hour usage percentage**. (The 5-hour window exists only for Team/Coding plans, where it comes from `per5HourUsedQuota`/`per5HourTotalQuota`.) Docs confirm the Individual weekly quota was removed on 2026-09-22.

## Endpoint table

| # | Method | URL | Auth | Purpose | Response fields | Source |
|---|---|---|---|---|---|---|
| 1 | POST | `https://cli.qwencloud.com/data/v2/api.json` | `Authorization: Bearer <console OAuth access_token>` (from `qwencloud auth login`) | Mint the derived console token (`GenerateCLIAccessToken`, product `ModelStudioRegional`, version `2026-02-10`) used for every cs-data call below | `{cliAccessToken}` | `cli` source `src/api/api-client.ts`, `src/auth/cs-data-session.ts`; **undocumented** — not in docs.qwencloud.com |
| 2 | POST | `https://ap-southeast-1-cs-data.qwencloud.com/cli/api.json?action=IntlBroadScopeAspnGateway&product=sfm_bailian&api=zeldaHttp.apikeyMgr./tokenplan/personal/api/v2/subscription` | `Bearer <cliAccessToken>` (derived, not the API key) | Individual Token Plan subscription: tier, period, remaining days, auto-renew | `{code,success,data:{instanceCode,specCode,status:"VALID",remainingDays,startTime,endTime,autoRenewFlag,commodityCode}}` | cli source `src/types/api-routes.ts`, `src/api/parsers/solo-subscription.ts`; **undocumented** |
| 3 | POST | same gateway, `api=zeldaHttp.apikeyMgr./tokenplan/personal/api/v2/quota-config` | `Bearer <cliAccessToken>`; also allowed `authMode: "none"` (public price sheet) | Per-tier **absolute credit allowance** per window | `{data:{<tier>:{five_hour,weekly,monthly}}}` — e.g. `{"pro":{"five_hour":null,"weekly":null,"monthly":200000}}` | cli source `src/api/parsers/solo-subscription.ts::parseSoloQuotaConfig`; **undocumented** |
| 4 | POST | same gateway, `api=zeldaHttp.apikeyMgr./tokenplan/personal/api/v2/usage` | `Bearer <cliAccessToken>` — **session required** | Current consumption for the active window(s) | `{data:{per1WeekPercentage, per1WeekResetTime, per1MonthPercentage, per1MonthResetTime}}`; percentages are **0..1 ratios**, reset times are **epoch ms** | cli source `src/api/parsers/solo-subscription.ts::parseSoloUsage`; **undocumented** |
| 5 | POST | same gateway, `api=zeldaHttp.dashscopeModel./zelda/api/v1/modelCenter/listTokenPlanModels` | optional (public) | Models covered by a plan edition | paginated model list | cli source `src/types/api-routes.ts`; **undocumented** |
| 6 | POST | `https://cli.qwencloud.com/data/v2/api.json` body `{product:"BssOpenAPI-V3", action:"GetSeatSubscriptionSummary", params:{productCode:"sfm_tokenplanteams_dp_intl"}}` | `Bearer <console token>` | Team Edition seats + credit totals | `{Data:{SubscriptionGroupList[], EquityList[], PlanName, …}}` | cli source; **undocumented**, Team only |
| 7 | POST | `…/data/v2/api.json` `{product:"BssOpenAPI-V3", action:"MaasListConsumeSummary", params:{Granularity:"DAILY", StartBillingDate, EndBillingDate, MaxResults:100, …}}` | `Bearer <console token>` | Daily pay-as-you-go consume lines (not Token Plan credits) | `{Data:[{BillingDate,ModelId,UsageValue,Cost,…}]}` | cli source; **undocumented** |
| 8 | POST | `…/data/v2/api.json` `{product:"BssOpenAPI-V3", action:"DescribeUsageLimit"}` | `Bearer <console token>` | Spend cap + alert threshold | `{Status,LimitAmount,Currency,AlertThreshold}` | cli source; **undocumented** |
| 9 | POST | documented CLI wrapper: `qwencloud usage summary --format json` | `qwencloud auth login` (session) | Documented, supported entry point that bundles #2–#4 into one JSON doc | `{period, free_tier[], coding_plan{windows{per_5h,weekly,monthly}}, token_plan{subscribed,planName,status,totalCredits,remainingCredits,usedPct,resetDate}, pay_as_you_go{}}` | **documented**: `docs.qwencloud.com/api-reference/preparation/cli` |
| 10 | POST | `qwencloud subscription tokenplan status --format json` | session | Validity, auto-renew, per-tier quota usage | `{individual:{status,period,remainingDays,tiers[{tier,windowType,usedPct,remainingPct,resetAt}],…}, team:{…}}` | **documented**, same CLI page |
| 11 | POST | `https://token-plan.maas.qwencloudapi.com/compatible-mode/v1/chat/completions` | `Authorization: Bearer sk-sp-…` | Inference; returns per-request `usage` | `usage{prompt_tokens,completion_tokens,total_tokens,prompt_tokens_details{cached_tokens,text_tokens,image_tokens},completion_tokens_details}` | **documented**: `/api-reference/chat/openai-chat`; verified by probe |

All cs-data requests are `POST` with `Content-Type: application/x-www-form-urlencoded`, body `params=<JSON {Api, V:"1.0", Data:{...params, cornerstoneParam:{protocol:"V2",console:"ONE_CONSOLE",xsp_lang:"en-US",productCode:"p_efm",switchUserType:3,consoleSite:"QWENCLOUD"}}}>&region=ap-southeast-1`. Responses unwrap as `{code:"200",successResponse:true,data:{success:true,DataV2:{ret:["SUCCESS::…"],data:{code:"SUCCESS",success:true,data:{…}}}}}`. Login-only; the `sk-sp-` key is rejected (`BailianGateway.Login.NotLogined`).

## Rate limits (Singapore / International scope)

| Model | RPM | TPM | Basis | Doc |
|---|---|---|---|---|
| `deepseek-v4.1-flash-1017` | 10,000 | 1,200,000 | per model, account-wide per region (request + token) | `docs.qwencloud.com/models/deepseek-v4-1-flash` (rate table; the `-1017` snapshot has no page of its own) |
| `glm-5.3` | 10,000 | 5,000,000 | same | `docs.qwencloud.com/models/glm-5-3` |
| `qwen4-max` | dynamic (auto-TPM tiers 5M / 10M / 20M) | dynamic | account-level, adjusted monthly by history | `docs.qwencloud.com/developer-guides/administration/rate-limits` + `/administration/dynamic-rate-limits` |

Token Plan itself publishes **no plan-level RPM/TPM**; the FAQ says limits are "adjusted dynamically based on overall load" and "plan rate limits cannot be increased" (`/token-plan/token-plan-faq`).

## Per-request token counts

- Non-streaming: the completion response carries `usage` (verified in the probe, shape in row 11).
- Streaming: requires `stream_options: {"include_usage": true}`; then the **last** chunk carries `usage` with an **empty `choices` array**. Documented in `/api-reference/chat/openai-chat`.
- Streaming without that flag returns no `usage` — a reader must set it.

## What a reader would have to do

- **Monthly meter: obtainable exactly.** `qwencloud usage summary --format json` → `token_plan.{totalCredits, remainingCredits, usedPct, resetDate}`, or `subscription tokenplan status --format json` → `individual.tiers[].{usedPct, remainingPct, resetAt}`.
- **Weekly meter: only as a percentage**, from `per1WeekPercentage` (parsed from the same CLI output as `individual.tiers[]` where `windowType=="weekly"`). No absolute credits for it — and the docs say the Individual weekly quota was removed 2026-09-22, so this may render empty.
- **5-hour meter: NOT obtainable for Individual.** Neither endpoint has a 5-hour percentage; `quota-config` returns `five_hour: null` for personal tiers. The 5h window exists only for Team (`per5HourUsedQuota`) and Coding Plan.
- **Missing for a `quse`-style reader:** anything authenticated by API key (there is none), a documented quota API, a 5-hour window, and any per-model spend attribution from the server — that has to be built locally from `usage` in each response.
- **Auth cost:** the only real path needs `qwencloud auth login` (interactive PKCE / device flow, keychain-stored, plus a derived `cliAccessToken` minted from it). That means the reader depends on a logged-in CLI, not on a key in `~/.config/qwencloud/env`. Given the Token Plan terms ("not for automation scripts / non-interactive batch calls"), a local estimator priced from response `usage` is the compliant option, with `qwencloud usage summary --format json` as the manual cross-check.
- **Local estimate is feasible and exact enough:** `usage.prompt_tokens_details.cached_tokens` separates cache reads, and the model pages publish idle/busy per-1M rates (DS V4.1 Flash Singapore: input 0.15/0.30, output 0.60/1.20, implicit cache 0.003/0.006 USD; idle = 22:00–08:00 UTC+8), so credits = list price × multipliers is computable.

## Probe run (one, the only one)

`POST https://token-plan.maas.qwencloudapi.com/compatible-mode/v1/chat/completions`, model `deepseek-v4.1-flash-1017`, messages `[{"role":"user","content":"say hi"}]`, `max_tokens: 8`. Key read from `~/.config/qwencloud/env` inside the script; only length and `sk-sp-` prefix were printed.

Result: HTTP 200, `finish_reason: "length"`, `usage: {prompt_tokens: 32, completion_tokens: 8, total_tokens: 40, prompt_tokens_details: {cached_tokens: 0, text_tokens: 32, image_tokens: 0}, completion_tokens_details: {text_tokens: 7}}`. Cost ~24 AFP at coef 2.5, negligible.

No probe was made against the cs-data endpoints: they need a console session this lane does not have, and the source code already states their exact request shape and response fields.
