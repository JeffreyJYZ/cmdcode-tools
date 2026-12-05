// Pure row builder for the "Command Code" session-sidebar section.
//
// Rows are `[label, value]` pairs plus standalone banners (`[message, ""]`),
// the same shape cmd-provider's deals panel uses. Keeping this pure makes the
// panel trivial to test and host-agnostic (v1 and v2 pass the same inputs).
import { MODEL_CATEGORIES } from "../constants/gating";
import { FIVE_HOUR_SECS, ROW_WIDTH, TIER_DISPLAY, WEEKLY_SECS } from "../constants/sidebar";
import { type Category, canonicalizeModelId } from "../gating";
import { elapsedLabel, paceEtaSecs } from "./windows";

/**
 * Colour role for a row's *value*, resolved against the host theme by the
 * panel: `ok` / `warn` / `crit` are headroom (green / amber / red), `strong` is
 * plain text in bold (the model name, the way mpc bolds its MODEL column),
 * `muted` is for continuations and rules, `base` is plain text. Labels are
 * coloured separately: the panel draws them in the theme's info hue.
 */
export type Tone = "base" | "muted" | "strong" | "ok" | "warn" | "crit";

/**
 * A row. `headline` marks the two rows whose label names the thing the panel is
 * about (the plan, the active model); the panel colours their labels apart.
 */
export type SidebarRow = [label: string, value: string, tone?: Tone, headline?: true];

/** Headroom severity: comfortable to 70%, tight to 90%, over after that. */
/**
 * A percentage only earns colour once it is a problem: plain text below 70%,
 * amber from 70, red from 90. The panel used to paint every healthy figure
 * green, so "98% of session" and "12% of limit" read the same.
 */
export function pctTone(pct: number): Tone {
	if (pct >= 90) return "crit";
	if (pct >= 70) return "warn";
	return "base";
}

/**
 * The sidebar is 42 columns wide with 2+2 padding, and our panel keeps one more
 * column clear on the right, so a rendered row must stay within ROW_WIDTH.
 * Rows that cannot fit are split across an indented continuation (`""` label)
 * rather than wrapping in the host's renderer, which is what made the panel
 * look broken.
 */
/** A horizontal rule between blocks. */
export function separator(): SidebarRow {
	return ["─".repeat(ROW_WIDTH), "", "muted"];
}

/** Truncate to `width`, ellipsis included. */
export function clip(text: string, width: number = ROW_WIDTH): string {
	return text.length <= width ? text : `${text.slice(0, width - 1)}…`;
}

/** What a word-boundary wrap produced: the lines, and whether all text landed. */
export interface Wrapped {
	lines: string[];
	/** Every word of the input is on some line. False means the caller must
	 *  switch to a compact form — `wrap` never drops words with an ellipsis. */
	complete: boolean;
}

/**
 * Wrap prose at word boundaries into at most `maxLines` lines of at most `width`
 * columns. No ellipsis is ever emitted: a line ends either at a word boundary or
 * at the end of the text. A single word wider than `width` is hard-split (still
 * without an ellipsis), because losing its tail would be worse than a mid-word
 * break. `complete` is false when the text did not fit in `maxLines`, so a caller
 * that must say the whole thing can fall back to a shorter form.
 */
export function wrap(text: string, width: number = ROW_WIDTH, maxLines: number = 2): Wrapped {
	const words = text.trim().split(/\s+/).filter(Boolean);
	if (words.length === 0) return { lines: [], complete: true };
	const lines: string[] = [];
	let line = "";
	for (const word of words) {
		const candidate = line ? `${line} ${word}` : word;
		if (candidate.length <= width) {
			line = candidate;
			continue;
		}
		// Need a new line. If the last one already used the slot, the text did
		// not fit; return only complete lines rather than a truncated one.
		if (line) lines.push(line);
		line = "";
		if (lines.length >= maxLines) return { lines, complete: false };
		if (word.length > width) {
			let rest = word;
			while (rest.length > width) {
				lines.push(rest.slice(0, width));
				rest = rest.slice(width);
				if (lines.length >= maxLines) return { lines, complete: false };
			}
			line = rest;
		} else {
			line = word;
		}
	}
	if (line) {
		if (lines.length >= maxLines) return { lines, complete: false };
		lines.push(line);
	}
	return { lines, complete: true };
}

