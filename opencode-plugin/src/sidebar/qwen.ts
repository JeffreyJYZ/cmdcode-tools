// Qwen Cloud Token Plan half of the panel.
//
// `quse -1 --json` is the only source. Two figures answer different questions:
// `meter.usedPct` is the **server's** percentage of the plan's monthly quota,
// and `usdUpperBound` is what this machine's turns would cost at list price with
// cache reads billed at the input rate — an upper bound, never a peer of the
// server's number. The rows keep that split.
//
// The plan has exactly ONE window: the monthly quota, anchored on the
// subscription anniversary. The weekly quota was removed 2026-09-22 and there
// never was a 5-hour block, so no 5-hour or Weekly row is ever drawn — a row
// there would read as a meter the account does not have, and `0%` would claim a
// measurement for a window that does not exist.
//
// Windows go through the shared `windowRows`, so tone, `LIMIT EXCEEDED`,
// `cap in …`, `elapsed` and `resets` behave exactly as in the other families.
import { ROW_WIDTH } from "../constants/sidebar";
import {
	actionableAccountError,
	clip,
	count,
	money,
	type SidebarRow,
	separator,
	valueWidth,
	windowRows,
} from "./rows";

/** One model's share of this machine's period (`quse`'s `models[]`). */
export interface QwenModel {
	id: string;
	/** Credits at list price, when the model has published rates. */
	credits?: number;
	/** Dollars at list price on the same basis: an estimate, never the meter. */
	usd?: number;
	turns: number;
	tokens: number;
}

/** The server's meter (`individual.tiers[0]`), verbatim. */
export interface QwenMeter {
	usedPct: number;
	remainingPct?: number;
	status: string;
	/** Reset instant, epoch ms — the subscription anniversary, the server's own. */
	resetAt?: number;
	tier?: string;
	tierName?: string;
}

export interface QwenUsage {
	/** Tier id the plan was measured against (`essential`, `pro`, …). */
	plan: string;
	planName?: string;
	periodStart?: number;
	periodEndAt?: number;
	/**
	 * The plan's own quota and the credits the server's percentage implies.
	 * `total` is absent when no tier is known — never a guessed quota.
	 */
	credits: { used?: number; total?: number };
	/** The server's percentage read as usage value. `source` names its basis. */
	usd?: { used?: number; cap?: number; source?: string };
	/** What the subscription costs, a different dollar from either figure above. */
	planCost?: { listUsd?: number; promoUsd?: number };
	meter?: QwenMeter;
	/** Why the meter is absent, when `quse` could name it. */
	meterError?: string;
	/** This machine's attribution: counts only, never a dollar figure. */
	summary: { turns: number; tokens: number };
	/** The locally priced dollar figure, labelled an upper bound. */
	usdUpperBound?: { used?: number; label?: string; conservative?: boolean };
	/** Keyed by model id, the same id the session records. */
	models: Map<string, QwenModel>;
}

function num(value: unknown): number | undefined {
	return typeof value === "number" && Number.isFinite(value) ? value : undefined;
}

function obj(value: unknown): Record<string, unknown> {
	return (value && typeof value === "object" ? value : {}) as Record<string, unknown>;
}

/** Parse `quse -1 --json`. Anything malformed reads as "no usage", never as a
 *  fabricated zero-credit plan. */
export function parseQwenJson(text: string): QwenUsage {
	let body: Record<string, unknown>;
	try {
		body = JSON.parse(text) as Record<string, unknown>;
	} catch {
		body = {};
	}
	const credits = obj(body.credits);
	const usd = obj(body.usd);
	const planCost = obj(body.planCost);
	const summary = obj(body.summary);
	const upper = obj(body.usdUpperBound);
	const meter = body.meter ? obj(body.meter) : undefined;
	const models = new Map<string, QwenModel>();
	// `models` is an ARRAY here (unlike arkuse's object map): quse prints the
	// store's own rows, so the id is a field rather than the key.
	for (const raw of (Array.isArray(body.models) ? body.models : []) as Array<
		Record<string, unknown>
	>) {
		if (typeof raw.id !== "string") continue;
		models.set(raw.id, {
			id: raw.id,
			credits: num(raw.credits ?? raw.creditsUpperBound),
			usd: num(raw.usd ?? raw.usdUpperBound),
			turns: num(raw.turns) ?? 0,
			tokens: num(raw.tokens) ?? 0,
		});
	}
	return {
		plan: typeof body.plan === "string" ? body.plan : "essential",
		planName: typeof body.planName === "string" ? body.planName : undefined,
		periodStart: num(body.periodStartAt) ?? num(body.periodStart),
		periodEndAt: num(body.periodEndAt),
		credits: { used: num(credits.used), total: num(credits.total) },
		usd:
			typeof usd.used === "number" || typeof usd.cap === "number"
				? {
						used: num(usd.used),
						cap: num(usd.cap),
						source: typeof usd.source === "string" ? usd.source : undefined,
					}
				: undefined,
		planCost:
			typeof planCost.listUsd === "number" || typeof planCost.promoUsd === "number"
				? { listUsd: num(planCost.listUsd), promoUsd: num(planCost.promoUsd) }
				: undefined,
		meter: meter
			? {
					usedPct: num(meter.usedPct) ?? 0,
					remainingPct: num(meter.remainingPct),
					status: typeof meter.status === "string" ? meter.status : "active",
					resetAt: num(meter.resetAt),
					tier: typeof meter.tier === "string" ? meter.tier : undefined,
					tierName: typeof meter.tierName === "string" ? meter.tierName : undefined,
				}
			: undefined,
		meterError:
			typeof body.meterError === "string" && body.meterError ? body.meterError : undefined,
		summary: { turns: num(summary.turns) ?? 0, tokens: num(summary.tokens) ?? 0 },
		usdUpperBound:
			typeof upper.used === "number"
				? {
						used: upper.used,
						label: typeof upper.label === "string" ? upper.label : undefined,
						conservative: upper.conservative === true,
					}
				: undefined,
		models,
	};
}

