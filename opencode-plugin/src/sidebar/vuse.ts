// Vercel Token Pass half of the panel.
//
// `vuse -1 --json` is the only source. The server's monthly allowance meter is
// the truth; the 5-hour window exists only on Token Pass (Token Pass Plus has
// none); local attribution is an estimate labelled as such.
import { ROW_WIDTH } from "../constants/sidebar";
import { clip, count, money, type SidebarRow, separator, valueWidth, windowRows } from "./rows";

export interface VuseWindow {
	limitUsd: number | undefined;
	usedUsd: number | undefined;
	usedPct: number | undefined;
	active: boolean;
	startedAt: number | undefined;
	resetAt: number | undefined;
	resetAtIso: string | undefined;
	state: string;
}

export interface VuseMeter {
	grantedUsd: number | undefined;
	remainingUsd: number | undefined;
	usedUsd: number | undefined;
	usedPct: number | undefined;
	resetsAt: number | undefined;
	resetsAtIso: string | undefined;
	gatewayBalanceUsd: number | undefined;
	totalUsedUsd: number | undefined;
	window: VuseWindow | undefined;
}

export interface VuseUsage {
	plan: string;
	planName: string | undefined;
	planCost: { listUsd: number | undefined; grantedUsd: number | undefined } | undefined;
	periodStart: number | undefined;
	periodStartAt: number | undefined;
	periodEnd: number | undefined;
	periodEndAt: number | undefined;
	periodLabel: string | undefined;
	periodInferred: boolean | undefined;
	meterSource: string | undefined;
	meterError: string | undefined;
	meter: VuseMeter | undefined;
	summary: {
		turns: number;
		tokens: number;
		input: number;
		output: number;
		reasoning: number;
		cacheRead: number;
		cacheWrite: number;
		costUsd: number;
		listCostUsd: number;
		source: string | undefined;
	};
	models: Map<
		string,
		{
			id: string;
			turns: number;
			tokens: number;
			costUsd: number;
			listCostUsd: number;
			multiplier: number | undefined;
		}
	>;
}

function num(value: unknown): number | undefined {
	return typeof value === "number" && Number.isFinite(value) ? value : undefined;
}

function obj(value: unknown): Record<string, unknown> {
	return (value && typeof value === "object" ? value : {}) as Record<string, unknown>;
}

export function parseVuseJson(text: string): VuseUsage {
	let body: Record<string, unknown>;
	try {
		body = JSON.parse(text) as Record<string, unknown>;
	} catch {
		body = {};
	}
	const planCost = obj(body.planCost);
	const summary = obj(body.summary);
	const meterRaw = body.meter ? obj(body.meter) : undefined;
	const windowRaw = meterRaw?.window ? obj(meterRaw.window) : undefined;
	const models = new Map<
		string,
		{
			id: string;
			turns: number;
			tokens: number;
			costUsd: number;
			listCostUsd: number;
			multiplier: number | undefined;
		}
	>();
	for (const raw of (Array.isArray(body.models) ? body.models : []) as Array<
		Record<string, unknown>
	>) {
		if (typeof raw.id !== "string") continue;
		models.set(raw.id, {
			id: raw.id,
			turns: num(raw.turns) ?? 0,
			tokens: num(raw.tokens) ?? 0,
			costUsd: num(raw.costUsd) ?? 0,
			listCostUsd: num(raw.listCostUsd) ?? 0,
			multiplier: num(raw.multiplier),
		});
	}
	const meter: VuseMeter | undefined = meterRaw
		? {
				grantedUsd: num(meterRaw.grantedUsd),
				remainingUsd: num(meterRaw.remainingUsd),
				usedUsd: num(meterRaw.usedUsd),
				usedPct: num(meterRaw.usedPct),
				resetsAt: num(meterRaw.resetsAt),
				resetsAtIso:
					typeof meterRaw.resetsAtIso === "string" ? meterRaw.resetsAtIso : undefined,
				gatewayBalanceUsd: num(meterRaw.gatewayBalanceUsd),
				totalUsedUsd: num(meterRaw.totalUsedUsd),
				window: windowRaw
					? {
							limitUsd: num(windowRaw.limitUsd),
							usedUsd: num(windowRaw.usedUsd),
							usedPct: num(windowRaw.usedPct),
							active: windowRaw.active === true,
							startedAt: num(windowRaw.startedAt),
							resetAt: num(windowRaw.resetAt),
							resetAtIso:
								typeof windowRaw.resetAtIso === "string"
									? windowRaw.resetAtIso
									: undefined,
							state:
								typeof windowRaw.state === "string" ? windowRaw.state : "unknown",
						}
					: undefined,
			}
		: undefined;

	return {
		plan: typeof body.plan === "string" ? body.plan : "token-pass",
		planName: typeof body.planName === "string" ? body.planName : undefined,
		planCost:
			typeof planCost.listUsd === "number" || typeof planCost.grantedUsd === "number"
				? { listUsd: num(planCost.listUsd), grantedUsd: num(planCost.grantedUsd) }
				: undefined,
		periodStart: num(body.periodStart),
		periodStartAt: num(body.periodStartAt),
		periodEnd: num(body.periodEnd),
		periodEndAt: num(body.periodEndAt),
		periodLabel: typeof body.periodLabel === "string" ? body.periodLabel : undefined,
		periodInferred: body.periodInferred === true,
		meterSource: typeof body.meterSource === "string" ? body.meterSource : undefined,
		meterError:
			typeof body.meterError === "string" && body.meterError ? body.meterError : undefined,
		meter,
		summary: {
			turns: num(summary.turns) ?? 0,
			tokens: num(summary.tokens) ?? 0,
			input: num(summary.input) ?? 0,
			output: num(summary.output) ?? 0,
			reasoning: num(summary.reasoning) ?? 0,
			cacheRead: num(summary.cacheRead) ?? 0,
			cacheWrite: num(summary.cacheWrite) ?? 0,
			costUsd: num(summary.costUsd) ?? 0,
			listCostUsd: num(summary.listCostUsd) ?? 0,
			source: typeof summary.source === "string" ? summary.source : undefined,
		},
		models,
	};
}