/**
 * Append wrapped prose as muted continuation rows. Every family needs the same
 * "wrap, then emit one `""`-label row per line" loop; keeping it here means a
 * sentence is wrapped once, at word boundaries, with no ellipsis anywhere.
 */
export function mutedWrap(
	rows: SidebarRow[],
	text: string,
	width: number = valueWidth(""),
	maxLines: number = 2,
): void {
	for (const line of wrap(text, width, maxLines).lines) rows.push(["", line, "muted"]);
}

/**
 * A deal badge is upstream prose with no length contract. Bound it to two panel
 * lines: wrap at word boundaries first, and if that will not fit, drop the
 * trailing clause — the promotion always leads with its news — and retry. A
 * clause is cut only at a separator; a single word wider than the panel is the
 * one case `wrap` hard-splits, so a word is never lost to an ellipsis.
 */
function boundedDeal(text: string, width: number): string[] {
	let candidate = text.trim();
	for (;;) {
		const wrapped = wrap(candidate, width, 2);
		if (wrapped.complete) return wrapped.lines;
		const cut = Math.max(candidate.lastIndexOf(" · "), candidate.lastIndexOf(", "));
		if (cut <= 0) return [clip(candidate, width)];
		candidate = candidate.slice(0, cut);
	}
}

/**
 * Whether a usage-API reason is worth a row in the panel.
 *
 * Only a reason that names something the user can fix is: a missing or expired
 * key, a missing CLI/profile, a rejected request. Everything else — a dropped
 * connection, a DNS blip, a timeout — is transport, heals on the next poll, and
 * used to make an `usage API: …` line pop in and out of the sidebar every few
 * seconds. The pattern list is a whitelist on purpose: a new transport wording
 * must stay quiet by default.
 */
export function actionableAccountError(reason: string | undefined): boolean {
	if (!reason) return false;
	return /api_key_expired|no Go key|no agent-plan|not found on PATH|HTTP 40[13]|invalid.*key|unauthori[sz]ed|token expired|not logged in|auth login|qwencloud login/i.test(
		reason,
	);
}

/** Value budget for a labelled row: the panel draws `label: value`. */
export function valueWidth(label: string): number {
	return ROW_WIDTH - label.length - 2;
}

/** How the panel splits a row: a muted label (or banner) and a toned value. */
export function parts(row: SidebarRow): [label: string, value: string] {
	if (row[0] === "") return [`  ${row[1]}`, ""];
	return [row[1] ? `${row[0]}: ` : row[0], row[1]];
}

/** Rendered width of a row, as the panel draws it. */
export function rowWidth(row: SidebarRow): number {
	if (row[0] === "") return 2 + row[1].length;
	return row[1] ? row[0].length + 2 + row[1].length : row[0].length;
}

export interface ModelMeta {
	key: string;
	name: string;
	tier?: Category;
	/** Cheapest plan that serves the model, from the generated catalog. */
	minPlan?: string | null;
	allowance?: number;
	/** Unbounded on the CommandCode side: read `free`, not `allowance`, which may still carry a catalog figure. */
	free?: boolean;
	rates?: {
		input: number;
		output: number;
		cacheRead: number;
		cacheWrite?: number | null;
	};
	intelligence?: number;
	tps?: number;
	/**
	 * Promotion CommandCode is running on this model (0.3.13): the badge from
	 * the docs row, with its expiry line when the page publishes one.
	 */
	deal?: { badge: string; ends?: string };
	/**
	 * The OpenCode Go / Zen side of the same mpc row (0.4.0): the CommandCode
	 * fields above are the default, this is what a Go/Zen session reads.
	 */
	oc?: {
		provider?: string;
		plan?: string;
		allowance?: number;
		/** Unbounded on the OpenCode Go side: its allowance is 0 by convention. */
		free?: boolean;
		rates?: {
			input: number;
			output: number;
			cacheRead: number;
			cacheWrite?: number | null;
		};
		ability?: number;
		tps?: number;
	};
}

