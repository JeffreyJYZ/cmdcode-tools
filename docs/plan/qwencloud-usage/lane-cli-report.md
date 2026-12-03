# QwenCloud CLI 1.7.0 — the HTTP endpoints behind usage and billing

Source read from the installed package:

```
~/.bun/install/global/node_modules/@qwencloud/qwencloud-cli/dist/bin/qwencloud.js
```

The published artifact is **one minified line of 680 kB** (tsup bundle, `dist/bin/qwencloud.js` is the only file in `dist/`), so a line number is useless. Every citation below is therefore
`dist/bin/qwencloud.js:1 @<byte offset>` plus the enclosing symbol or string, which is exact and greppable:

```sh
bun -e 'const s=await Bun.file("dist/bin/qwencloud.js").text();console.log(s.slice(<offset>-300,<offset>+300))'
```

Four hosts are involved, defined once at `dist/bin/qwencloud.js:1 @9595`:

| constant | value | offset |
| --- | --- | --- |
| `apiEndpoint` | `https://cli.qwencloud.com` | 9595 |
| `csDataEndpoint` | `https://ap-southeast-1-cs-data.qwencloud.com` | 9635 |
| `authEndpoint` | `https://t.qwencloud.com` | 9697 |
| `tokenPlanEndpoint` | `https://token-plan.ap-southeast-1.maas.aliyuncs.com` (inference only, not used by any of the four commands) | 9831 |
| `defaults.region` | `ap-southeast-1` | 10815 |

`tokenPlanEndpoint` is the OpenAI-compatible inference base URL. Nothing in the usage/billing paths touches it.

---

## 0. Auth: what the bearer is and where it comes from

`auth login` is a **device-code flow with a PKCE challenge**, not an authorize-redirect flow and not a cookie session.

### 0a. Device code

```
endpoint   POST https://t.qwencloud.com/cli/device/code?client_id=<id>[&code_challenge=<S256>&code_challenge_method=S256]
source     dist/bin/qwencloud.js:1 @237228  (`function zp`)
auth       none
body       none (all params in the query string)
response   { Success: boolean, Data: { Token: string, VerificationUrl: string,
                                       ExpiresIn: number, Interval: number } }
notes      client_id is NOT a registered OAuth client: `Oa()` (@71388) reads
           ~/.qwencloud/device and, if absent, generates 32 random bytes as
           base64url and writes it there (mode 0600). Any stable random string works.
```

### 0b. Poll for the token

```
endpoint   POST https://t.qwencloud.com/cli/device/token?client_id=<id>&token=<device token>[&code_verifier=<verifier>]
source     dist/bin/qwencloud.js:1 @238018  (`function Wp`)
auth       none
body       none
response   { Data: { Status: "authorization_pending" | "slow_down" | "access_denied"
                    | "expired_token" | "complete",
                     Credentials: { AccessToken: string, ExpireTime: string,
                                    User: { Id, Email, AliyunId } } } }
notes      Status is lowercased and anything ≠ "complete" is returned as-is, so a
           caller must treat unknown statuses as "keep polling". Token lifetime is
           whatever ExpireTime says; the CLI never refreshes it — an expired token
           means `auth login` again (errors are classified AUTH_REQUIRED, @283800).
```

### 0c. Credential storage and the one profile check

- OAuth credentials live at `~/.qwencloud/credentials` (`function nl()` @76722), or in the macOS keychain as service `qwencloud-cli`, account `cli_credentials` (@71300-71600). `QWENCLOUD_CONFIG_DIR` relocates the directory; `QWENCLOUD_KEYRING=plaintext` forces the file.
- `GET https://cli.qwencloud.com/api/account/info.json` with `Authorization: Bearer <access_token>` (@381989) is the only "is this token alive" check; it returns `{data:{aliyunId,email}}` and is optional (failure downgrades to `server_verified:false`).

### 0d. The derived token — the part a reimplementation must not miss

The cs-data host does **not** accept the OAuth access token. It accepts a short-lived **CLI access token** minted through the normal API gateway:

```
endpoint   POST https://cli.qwencloud.com/data/v2/api.json
source     dist/bin/qwencloud.js:1 @13735 (`Wt`), body builder @11821 (`function Ft`),
           call site @93002 (`action:vt,version:$t` inside callCsDataApi)
auth       Authorization: Bearer <access_token>
body       {"product":"ModelStudioRegional","action":"GenerateCLIAccessToken",
            "version":"2026-02-10","region":"ap-southeast-1","params":{}}
response   { code:"200", data:{ cliAccessToken: string, ... } }
notes      Constants: product `ModelStudioRegional`, action `GenerateCLIAccessToken`,
           version `2026-02-10`, region `ap-southeast-1` (@8439).
           The response token must be a non-empty, whitespace-free string and must
           differ from the OAuth token, otherwise the CLI throws
           "Token issuance returned an invalid derived credential".
           It is cached at ~/.qwencloud/console.<hash> (mode 0600, @90800-91200) and
           re-minted on any cs-data 401/NotLogined, then the request is retried once.
```

---

## 1. `qwencloud subscription tokenplan status --format json`

Command handler: @488665 (`subscription tokenplan status` action) → `getTokenPlanStatus` @343989.

For the **individual** edition (`--edition all` default, so always in play) it fires four calls in parallel; any one may fail without failing the command (diagnostics array):

### 1a. Subscription state

```
endpoint   POST https://ap-southeast-1-cs-data.qwencloud.com/cli/api.json
             ?action=IntlBroadScopeAspnGateway&product=sfm_bailian
             &api=zeldaHttp.apikeyMgr./tokenplan/personal/api/v2/subscription
source     dist/bin/qwencloud.js:1 @90224 (callCsDataApi), @92185 (path/query),
           @362881 (`async individualSubscription`), api name const @8616
auth       Authorization: Bearer <cliAccessToken>  (derived, see 0d)
body       application/x-www-form-urlencoded:
             params={"Api":"zeldaHttp.apikeyMgr./tokenplan/personal/api/v2/subscription",
                     "V":"1.0",
                     "Data":{"commodityCode":"sfm_tokenplansolo_public_intl",
                             "cornerstoneParam":{"protocol":"V2","console":"ONE_CONSOLE",
                               "xsp_lang":"en-US","productCode":"p_efm",
                               "switchUserType":3,"consoleSite":"QWENCLOUD"}}}
             region=ap-southeast-1
response   outer: { code:"200", successResponse:true,
                    data:{ success:true, DataV2:{ ret:["SUCCESS::"], data:<business> } } }
           business: { code:"SUCCESS", success:true,
                       data:{ status:"VALID", instanceCode:string, specCode:string,
                              remainingDays:number, startTime:epochMs, endTime:epochMs,
                              autoRenewFlag:boolean, commodityCode:string } }
notes      - `data` absent + code SUCCESS means "not subscribed"; `data:null`/empty
             or status≠VALID means "unknown", not "free".
             - startTime/endTime are epoch **milliseconds** (validated ≤ 8.64e13).
             - specCode must be one of lite/essential/standard/pro.
             - The API name is a *field in the body*, not the URL path; the real path
               is always /cli/api.json. The cs-data client refuses any api name other
               than these five (@90900): subscription, quota-config, usage,
               listTokenPlanModels, listModelProviders.
```

### 1b. Quota caps (per tier, per window)

```
endpoint   POST https://ap-southeast-1-cs-data.qwencloud.com/cli/api.json
             ?action=IntlBroadScopeAspnGateway&product=sfm_bailian
             &api=zeldaHttp.apikeyMgr./tokenplan/personal/api/v2/quota-config
source     dist/bin/qwencloud.js:1 @290719 (`async function sy`, call site),
           parser `function Og` @283669
auth       Bearer <cliAccessToken>
body       params={"Api":"…/quota-config","V":"1.0","Data":{"cornerstoneParam":{…}}}
           region=ap-southeast-1          (Data has no business fields)
response   { data: { lite:{five_hour:number,weekly:number,monthly:number},
                     essential:{…}, standard:{…}, pro:{…} } }
           numbers are credits; a window key may be absent.
notes      Also fetched with authMode "none" by `tokenplan list` (@364xxx), i.e. the
           catalogue of credit caps is public — only the account's *usage* is private.
           In `status` this call supplies totalCredits for the *current* window:
           quota[specCode][usage.cycle] (@291500).
```