export function vuseRows(usage: VuseUsage | undefined, fallbackName?: string): SidebarRow[] {
	if (!usage) return [];
	const now = Date.now();
	const rows: SidebarRow[] = [];
	const planText = `${usage.planName ?? usage.plan} · token pass`;
	rows.push(
		planText.length <= valueWidth("Plan")
			? ["Plan", planText, "base", true]
			: [clip(planText, ROW_WIDTH), "", "base", true],
	);
	if (usage.meterError) {
		const short = `usage API: ${usage.meterError}`;
		rows.push(["", clip(short, valueWidth("")), "warn"]);
	}
	const meter = usage.meter;
	if (meter) {
		const granted = meter.grantedUsd;
		const remaining = meter.remainingUsd;
		const used =
			meter.usedUsd ??
			(typeof granted === "number" && typeof remaining === "number"
				? granted - remaining
				: undefined);
		const pct = meter.usedPct;
		if (typeof granted === "number" && granted > 0 && typeof used === "number") {
			const share = typeof pct === "number" ? pct : (used / granted) * 100;
			const w = {
				cap: granted,
				used,
				resetAt: meter.resetsAt,
				sharePct: share,
				exceeded: share >= 100,
			};
			const durSecs =
				typeof usage.periodStartAt === "number" && typeof usage.periodEndAt === "number"
					? Math.round((usage.periodEndAt - usage.periodStartAt) / 1000)
					: 0;
			rows.push(
				...windowRows(
					"Monthly",
					w,
					now,
					durSecs,
					undefined,
					(u, c, s) => `${money(u)} of ${money(c)} (${s.toFixed(1)}%)`,
				),
			);
		}
		const window = meter.window;
		if (window) {
			if (window.state === "idle" || !window.active) {
				rows.push(["5-hour", "idle (no active window)", "muted"]);
			} else if (typeof window.limitUsd === "number" && window.limitUsd > 0) {
				const w = {
					cap: window.limitUsd,
					used: typeof window.usedUsd === "number" ? window.usedUsd : 0,
					resetAt: window.resetAt,
					sharePct: typeof window.usedPct === "number" ? window.usedPct : undefined,
					exceeded: false,
				};
				rows.push(...windowRows("5-hour", w, now, 5 * 3600));
			}
		} else if (usage.plan === "token-pass") {
			rows.push(["5-hour", "no active window", "muted"]);
		}
		if (typeof meter.gatewayBalanceUsd === "number") {
			rows.push(["", `gateway balance ${money(meter.gatewayBalanceUsd)}`, "muted"]);
		}
	}
	rows.push([
		"Period",
		`${count(usage.summary.turns)} turns · ${money(usage.summary.costUsd)} est`,
		"base",
	]);
	rows.push(["", "local estimate", "muted"]);
	rows.push(separator());
	if (fallbackName) {
		rows.push(
			fallbackName.length <= valueWidth("Model")
				? ["Model", fallbackName, "strong", true]
				: [clip(fallbackName, ROW_WIDTH), "", "strong", true],
		);
	}
	return rows;
}