export interface WindowUsage {
	cap?: number;
	used?: number;
	resetAt?: number;
	/** The account API's own over-cap flag (cmduse passes it through). */
	exceeded?: boolean;
	/**
	 * The account's own share of the limit, when its endpoint answered. That
	 * figure is the one the server gates on and prints on its console, so it —
	 * not `used / cap`, which this machine computes and which sits below the
	 * server's meter — sets the row's tone and reads as the share. The money
	 * pair stays this store's own, which is why the two need not divide to each
	 * other.
	 */
	sharePct?: number;
}

/** One model's usage for the account's current billing period. */
export interface ModelUsage {
	requests: number;
	cost: number;
}

/**
 * One model's period totals from `cmduse model --json`, keyed by the id the CLI
 * publishes. The account snapshot behind `usageRows` carries no per-model field,
 * so this table comes from a second, documented spawn — the same data the
 * Go/Zen, ARK and OpenDesign builders read from their own snapshots.
 */
export interface CmdModelUsage {
	id: string;
	requests: number;
	cost: number;
}

/** Keyed by model id, the key `cmduse model --json` publishes. */
export type CmdModels = Map<string, CmdModelUsage>;

export interface Usage {
	plan?: string;
	monthlyCap?: number;
	monthlyCredits?: number;
	/** Billing-period bounds in epoch ms (cmduse 0.7.2+); absent on older builds. */
	periodStartAt?: number;
	periodEndAt?: number;
	fiveHour?: WindowUsage;
	weekly?: WindowUsage;
	periodEnd?: string;
	requests?: number;
	cost?: number;
	/**
	 * cmduse's own fetch error. `cmduse -1 --json` still exits 0 when the account
	 * API is unreachable, and then publishes the *defaults* (plan "Free", no
	 * windows) beside this string — the human renderer hides that fake frame, and
	 * a consumer must too, or it paints "Free" with no Monthly row over a good
	 * snapshot. See `loadUsage`.
	 */
	error?: string;
}

/** Money at credit scale: cents, but "$60" not "$60.00". */
export function money(value: number): string {
	const rounded = Math.round(value * 100) / 100;
	return `$${Number.isInteger(rounded) ? rounded : rounded.toFixed(2)}`;
}

/**
 * A monthly allowance as it appears on the panel. A free/unbounded model has no
 * budget to divide — mpc reports `free: true` — so it reads `∞` rather than the
 * misleading `$0/mo` (0 is not a budget). `free` decides, so this holds whether
 * the allowance is 0 (OpenCode Go's free rows) or a catalog figure
 * (CommandCode's). Both sides call this, so a free CommandCode model and a free
 * OpenCode Go one render alike.
 */
export function allowanceLabel(limit: number, free?: boolean): string {
	return free === true || limit <= 0 ? "∞" : `${money(limit)}/mo`;
}

/** Rate scale needs more precision than credit scale ($0.0036). */
export function rate(value: number): string {
	if (value === 0) return "$0";
	return `$${Number(value.toFixed(4))}`;
}

export function count(value: number): string {
	if (value >= 1_000_000) return `${(value / 1_000_000).toFixed(1)}M`;
	if (value >= 1_000) return `${(value / 1_000).toFixed(1)}K`;
	return String(Math.round(value));
}

/** "3h 12m" / "1d 20h" / "<1m" for a reset epoch. */
export function until(epoch: number | undefined, now = Date.now()): string {
	if (!epoch) return "";
	const secs = Math.max(0, Math.round((epoch - now) / 1000));
	if (secs < 60) return "<1m";
	const mins = Math.floor(secs / 60);
	if (mins < 60) return `${mins}m`;
	const hours = Math.floor(mins / 60);
	if (hours < 24) return mins % 60 ? `${hours}h ${mins % 60}m` : `${hours}h`;
	const days = Math.floor(hours / 24);
	return hours % 24 ? `${days}d ${hours % 24}h` : `${days}d`;
}

/** A rolling window as two or three rows: the use line, then resets plus whatever
 * needs flagging, then an optional `extra` continuation. The lead segment follows
 * cmduse's importance order — over-cap flag, then the cap ETA, then the
 * informational elapsed share — because the 37-column budget fits exactly one of
 * them beside the reset countdown.
 *
 * Shared by both panels: CommandCode passes four arguments (output unchanged),
 * the OpenCode Go/Zen side adds the window's request count as `extra`, so
 * `LIMIT EXCEEDED`, the tone, `cap in …`, `elapsed` and `resets` all have one
 * implementation. */
