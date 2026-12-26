// Sidebar layout budget and the shared table/window constants its rows read.
import type { Category } from "../gating";
import type { Prefs } from "../sidebar/prefs";

/**
 * The sidebar is 42 columns wide with 2+2 padding, and our panel keeps one more
 * column clear on the right, so a rendered row must stay within this. Rows that
 * cannot fit are split across an indented continuation rather than wrapping in
 * the host's renderer, which is what made the panel look broken.
 */
export const ROW_WIDTH = 37;

/** Tier label per gating category. */
export const TIER_DISPLAY: Readonly<Record<Category, string>> = {
	opensource: "open source",
	premium: "premium",
};

/**
 * OpenCode Go plans the panel can render: the same token rates, different
 * per-model monthly limits. Which one a user is on is not discoverable even with
 * the usage endpoint in hand — it answers percentages, not a plan id, and the
 * store records no subscription — so it is a setting.
 */
export const OC_PLANS = ["go", "go-plus"] as const;
export type OcPlan = (typeof OC_PLANS)[number];

/** Plan used when the user has not set one: behaviour is unchanged for them. */
export const OC_PLAN_DEFAULT: OcPlan = "go";

/**
 * OpenDesign plans the panel can render, mirroring `core/od.json` — the
 * catalogue `oduse` ships and validates `--plan` against. Which plan an account
 * is on is not discoverable (the desktop app's store records no subscription and
 * its daemon reports a balance, not a tier), so it is a setting like the Go one.
 * Only Go publishes a 5-hour cap; the panel shows no such row for the rest.
 */
export const OD_PLANS = ["go", "plus", "pro", "max"] as const;
export type OdPlan = (typeof OD_PLANS)[number];
export const OD_PLAN_DEFAULT: OdPlan = "go";

/**
 * Qwen Cloud Token Plan tiers the panel can render, mirroring `core/qwen.json` —
 * the catalogue `quse --plan` validates against. Which tier an account holds is
 * not discoverable without the API: the CLI's own `specCode` only answers when
 * `tokenplan status` answered, so it is a setting like the Go and OpenDesign
 * ones. The plan publishes ONE window (monthly), so there is no share table:
 * the tier's whole credit quota is the denominator.
 */
export const QWEN_PLANS = ["lite", "essential", "standard", "pro"] as const;
export type QwenPlan = (typeof QWEN_PLANS)[number];
export const QWEN_PLAN_DEFAULT: QwenPlan = "essential";

export const VUSE_PLANS = ["token-pass", "token-pass-plus"] as const;
export type VusePlan = (typeof VUSE_PLANS)[number];
export const VUSE_PLAN_DEFAULT: VusePlan = "token-pass";

/** Go's documented per-model window shares of the monthly allowance. */
export const GO_WINDOW_SHARE = {
	fiveHour: 0.2,
	weekly: 0.5,
	month: 1,
} as const;

/** 5-hour window length in seconds. Mirrors cmduse_core::FIVE_HOUR_SECS. */
export const FIVE_HOUR_SECS = 5 * 3600;

/** Weekly window length in seconds. Mirrors cmduse_core::WEEKLY_SECS. */
export const WEEKLY_SECS = 7 * 86400;

/** Sidebar poll cadences offered by /cmd-settings, in ms. */
export const POLL_CHOICES = [2_000, 5_000, 10_000, 30_000, 60_000, 300_000] as const;

/** One tick per 5s is the cadence every build before /cmd-settings shipped. */
export const POLL_DEFAULT_MS = 5_000;

/**
 * Where the per-model cost row comes from. `off` is the default because that
 * figure lives inside each message's JSON: summing it scans the whole
 * `session_message` table (0.5-1.9s measured on a 1.3 GiB store) and that scan
 * on the TUI thread is what stalled keystrokes. Percent windows come from the
 * account API and cost nothing locally.
 */
export const COST_MODES = ["off", "session", "window"] as const;
export type CostMode = (typeof COST_MODES)[number];
export const COST_MODE_DEFAULT: CostMode = "off";

/** Re-scan intervals for the opt-in cost row, in ms. */
export const COST_REFRESH_CHOICES = [30_000, 60_000, 300_000] as const;
export const COST_REFRESH_DEFAULT_MS = 60_000;

/** Colour is OFF unless asked for; the OpenCode Go plan defaults to `go` (see
 * sidebar/prefs.ts). Declared last because it reads the constants above. */
export const PREF_DEFAULTS: Prefs = {
	colors: false,
	ocPlan: OC_PLAN_DEFAULT,
	// On, like the other three sections: an OpenDesign session gets its block
	// without a setting, and only an OpenDesign session ever spawns `oduse`.
	od: true,
	odPlan: OD_PLAN_DEFAULT,
	qwenPlan: QWEN_PLAN_DEFAULT,
	vusePlan: VUSE_PLAN_DEFAULT,
	pollMs: POLL_DEFAULT_MS,
	cost: COST_MODE_DEFAULT,
	costMs: COST_REFRESH_DEFAULT_MS,
};