/** Thousands-grouped credits: `1,496`, `45,000`. A count, so no decimals. */
function credits(value: number): string {
	return String(Math.round(value)).replace(/\B(?=(\d{3})+(?!\d))/g, ",");
}

/** Compact credits where a label leaves ~28 columns: `45K`, `1.5K`, `200K`. */
function briefCredits(value: number): string {
	const rounded = Math.round(value);
	if (rounded >= 1_000) {
		const k = rounded / 1_000;
		return `${Number.isInteger(k) ? k : k.toFixed(1)}K`;
	}
	return credits(rounded);
}

/** The server's percentage, without a spurious decimal when it is whole. */
function pctText(pct: number): string {
	return Number.isInteger(pct) ? String(pct) : pct.toFixed(1);
}

/** The billing period's length and reset, from the bounds `quse` publishes.
 *  The month is the subscription anniversary, so its length is the published
 *  span rather than a fixed 30 days. */
function monthPeriod(usage: QwenUsage): { resetAt: number; durSecs: number } | undefined {
	const { periodStart, periodEndAt } = usage;
	if (typeof periodStart !== "number" || typeof periodEndAt !== "number") return undefined;
	const durSecs = Math.round((periodEndAt - periodStart) / 1000);
	if (durSecs <= 0) return undefined;
	return { resetAt: periodEndAt, durSecs };
}

/** One spent/limit money pair at the plan's own scale: `$3.74 of $112.50`. */
function usdPair(used: number | undefined, cap: number | undefined): string | undefined {
	if (typeof used !== "number" || typeof cap !== "number") return undefined;
	return `${money(used)} of ${money(cap)}`;
}

/**
 * The monthly meter: the server's own share of the plan's quota, then the
 * server's dollar reading on the continuation.
 *
 * `LIMIT EXCEEDED` is derived from **one thing only**: the server's percentage
 * having reached the quota (`>= 100`). It is never inferred from the status word
 * — this plan's healthy status is `active`, not `ok`, and testing it for
 * inequality printed `LIMIT EXCEEDED` on a 3 % month, every day of every month.
 * A status that says the plan itself is cut off (`suspended`, `blocked`) is a
 * different fact and says so in its own words below, never as an exceeded quota.
 *
 * No quota, no row: with `creditsTotal` absent or null there is no denominator,
 * and a share against an invented 100 would read as a real measurement of a
 * plan whose credit quota the build does not know. Absent prints nothing at all.
 */
function meterRows(
	label: string,
	meter: QwenMeter,
	creditsUsed: number | undefined,
	creditsTotal: number | undefined,
	usd: string | undefined,
	now: number,
	durSecs: number,
): SidebarRow[] {
	if (typeof creditsTotal !== "number" || creditsTotal <= 0) return [];
	if (typeof creditsUsed !== "number") return [];
	const pct = meter.usedPct;
	const share = `${pctText(pct)}%`;
	// The pair is the plan's own unit, so the division is honest: credits used
	// against the tier's published quota.
	const rows = windowRows(
		label,
		{
			cap: creditsTotal,
			used: creditsUsed,
			resetAt: meter.resetAt,
			sharePct: pct,
			exceeded: pct >= 100,
		},
		now,
		durSecs,
		usd ? `${usd} · server` : `${share} of limit (server)`,
		(used, cap) => `${briefCredits(used)}/${briefCredits(cap)} (${share})`,
	);
	// A plan the vendor cut off is a separate sentence: it does not mean the
	// quota was reached, and saying `LIMIT EXCEEDED` for it would be false.
	if (/suspend|block|inactive|past.?due/i.test(meter.status)) {
		rows.push(["", clip(`plan ${meter.status}`, valueWidth("")), "crit"]);
	}
	return rows;
}