export function windowRows(
	label: string,
	w: WindowUsage | undefined,
	now: number,
	durSecs: number,
	extra?: string,
	/** How the use line reads. The default is money (`$0.55/$14 (3.9%)`); the
	 *  account's own meters publish their own share of the limit, which the
	 *  formatter receives as `share` — the money pair beside it stays local, so
	 *  the tone, `LIMIT EXCEEDED`, `cap in …`, `elapsed` and `resets` stay this
	 *  one implementation for both panels. */
	use?: (used: number, cap: number, share: number) => string,
): SidebarRow[] {
	if (!w || typeof w.cap !== "number" || w.cap <= 0) return [];
	const used = typeof w.used === "number" ? w.used : 0;
	const pct = (used / w.cap) * 100;
	// The server's own share outranks the computed one: it is the figure that
	// gates, and the one the row labels as the limit share.
	const share = typeof w.sharePct === "number" ? w.sharePct : pct;
	const nowSecs = Math.floor(now / 1000);
	const elapsed = elapsedLabel(w.resetAt, durSecs, nowSecs);
	const eta = paceEtaSecs(w.resetAt, durSecs, used, w.cap, nowSecs);
	const reset = until(w.resetAt, now);
	const lead = w.exceeded
		? "LIMIT EXCEEDED"
		: eta === undefined
			? elapsed === undefined
				? ""
				: `${elapsed} elapsed`
			: `cap in ${until(now + eta * 1000, now)}`;
	const detail = [lead, reset ? `resets ${reset}` : ""].filter(Boolean).join(" · ");
	// Compact on the use line (`$0.55/$14`, no spaces) so larger numbers still fit.
	return [
		[
			label,
			use ? use(used, w.cap, share) : `${money(used)}/${money(w.cap)} (${pct.toFixed(1)}%)`,
			w.exceeded ? "crit" : pctTone(share),
		],
		...(detail ? [["", detail, "muted"] as SidebarRow] : []),
		...(extra ? [["", extra, "muted"] as SidebarRow] : []),
	];
}

/**
 * The two store-backed rows for the active model — its requests under `Usage
 * (this model)`, then this conversation's own totals under `Session`. They need
 * no network, so both panels keep them when the catalog is missing, and both
 * families build them here rather than in two places.
 */
export function localUsageRows(usage?: ModelUsage, session?: ModelUsage): SidebarRow[] {
	const rows: SidebarRow[] = [];
	if (usage) {
		// A model may be subscription-billed, so the harness only prices it when
		// it knows the rates; the share of the session goes beside the spend,
		// because a figure without its denominator says little. The two figures
		// come from different writes — the model's from summing `session_message`
		// rows, the session's from `session_v2.cost` — so for the moment between a
		// turn's row landing and the session total catching up the numerator can
		// lead, which flashed "105% of session" then settled to 100%. A part of a
		// whole never reads over the whole: clamp it.
		rows.push(["Usage (this model)", `${count(usage.requests)} req`, "base"]);
		const spend = usage.cost > 0 ? money(usage.cost) : "";
		const share =
			usage.cost > 0 && session && session.cost > 0
				? `${Math.min(100, Math.round((usage.cost / session.cost) * 100))}% of session`
				: "";
		const detail = [spend, share].filter(Boolean).join(" · ");
		if (detail) rows.push(["", detail, "muted"]);
	}
	if (session) {
		const spent = session.cost > 0 ? ` · ${money(session.cost)}` : "";
		rows.push(["Session", `${count(session.requests)} req${spent}`, "base"]);
	}
	return rows;
}

/**
 * Monthly is a billing period, not one of the fixed rolling windows, so its
 * length comes from the bounds cmduse publishes in epoch ms (0.7.2+) rather than
 * from a name. Without both bounds there is no resets time and no elapsed share
 * to show, and the row keeps to spend alone.
 */