### 1c. Usage percentage — the number `usedPct` comes from

```
endpoint   POST https://ap-southeast-1-cs-data.qwencloud.com/cli/api.json
             ?action=IntlBroadScopeAspnGateway&product=sfm_bailian
             &api=zeldaHttp.apikeyMgr./tokenplan/personal/api/v2/usage
source     dist/bin/qwencloud.js:1 @290719 (call site), parser `function Dg` @284095,
           window table @284554
auth       Bearer <cliAccessToken>
body       params={"Api":"…/usage","V":"1.0","Data":{"cornerstoneParam":{…}}}
           region=ap-southeast-1
response   { data: { per1WeekPercentage: number,  per1WeekResetTime: epochMs,
                     per1MonthPercentage: number, per1MonthResetTime: epochMs } }
notes      - Percentages are **fractions in [0,1]**, validated `>1 ⇒ invalid`;
             usedPct = value × 100 (helper `Xg`, @283950).
           - Only these two windows exist here. There is no five-hour key in the
             payload and none in the parser — the CLI has no 5-hour percentage at all.
           - resetTime is epoch ms, converted to ISO.
           - If the payload has neither key the parser returns null and the command
             reports "MissingUsageWindow" rather than 0%.
```

### 1d. Renewal confirmation (individual)

```
endpoint   POST https://cli.qwencloud.com/data/v2/api.json
source     dist/bin/qwencloud.js:1 @291993
auth       Bearer <access_token>
body       {"product":"BssOpenApi","action":"QueryAvailableInstances",
            "region":"ap-southeast-1",
            "params":{"InstanceIDs":"<instanceCode>","ProductCode":"sfm",
                      "ProductType":"sfm_tokenplansolo_public_intl",
                      "PageNum":"1","PageSize":"20"}}
response   { code:"200", data:{ Data:[{ InstanceID, ProductCode, ProductType,
                                        Status:"Normal", SubStatus:"Normal",
                                        SubscriptionType:"Subscription",
                                        RenewStatus, EndTime, RenewalDuration,
                                        RenewalDurationUnit }],
                                PageNum, PageSize, TotalCount } }
notes      Product name is `BssOpenApi` here, but `BssOpenAPI-V3` elsewhere — do not
           normalise them. Params values are stringified by the route-A body builder
           (@11821). Only used to confirm auto-renew; failure is non-fatal.
```

Team edition (present in `--edition all`) fires `BssOpenAPI-V3 DescribeFrInstances` (`{Group:"tokenPlan", CommodityCode, PageNum:1, PageSize:100}`, @295636), `GetSeatSubscriptionSummary` (`{productCode}`, @294257), `GetSubscriptionSummary`, `CheckTokenPlanAutoRenewal` (`{CommodityCode}`) and `CheckInstancesRenewable`. On this account the team section returns `not_subscribed` with zero seats.

### Output shape caveat

`--format json` runs the payload through `Hk` (@442513), which for individual/team editions **deletes `fiveHourCredits` and drops any `tiers[]` entry with `windowType:"five_hour"`** (@442791). The current account returns only a `monthly` tier, so the JSON never shows a 5-hour figure even if the API later returns one.

Observed (2026-12-02): `individual.specCode:"essential"`, `tiers:[{windowType:"monthly", usedPct:2.926420293031111, remainingPct:97.07357970696889, resetAt:"2027-01-02T16:00:00.000Z"}]`, team `not_subscribed`.

---

## 2. `qwencloud subscription tokenplan list --format json`

Class `Gb` (@359663), parser/loader @364530 onwards.

### 2a. Which plans exist for this account

```
endpoint   POST https://cli.qwencloud.com/data/v2/api.json
source     dist/bin/qwencloud.js:1 @364530
auth       Bearer <access_token>
body       {"product":"BssOpenAPI-V3","action":"GetUserInstanceSummary",
            "version":"2023-09-30","region":"ap-southeast-1",
            "params":{"ProductCode":"sfm_tokenplansolo_public_intl"}}
response   { code:"200", data:{ Data:[{ InstanceID, … }] } }   (array length ⇒ status)
notes      This is the default `subscriptionStatus` source unless the v2 subscription
           call succeeds first; empty array ⇒ not_subscribed.
```