/**
 * The Qwen Cloud Token Plan panel: plan and tier, the one monthly meter, the
 * period line, then per-model credits for this machine. `fallbackName` is the
 * session's model id, which is the key `quse` reports, so the per-model block
 * renders even when nothing else knows the name.
 *
 * The local attribution is counts only on its own line: dollars are the upper
 * bound `usdUpperBound` carries, labelled, and they never sit beside the
 * server's `usd` pair above.
 */
export function qwenRows(usage: QwenUsage | undefined, fallbackName?: string): SidebarRow[] {
	if (!usage) return [];
	const now = Date.now();
	const period = monthPeriod(usage);
	const tierName = usage.meter?.tierName ?? usage.planName;
	const planText = `${tierName ?? usage.plan} · credits plan`;
	const rows: SidebarRow[] = [
		planText.length <= valueWidth("Plan")
			? ["Plan", planText, "base", true]
			: [clip(planText, ROW_WIDTH), "", "base", true],
	];
	// A reason the user can act on (expired key, missing CLI) belongs with the
	// Plan row: without it the block below reads as an empty account.
	if (usage.meterError && actionableAccountError(usage.meterError)) {
		// The vendor's sentence is longer than the panel; keep only the reason
		// that fits and the command that fixes it, on one row.
		const short = /token expired|not logged in/i.test(usage.meterError)
			? "usage API: run qwencloud login"
			: `usage API: ${usage.meterError}`;
		rows.push(["", clip(short, valueWidth("")), "warn"]);
	}
	if (usage.meter) {
		rows.push(
			...meterRows(
				"Monthly",
				usage.meter,
				usage.credits.used,
				usage.credits.total,
				usdPair(usage.usd?.used, usage.usd?.cap),
				now,
				period?.durSecs ?? 0,
			),
		);
	}
	// This machine's turns and tokens. No dollar figure here: the priced one is
	// an upper bound and gets its own labelled line below.
	rows.push([
		"Period",
		`${count(usage.summary.turns)} turns · ${count(usage.summary.tokens)} tokens`,
		"base",
	]);
	// Per-model credits for the period, biggest first — the table the other
	// blocks draw. Below two models it is noise, the call the others make.
	const ranked = [...usage.models.values()]
		.sort((a, b) => (b.credits ?? 0) - (a.credits ?? 0))
		.slice(0, 3);
	if (ranked.length > 1) {
		rows.push(["", "by model · this period", "muted"]);
		for (const entry of ranked) {
			// A model with no published rate has no credit figure: print the turn
			// count rather than `0`, which claims a free model.
			const value =
				typeof entry.credits === "number"
					? `${credits(entry.credits)} cr`
					: `${count(entry.turns)} turns`;
			rows.push([clip(entry.id, Math.max(4, ROW_WIDTH - value.length - 2)), value, "base"]);
		}
	}
	// The locally priced figure goes LAST, under the per-model table it explains:
	// it is the biggest number in the block (5.6× the server's on a cache-heavy
	// account) and it is the least trustworthy, so it must never head the block
	// or sit beside the server's pair. Leading with its label and naming how it
	// compares keeps it a footnote to the meter rather than a rival reading.
	const bound = usage.usdUpperBound;
	if (bound && typeof bound.used === "number") {
		const basis = bound.conservative ? "upper bound (cache at input)" : "upper bound";
		const server = usage.usd?.used;
		const multiple =
			typeof server === "number" && server > 0
				? `${(bound.used / server).toFixed(1)}× server · `
				: "";
		rows.push(["", clip(basis, valueWidth("")), "muted"]);
		rows.push(["", clip(`${multiple}${money(bound.used)}`, valueWidth("")), "muted"]);
	}
	if (usage.planCost && typeof usage.planCost.promoUsd === "number") {
		const paid = money(usage.planCost.promoUsd);
		const list =
			typeof usage.planCost.listUsd === "number"
				? ` (list ${money(usage.planCost.listUsd)})`
				: "";
		rows.push(["", clip(`paid ${paid}${list}`, valueWidth("")), "muted"]);
	}
	rows.push(separator());
	if (!fallbackName) return rows;
	const mine = usage.models.get(fallbackName);
	// The model id is the identity: never abbreviate it to fit the label slot.
	rows.push(
		fallbackName.length <= valueWidth("Model")
			? ["Model", fallbackName, "strong", true]
			: [clip(fallbackName, ROW_WIDTH), "", "strong", true],
	);
	rows.push([
		"Credits (upper bound)",
		mine ? (typeof mine.credits === "number" ? `${credits(mine.credits)} cr` : "—") : "",
		"base",
	]);
	if (mine) rows.push(["", `${count(mine.turns)} turns here`, "muted"]);
	if (!mine) {
		// The label takes 19 columns; the sentence needs 23. Keep the reason whole
		// on a continuation rather than overflowing the panel.
		rows.push(["", "no usage in this period", "muted"]);
	}
	return rows;
}