function monthlyDetail(usage: Usage, now: number): string | undefined {
	const { periodStartAt, periodEndAt } = usage;
	if (typeof periodStartAt !== "number" || typeof periodEndAt !== "number") return undefined;
	const durSecs = Math.round((periodEndAt - periodStartAt) / 1000);
	if (durSecs <= 0) return undefined;
	const elapsed = elapsedLabel(periodEndAt, durSecs, Math.floor(now / 1000));
	const reset = until(periodEndAt, now);
	const parts = [
		...(elapsed === undefined ? [] : [`${elapsed} elapsed`]),
		...(reset ? [`resets ${reset}`] : []),
	];
	return parts.length ? parts.join(" · ") : undefined;
}

/** Plan + rolling windows + period totals, from a cmduse snapshot. */
export function usageRows(usage: Usage | undefined, now = Date.now()): SidebarRow[] {
	if (!usage) return [];
	const rows: SidebarRow[] = [];
	if (usage.plan) {
		const credits =
			typeof usage.monthlyCap === "number" ? `$${usage.monthlyCap}/mo credits` : "";
		const full = credits ? `${usage.plan} · ${credits}` : usage.plan;
		if (full.length <= valueWidth("Plan")) {
			rows.push(["Plan", full, "base", true]);
		} else {
			// The plan name is an identity: never shorten it to fit the credit
			// figure beside it. A banner gets the whole row; the bound number
			// drops to a muted continuation under it.
			rows.push([clip(usage.plan, ROW_WIDTH), "", "base", true]);
			if (credits)
				rows.push([
					"",
					" ".repeat("Plan".length) + clip(credits, valueWidth("Plan")),
					"muted",
				]);
		}
	}
	// The Command Code half gets its reason from `cmduse -1 --json`, which exits
	// 0 with defaults on a failed account call. `requireSnapshot` throws on a
	// transport fault, so only a reason the user can act on reaches here — the
	// same gate `zenRows` and `arkRows` apply to their `accountError` row.
	if (usage.error && actionableAccountError(usage.error)) {
		rows.push(["", clip(`usage API: ${usage.error}`, valueWidth("")), "warn"]);
	}
	if (typeof usage.monthlyCap === "number" && typeof usage.monthlyCredits === "number") {
		// cmduse clamps used into [0, cap]: leftover credits can exceed the cap.
		const used = Math.min(
			usage.monthlyCap,
			Math.max(0, usage.monthlyCap - usage.monthlyCredits),
		);
		const pct = usage.monthlyCap > 0 ? (used / usage.monthlyCap) * 100 : 0;
		rows.push([
			"Monthly",
			`${money(used)} / ${money(usage.monthlyCap)} (${pct.toFixed(1)}%)`,
			pctTone(pct),
		]);
		const detail = monthlyDetail(usage, now);
		if (detail) rows.push(["", detail, "muted"]);
	}
	rows.push(...windowRows("5-hour", usage.fiveHour, now, FIVE_HOUR_SECS));
	rows.push(...windowRows("Weekly", usage.weekly, now, WEEKLY_SECS));
	if (typeof usage.requests === "number" || typeof usage.cost === "number") {
		const parts: string[] = [];
		if (typeof usage.requests === "number") parts.push(`${count(usage.requests)} requests`);
		if (typeof usage.cost === "number") parts.push(money(usage.cost));
		rows.push(["Period", parts.join(" · "), "base"]);
	}
	return rows;
}

/**
 * The Command Code by-model table: the top few models by period spend, same
 * block `zenRows` and `arkRows` draw — a muted `by model · <window>` header, then
 * at most three rows, each clipped to the sidebar with the value's room reserved.
 *
 * Ordering is the CLI's own `by_spend`: biggest spend first, model id as the
 * tiebreak (byte order, not locale order). Below two models the table is noise,
 * the call those two builders make too. An empty or absent map adds nothing at
 * all — no header, no zero-height block — because `cmduse model --json` returns
 * `{}` when the window holds no local turns.
 */
export function cmdModelRows(models: CmdModels | undefined): SidebarRow[] {
	if (!models || models.size < 2) return [];
	const ranked = [...models.values()]
		.sort((a, b) => b.cost - a.cost || (a.id < b.id ? -1 : a.id > b.id ? 1 : 0))
		.slice(0, 3);
	const rows: SidebarRow[] = [["", "by model · this month", "muted"]];
	for (const entry of ranked) {
		const value = money(entry.cost);
		// Reserve room for `: ` and the value; keep a floor so a very large value
		// cannot clip the model name away entirely. Same clamp ARK's table uses.
		rows.push([clip(entry.id, Math.max(4, ROW_WIDTH - value.length - 2)), value, "base"]);
	}
	return rows;
}