### 2b. Price per tier

```
endpoint   POST https://cli.qwencloud.com/data/publicCustom.json
             ?product=occa-payment&action=QueryOrderLight
source     dist/bin/qwencloud.js:1 @94032 (callOrchestrationApi), @355937 (getPrice)
auth       Bearer <access_token> when authenticated, else anonymous
body       application/x-www-form-urlencoded:
             product=occa-payment&action=QueryOrderLight&region=ap-southeast-1
             &params=<JSON order config, see below>
response   { code:"200", data:{ price:{ order:{ orderLines:{…}, standPrice,
             originalAmount }, articleItemResults:[…], currency, … } } }
notes      params is the per-tier order object built at @367727: commodityCode,
           specCode, chargeType:"PREPAY", orderType:"BUY", quantity:1,
           duration:"1", pricingCycle:"Month" (+ component list with subscription_type
           / region for individual, subscription_spec / quota_cycle for team).
           listPrice  = standPrice|originalAmount (Hg decimal string)
           promoPrice = price.discountedTotalPrice|discountedPrice
           Prices are decimal strings; currency must be a single 3-letter code.
```

### 2c. Inventory

```
endpoint   POST https://cli.qwencloud.com/data/publicCustom.json
             ?product=occa-payment&action=CheckInventory
source     dist/bin/qwencloud.js:1 @94032, @358132
auth       as 2b
body       same form encoding; params = the same order object
response   boolean (parser `Cb`) — true ⇒ status "purchasable", false ⇒ "unavailable"
```

### 2d. Commodity metadata (anonymous)

```
endpoint   POST https://cli.qwencloud.com/data/custom.json
             ?product=occa-payment&action=GetCommodity
source     dist/bin/qwencloud.js:1 @94032, @355458
auth       none
body       form-encoded: product=occa-payment&action=GetCommodity&region=…
           &params={"commodityCode":"sfm_tokenplansolo_public_intl","orderType":"BUY"}
response   { successResponse:true, viewModel:{id, commodityCode}, components, … }
```

### 2e. Billing cycle of the current subscription

```
endpoint   POST https://cli.qwencloud.com/data/custom.json
             ?product=occa-payment&action=QueryInstance
source     dist/bin/qwencloud.js:1 @365201, parser `Rg` @281744
auth       Bearer <access_token>
body       form-encoded; params={"instanceId":"<instanceCode>",
           "commodityCode":"sfm_tokenplansolo_public_intl","orderType":"RENEW"}
response   instanceComponents[].instanceProperty[] with code "ord_time"
           (value "N:Month" / "N:Year") or purchaseParams.orderTimeExpression
notes      This is how `monthly` / `quarterly` / `yearly` is derived. Team has no
           quarterly option.
```

`tokenplan list` also reuses 1b (`quota-config`, anonymous) for credit caps and 1c (`usage`) for the current `usedPct` when the subscription is active. Model lists (only with `--include-models`) page `api=zeldaHttp.dashscopeModel./zelda/api/v1/modelCenter/listTokenPlanModels` with `{input:{pageNo,pageSize:100,edition:"PERSONAL"|"TEAM"}}`, hard-capped at 100 pages.

Observed: individual `essential`, `listPrice "16"`, `promoPrice "10"`, `USD`, `quotaWindowType "monthly"`, `usedPct 2.928876160422222`.

---

## 3. `qwencloud billing summary --format json`

```
endpoint   POST https://cli.qwencloud.com/data/v2/api.json
source     dist/bin/qwencloud.js:1 @265399 (`async getSettleBillSummary`),
           @265829 (action literal), @258923 (`Jh="BssOpenAPI-V3"`)
auth       Authorization: Bearer <access_token>
body       {"product":"BssOpenAPI-V3","action":"ListSettleBillTotalSummary",
            "region":"ap-southeast-1",
            "params":{"StartBillingCycle":"202612","EndBillingCycle":"202612",
                      "ChargeType":""}}
response   { code:"200", data:{ Currency:"USD",
             Data:[{ BillingCycle:"202612",
                     TotalPriceSettleFee:"5.000000",   // pretax
                     TotalPriceTaxFee:"0.450000",      // tax
                     TotalPricePostTaxFee:"5.450000",  // after tax
                     Currency:"USD" }] } }
notes      - Billing cycles are `YYYYMM` with the dash stripped (`Yh` @257677);
             `--from/--to` take `YYYY-MM` and default to the current month.
           - `ChargeType` must be "" (all), "subscription" or "payg" — the CLI
             passes "" for `all` rather than omitting it.
           - No pagination: the server returns one row per cycle in the range, and
             the CLI simply sums them (BigInt decimal maths, @258500).
           - Both plan fees and PAYG appear here; a subscription-only month is a
             single row.
```

Observed: `202612 → pretax 5.000000, tax 0.450000, aftertax 5.450000, USD` — the USD 5.00 + 0.45 tax actually charged for Essential.

Related but not used by `summary`: `MaasListConsumeSummary` (@268681) and `MaasDescribeCostAnalysis` back `billing breakdown`, `DescribeUsageLimit` (@259487) backs the spend-limit display.

---

## 4. `qwencloud usage summary --format json` — and why it is wrong

```
endpoint   POST https://cli.qwencloud.com/data/v2/api.json
source     dist/bin/qwencloud.js:1 @305088 (`async fetchTokenPlan`),
           @307302 (QuerySubscriptionGray), @305232 (seat-summary path),
           @303855 (`function Ry`), @304543 (`function My`)
auth       Bearer <access_token>
body       (a) {"product":"BssOpenAPI-V3","action":"QuerySubscriptionGray",
                "region":"ap-southeast-1","params":{}}
           (b) {"product":"BssOpenAPI-V3","action":"GetSeatSubscriptionSummary",
                "region":"ap-southeast-1",
                "params":{"productCode":"sfm_tokenplanteams_dp_intl"}}
           (c) legacy fallback:
               {"product":"BssOpenAPI-V3","action":"DescribeFrInstances",
                "region":"ap-southeast-1",
                "params":{"Group":"tokenPlan",
                          "CommodityCode":"sfm_tokenplansolo_public_intl",
                          "PageNum":"1","PageSize":"10"}}
response   (a) { IsGray: boolean }
           (b) { Data:{ SubscriptionGroupList:[{ EquityList:[{ TotalValue,
                     SurplusValue, NextCycleFlushTime }], PlanName }] } }
           (c) { Data:[{ Status:"valid", TemplateName, InitCapacityBaseValue,
                         CurrCapacityBaseValue, CapacityTypeCode }],
                 PageNum, PageSize, TotalCount }
```

### Why it reports `subscribed:false` and 0 credits on an active plan

`usage summary` does **not** use the v2 Token Plan endpoints at all. It calls `Dy.fetchTokenPlan()` (@305088), a legacy helper that branches on a feature flag:

1. `checkIsGray()` (@305213, @307302) asks `QuerySubscriptionGray` whether the account is in the new rollout.
2. If **true** → `fetchTokenPlanFromSeatSummary()` (@305232): `GetSeatSubscriptionSummary` with `productCode = sfm_tokenplanteams_dp_intl`, i.e. the **team** commodity, and `Ry()` (@303855) sums `SubscriptionGroupList[].EquityList[]`. A personal plan has no seat groups, so every sum is 0 and `subscribed = groups.length > 0 && total > 0` is false.
3. If **false** → `fetchTokenPlanLegacy()`: `DescribeFrInstances` for the personal/team/addon commodity codes and `My()` (@304543), which requires `Status === "valid"` and reads `InitCapacityBaseValue` for the total.

Evidence for which branch ran on 2026-12-02 is in the returned object itself: the JSON is

```json
"token_plan": { "subscribed": false, "planName": "Token Plan",
                "totalCredits": 0, "remainingCredits": 0, "usedPct": 0 }
```

Those are exactly `Ry`'s keys with its `PlanName ?? "Token Plan"` default and no `status` key (set only when `i` is true). `My`'s shape would have carried `status: "valid"|…` and a real `TemplateName`; a thrown/empty path would have returned the bare `{subscribed:false}` from the catch. So the account takes the **gray branch**, and that branch only ever asks about the team seat pool.