/** Active model's allowance, rates and benchmarks, from mpc's catalog; its
 * period usage (when the store has it) rides directly under the model name, and
 * this session's own totals under that (0.4.0).
 *
 * `fallbackName` keeps the block on screen when the catalog is unavailable: the
 * `Usage (this model)`/`Session` rows come from the local store and need no
 * network, so an outage must not hide them behind a failed mpc spawn. The name
 * is the only thing borrowed, and it is the session's own id when no catalog
 * row names the model. */
export function modelRows(
	meta: ModelMeta | undefined,
	usage?: ModelUsage,
	session?: ModelUsage,
	fallbackName?: string,
): SidebarRow[] {
	const name = meta?.name ?? fallbackName;
	if (!name) return [];
	const rows: SidebarRow[] = [
		name.length <= valueWidth("Model")
			? ["Model", name, "strong", true]
			: [clip(name, ROW_WIDTH), "", "strong", true],
		...localUsageRows(usage, session),
	];
	// Everything below is catalog data; without it the block is just the model
	// and its local figures.
	if (!meta) return rows;
	if (meta.tier) rows.push(["Tier", TIER_DISPLAY[meta.tier], "base"]);
	// Min plan is the fallback, not a second opinion: the docs' access rule
	// (models.md's Min plan column) covers models the gating snapshot has no
	// tier for, and showing both read as redundant once gating could refresh.
	else if (meta.minPlan) rows.push(["Min plan", meta.minPlan, "base"]);
	if (typeof meta.allowance === "number")
		rows.push(["Allowance", allowanceLabel(meta.allowance, meta.free), "base"]);
	if (meta.deal) {
		// The badge is the news; its expiry is compacted ("Sep 30" rather than
		// "Ends September 30, 2026") and the whole string wrapped to two lines.
		// An upstream badge has no length contract, so it needs a bound: past
		// two lines the trailing clause is dropped, never cut mid-word.
		const ends = meta.deal.ends?.match(/([A-Z][a-z]{2})[a-z]*\s+(\d{1,2})/);
		const expiry = ends ? `ends ${ends[1]} ${ends[2]}` : "";
		const full = expiry ? `${meta.deal.badge} · ${expiry}` : meta.deal.badge;
		const lines = boundedDeal(full, valueWidth("Deal"));
		rows.push(["Deal", lines[0] ?? "", "ok"]);
		for (const line of lines.slice(1))
			rows.push(["", " ".repeat("Deal".length) + line, "muted"]);
	}
	if (meta.rates) {
		// In/out leads; the cache rates ride on an indented continuation, since
		// all three on one line overflows the sidebar. Cache write appears only
		// when the model has one (Claude does, the DeepSeek/GLM lines do not), so
		// a zero rate never reads as a price.
		const cache = [`cache read ${rate(meta.rates.cacheRead)}`];
		if (typeof meta.rates.cacheWrite === "number" && meta.rates.cacheWrite > 0) {
			cache.push(`write ${rate(meta.rates.cacheWrite)}`);
		}
		rows.push(["Rates", `${rate(meta.rates.input)}/${rate(meta.rates.output)} in/out`, "base"]);
		rows.push(["", cache.join(" · "), "muted"]);
	}
	if (typeof meta.intelligence === "number")
		rows.push(["Intelligence", String(meta.intelligence), "base"]);
	if (typeof meta.tps === "number") rows.push(["Tok/s", String(meta.tps), "base"]);
	return rows;
}

/**
 * Canonical key for a model id, mirroring mpc's normalizeKey: lowercase, drop
 * the vendor prefix and any parenthetical, strip punctuation. Used to match the
 * session's active model against the mpc catalog.
 */
export function modelKey(modelId: string): string {
	const bare = modelId.toLowerCase().replace(/\([^)]*\)/g, " ");
	const tail = bare.split("/").pop() ?? bare;
	return tail.replace(/[^a-z0-9]+/g, "");
}

/** Tier lookup for a model id, from the canonical gating snapshot. */
export function tierFor(modelId: string): Category | undefined {
	return MODEL_CATEGORIES[canonicalizeModelId(modelId)];
}