Net: `usage summary` looks for a Token Plan in the team seat subscription, the plan is individual, so it concludes "not subscribed, 0 credits". The CLI's own `subscription tokenplan status` answers correctly because it uses the v2 personal endpoints (`subscription` + `usage` + `quota-config`). This is a wrong-endpoint/tenant bug, not a cache and not a parsing bug — no flag or stale state is involved.

Other pieces of the same command, for completeness:

- free tier: `BssOpenAPI-V3 DescribeFqInstance` `{templateCodes:[…], PageSize:500}` (@274102)
- coding plan: route-A `sfm_bailian / IntlBroadScopeAspnGateway` with `Api:"zeldaEasy.broadscope-bailian.codingPlan.queryCodingPlanInstanceInfoV2"` (@271732)
- pay-as-you-go: `BssOpenAPI-V3 MaasListConsumeSummary` `{Console:true, Granularity:"DAILY", ChargeTypes:["postpaid"], StartBillingDate, EndBillingDate, MaxResults:100, CurrentPage:1, SortName:"BillingDate", SortOrder:"DESC"}` (@268681)

Observed: `pay_as_you_go.total {cost:0, USD}` and every `free_tier[].quota` null — consistent with a brand-new month and no PAYG traffic.

---

## Cookie or login token?

**No cookie or browser session is needed anywhere.** Every call carries `Authorization: Bearer <token>`; the only two tokens are the device-flow `access_token` (`~/.qwencloud/credentials` or the `qwencloud-cli` keychain item) and the short-lived `cliAccessToken` derived from it via `ModelStudioRegional / GenerateCLIAccessToken`. Those two are sufficient for all four commands.

---

## Reimplementation notes (things that will break a copy)

- **Two gateways, two content types.** `https://cli.qwencloud.com/data/v2/api.json` takes **JSON** (`{product, action, version?, region, params}` with every param value stringified). `/data/custom.json` and `/data/publicCustom.json` take **form-encoded** `product=&action=&region=&params=<json>` with only `product` and `action` in the query string (@94032, @13698).
- **cs-data is a third contract**: form-encoded `params=<json>&region=` posted to `/cli/api.json?action=IntlBroadScopeAspnGateway&product=sfm_bailian&api=<api name>` (@90224-92600). The `api` "path" is data, not URL.
- **Host binding is enforced**: the cs-data client rejects a mismatched route with `CS_DATA_ENDPOINT_UNSUPPORTED` / `CS_DATA_BINDING_INVALID` unless issuer = `<apiEndpoint>/data/v2/api.json`, gateway = `<csDataEndpoint>/cli/api.json`, environment `production` (@90553). Point `apiEndpoint` elsewhere and cs-data stops working entirely.
- **Three product names coexist**: `BssOpenApi` (QueryAvailableInstances), `BssOpenAPI-V3` (everything else billing/plan), `occa-payment` (pricing/inventory orchestration), plus `sfm_bailian` (gateway-envelope calls) and `qwencloud-auth` (logout/ping).
- **Timestamps are epoch milliseconds** (`startTime`, `endTime`, `resetTime`, `per1MonthResetTime`); only ISO strings are accepted elsewhere. `parse_iso_utc`-style seconds handling will be off by 1000×.
- **Percentages are fractions 0..1** on the usage endpoint and integer-ish percentages in the seat/legacy paths; the CLI validates `>1` as invalid rather than clamping.
- **The five-hour window is invisible in the CLI**: `quota-config` publishes a `five_hour` credit cap, but there is no five-hour usage percentage endpoint, and `Hk` strips five-hour rows from JSON output. A dashboard that needs 5h must be built from `quota-config.five_hour` + a per-window usage source that does not exist in this CLI.
- **`tokenplan list` is 6-8 round trips per edition** (subscription, billing cycle, price, inventory, quota, usage, optional models paging), with a 30 s timeout and per-call diagnostics; a partial failure yields `completeness: "partial"` rather than an error.
- **Region is a constant, not discovered**: `ap-southeast-1`, sent in every route-A body and both form-encoded gateways.
- **Credentials are chmod 0600 and may be encrypted**: do not copy `~/.qwencloud/credentials` to another machine and expect it to work; re-login instead.