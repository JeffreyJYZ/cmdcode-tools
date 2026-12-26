// Sidebar data hook: cmduse polled every 5s for CommandCode account totals,
// ocuse the same way for OpenCode Go / Zen, mpc's catalog read from disk, and
// opencode's own store for the active model's period usage, its rolling-window
// starts (Go/Zen resets) and this session's totals (the account APIs have no
// per-model, per-session dimension).
import { createEffect, createMemo, createSignal, onCleanup } from "solid-js";
import { liveMinPlan } from "../catalogLive";
import {
	ARK_PROVIDER_ID,
	GO_PROVIDER_ID,
	isOpenDesignProvider,
	isQwenProvider,
	PROVIDER_ID_PREFIX,
	ZEN_PROVIDER_ID,
	ZEN_PROVIDER_PREFIX,
} from "../constants/providers";
import { type ArkUsage, arkRows } from "./ark";
import {
	keepCmdModels,
	loadArk,
	loadCmdModels,
	loadMeta,
	loadOd,
	loadQwen,
	loadVuse,
	loadUsage,
	loadZen,
} from "./data";
import { modelCost, modelWindows as readModelWindows, sessionCost } from "./local-cost";
import type { OdUsage } from "./od";
import { odRows } from "./od-rows";
import { loadPrefs } from "./prefs";
import {
	actionableAccountError,
	type CmdModels,
	cmdModelRows,
	type ModelMeta,
	type ModelUsage,
	modelKey,
	modelRows,
	type SidebarRow,
	separator,
	tierFor,
	type Usage,
	usageRows,
} from "./rows";
import { type QwenUsage, qwenRows } from "./qwen";
import { type VuseUsage, vuseRows } from "./vuse";
import { type ZenUsage, type ZenWindowStarts, zenRows } from "./zen";

/**
 * Which family a session's provider belongs to, as far as this panel is
 * concerned. `unknown` is the frame during a session switch, before the host has
 * resolved the new session's model; it must not be read as someone else's, or
 * the panel blanks and refetches on every tab change.
 */
export type SessionKind = "ours" | "go" | "zen" | "ark" | "od" | "qwen" | "other" | "unknown";

export function sessionKind(providerID: string | undefined): SessionKind {
	if (!providerID) return "unknown";
	if (providerID.startsWith(PROVIDER_ID_PREFIX)) return "ours";
	if (providerID.startsWith(GO_PROVIDER_ID)) return "go";
	if (providerID === ZEN_PROVIDER_ID || providerID.startsWith(ZEN_PROVIDER_PREFIX)) return "zen";
	if (providerID.startsWith(ARK_PROVIDER_ID)) return "ark";
	if (isOpenDesignProvider(providerID)) return "od";
	if (isQwenProvider(providerID)) return "qwen";
	return "other";
}

/** Whether the panel has anything to say about this session at all. */
function shows(kind: SessionKind): boolean {
	return (
		kind === "ours" ||
		kind === "go" ||
		kind === "zen" ||
		kind === "ark" ||
		kind === "od" ||
		kind === "qwen"
	);
}

/** The section's title, per family. */
export function panelTitle(kind: SessionKind): string {
	if (kind === "ours") return "Command Code";
	if (kind === "zen") return "OpenCode Zen";
	if (kind === "ark") return "Volcengine ARK";
	if (kind === "od") return "OpenDesign";
	if (kind === "qwen") return "Qwen Cloud";
	return "OpenCode Go";
}

// Account totals are account-wide, so the last snapshot is worth keeping: the
// next mount, and every session switch, can paint the plan and windows before
// cmduse runs again.
let lastSnapshot: Usage | undefined;

/** Keep an account snapshot for the next panel that needs it. */
export function rememberSnapshot(snapshot: Usage): void {
	lastSnapshot = snapshot;
}

/** Rows to paint before this panel's first fetch of the session completes. */
export function seededRows(): SidebarRow[] {
	return lastSnapshot ? usageRows(lastSnapshot) : [];
}

/**
 * The last Command Code per-model map this process loaded, for the `by model`
 * table. Same rule as `lastMeta`: the map is account-wide (one copy serves every
 * session) and an empty map is never remembered — it cannot be told from "cmduse
 * returned nothing" and would wipe a good map. A failed load keeps the last one,
 * so one dropped spawn cannot blink the table between polls.
 */
let lastCmdModels: CmdModels | undefined;

/** Keep a per-model map for the next Command Code panel that needs it. */
export function rememberCmdModels(models: CmdModels): void {
	if (models.size > 0) lastCmdModels = models;
}

/** The remembered per-model map, or undefined on the first panel. */
export function seededCmdModels(): CmdModels | undefined {
	return lastCmdModels;
}

/**
 * The last `Usage (this model)` figure and the model it came from. The account
 * block above is seeded on remount (`seededRows`); the model block had no such
 * memory, so that one row blanked on every remount and session switch while the
 * plan above it stayed up — which reads as the panel having lost the row.
 */
let lastModelUsage: { key: string; session?: string; usage: ModelUsage } | undefined;

/**
 * Keep the last figure for a model. Keyed canonically because the session's id
 * and the stored `modelID` differ by vendor prefix and punctuation, and by the
 * session too: the figure is the model's spend *in a conversation*, which the
 * panel divides by that session's own total, so reusing it in another session
 * counted one conversation's spend against another's and read as "over 100% of
 * session".
 */
export function rememberModelUsage(id: string, usage: ModelUsage, session?: string): void {
	lastModelUsage = { key: modelKey(id), session, usage };
}

/**
 * The remembered figure for `id` in `session`, or undefined when that model is
 * unseen or the figure belongs to a different conversation. An undefined id is
 * the frame during a session switch: keeping the previous row up beats blanking
 * it, the same call `wasOurs` makes for the account block.
 */
export function seededModelUsage(id: string | undefined, session?: string): ModelUsage | undefined {
	if (!lastModelUsage) return undefined;
	if (
		session !== undefined &&
		lastModelUsage.session !== undefined &&
		lastModelUsage.session !== session
	) {
		return undefined;
	}
	if (id === undefined) return lastModelUsage.usage;
	return lastModelUsage.key === modelKey(id) ? lastModelUsage.usage : undefined;
}

/**
 * The last mpc catalog this process loaded. The account block (`lastSnapshot`)
 * and the per-model figure (`lastModelUsage`) both survive a remount, but the
 * catalog had no such memory: `meta` started as an empty Map and only filled
 * after a successful mpc spawn, so a remount during a network outage blanked the
 * whole model block — name, tier, rates and the local `Usage (this model)` row —
 * while the account rows stayed up. mpc needs the network, so the remount could
 * sit empty for as long as the outage lasted.
 */
let lastMeta: Map<string, ModelMeta> | undefined;

/** Keep a catalog for the next panel that needs it. An empty map is never
 * remembered: it cannot be distinguished from "mpc returned nothing" and would
 * wipe a good catalog. */
export function rememberMeta(meta: Map<string, ModelMeta>): void {
	if (meta.size > 0) lastMeta = meta;
}

/** Rows to paint before mpc's catalog is read again. */
export function seededMeta(): Map<string, ModelMeta> {
	return lastMeta ?? new Map();
}

/**
 * The last Go/Zen snapshot this process loaded.
 *
 * The Command Code block seeds from `lastSnapshot` on remount, but the Go/Zen
 * block did not: `zen` started `undefined` and only filled after `ocuse` ran, so
 * every tab switch blanked the whole section — plan, the three account rows and
 * the model block — until the spawn returned. Switching sessions is common, so
 * that read as the panel reloading each time. Same memory, same rule: the
 * snapshot is account-wide and keyed by nothing, so one copy serves every
 * session; a failed load never overwrites it.
 */
let lastZen: ZenUsage | undefined;

/** Keep a Go/Zen snapshot for the next panel that needs it. */
export function rememberZen(usage: ZenUsage): void {
	lastZen = usage;
}

/** The remembered Go/Zen snapshot, or undefined on the first panel. */
export function seededZen(): ZenUsage | undefined {
	return lastZen;
}

/** The last ARK snapshot this process loaded. Same rule as the Go/Zen one: the
 *  figures are account-wide, one copy serves every session, and only a
 *  successful load overwrites it. */
let lastArk: ArkUsage | undefined;

/** Keep an ARK snapshot for the next panel that needs it. */
export function rememberArk(usage: ArkUsage): void {
	lastArk = usage;
}

/** The remembered ARK snapshot, or undefined on the first panel. */
export function seededArk(): ArkUsage | undefined {
	return lastArk;
}

/** The last OpenDesign snapshot this process loaded. Same rule again: the figures
 *  are account-wide, one copy serves every session, and only a successful load
 *  overwrites it — `oduse` exits non-zero rather than painting errored defaults,
 *  so a missing store keeps the last block up instead of blanking it. */
let lastOd: OdUsage | undefined;

/** Keep an OpenDesign snapshot for the next panel that needs it. */
export function rememberOd(usage: OdUsage): void {
	lastOd = usage;
}

/** The remembered OpenDesign snapshot, or undefined on the first panel. */
export function seededOd(): OdUsage | undefined {
	return lastOd;
}

/** The last Qwen Cloud snapshot this process loaded. Same rule as the other
 *  sections: the figures are account-wide, one copy serves every session, and
 *  only a successful load overwrites it, so a missing or unauthenticated `quse`
 *  keeps the last block up instead of blanking it. */
let lastQwen: QwenUsage | undefined;

/** Keep a Qwen snapshot for the next panel that needs it. */
export function rememberQwen(usage: QwenUsage): void {
	lastQwen = usage;
}

/** The remembered Qwen snapshot, or undefined on the first panel. */
export function seededQwen(): QwenUsage | undefined {
	return lastQwen;
}

/** The account half both panels share. */
export type Accounted = { account?: unknown; accountError?: string };

/**
 * Keep the previous account meters when this poll only failed on the wire.
 *
 * ocuse/arkuse answer with `accountError` and no `account` for *any* failure, so
 * one dropped request blinked the whole meter block to the local estimate and
 * back 5s later. Only a reason the user can act on may drop the old numbers;
 * a transport fault keeps them, unlabelled, because the next poll restores them
 * anyway.
 */
export function keepAccount<T extends Accounted>(next: T, last: Accounted | undefined): T {
	if (next.account || !last?.account) return next;
	if (actionableAccountError(next.accountError)) return next;
	return { ...next, account: last.account, accountError: undefined };
}

/**
 * The Command Code half's counterpart to `keepAccount`. cmduse's failed `-1
 * --json` answer carries defaults (plan "Free", no windows), so its figures must
 * never paint over a good snapshot — `requireSnapshot` already throws for a
 * transport fault. A fixable reason passes through with only the `error` carried
 * over, and `usageRows` shows it under Plan, the way the other three families
 * show their actionable failure.
 */
export function keepUsage<T extends { error?: string }>(next: T, last: T | undefined): T {
	if (!next.error || !last) return next;
	return { ...last, error: next.error };
}

export function useRows(
	activeModelId: () => string | undefined,
	providerID: () => string | undefined,
	sessionID: () => string | undefined,
) {
	const [usage, setUsage] = createSignal<SidebarRow[]>(seededRows());
	const [cmdModels, setCmdModels] = createSignal<CmdModels | undefined>(seededCmdModels());
	const [zen, setZen] = createSignal<ZenUsage | undefined>(seededZen());
	const [ark, setArk] = createSignal<ArkUsage | undefined>(seededArk());
	const [od, setOd] = createSignal<OdUsage | undefined>(seededOd());
	const [qwen, setQwen] = createSignal<QwenUsage | undefined>(seededQwen());
	const [vuse, setVuse] = createSignal<VuseUsage | undefined>();
	const [meta, setMeta] = createSignal<Map<string, ModelMeta>>(seededMeta());
	const [modelUsage, setModelUsage] = createSignal<
		{ key: string; session?: string; usage: ModelUsage } | undefined
	>(lastModelUsage);
	const [sessionUsage, setSessionUsage] = createSignal<ModelUsage | undefined>();
	// The active model's rolling-window starts (Go/Zen), from the store: the
	// oldest request still inside the 5-hour and weekly windows, so each row can
	// count that request's ageing-out as the window's reset.
	const [modelWindows, setModelWindows] = createSignal<ZenWindowStarts | undefined>();
	// Once a session on one of our models has been seen, an unresolved switch
	// keeps the section up rather than hiding it; a cold start on someone else's
	// model still shows nothing.
	const [wasOurs, setWasOurs] = createSignal(false);

	/**
	 * Re-read the catalog. A file read unless its TTL lapsed, so calling it on
	 * every poll costs nothing and means a catalog change — a new model, a
	 * promotion, a configured AA key — reaches a *running* panel instead of
	 * waiting for the client to be restarted.
	 */
	const refreshMeta = (): void => {
		// The Go plan selects which per-model allowance mpc bakes in, and the
		// cache is per plan, so it is read fresh each poll (prefs are cached).
		void loadMeta(loadPrefs().ocPlan)
			.then((next) => {
				rememberMeta(next);
				if (next.size > 0) setMeta(next);
			})
			.catch(() => {});
	};
	/**
	 * Re-read the OpenDesign snapshot, independently of the family poll: it is a
	 * separate local store, so its failure (no `oduse`, no store yet) must not
	 * cost the session's own section its tick. Only an OpenDesign session spawns
	 * it, and only while the pref is on, so the other three families pay nothing.
	 */
	const refreshOd = (kind: SessionKind): void => {
		if (kind !== "od") return;
		const prefs = loadPrefs();
		if (!prefs.od) return;
		void loadOd(prefs.odPlan)
			.then((next) => {
				rememberOd(next);
				setOd(next);
			})
			.catch(() => {});
	};
	/**
	 * Re-read the Vercel Token Pass snapshot. Independent of family: vuse reads
	 * the opencode store and its own credential, so it runs on every covered
	 * session. A missing binary or credential keeps the last snapshot.
	 */
	const refreshVuse = (): void => {
		void loadVuse(loadPrefs().vusePlan)
			.then((next) => {
				setVuse(next);
			})
			.catch(() => {});
	};
	/**
	 * Re-read the Command Code per-model table, only for our own family. It is a
	 * second spawn (`cmduse model --json`) behind a minute TTL in `data.ts`, so
	 * calling it on every poll is cheap most ticks; a failure keeps the last good
	 * map rather than painting an empty table. Fire-and-forget on purpose: the
	 * outer `refresh` try/catch would otherwise skip the store-backed rows at the
	 * end of the tick when this second CLI is missing. Only `kind === "ours"` gets
	 * here — `sessionKind` matches `PROVIDER_ID_PREFIX`, not the OpenDesign prefix,
	 * so an OpenDesign session is never spawned a Command Code model read.
	 */
	const refreshCmdModels = (): void => {
		void loadCmdModels()
			.then((next) => {
				rememberCmdModels(next);
				setCmdModels(keepCmdModels(next, lastCmdModels));
			})
			.catch(() => {
				setCmdModels(keepCmdModels(undefined, lastCmdModels));
			});
	};
	/**
	 * Publish this conversation's totals and the active model's spend in it.
	 * Both go through `local-cost`, which memoises per `prefs.costMs` and opens
	 * no database at all while the cost rows are off.
	 */
	const refreshModelUsage = async (id: string | undefined, session: string | undefined) => {
		const now = Date.now();
		try {
			setSessionUsage(await sessionCost(session, now));
			// Without a session the scan is period-wide across *every* conversation;
			// dividing that by this session's own total read over 100%. Render
			// nothing rather than scanning.
			if (!id || !session) return;
			const fresh = await modelCost(id, session, now);
			if (fresh) rememberModelUsage(id, fresh, session);
			setModelUsage(lastModelUsage);
		} catch {
			// keep the last good value
		}
	};
	/** Rolling-window starts: same module, `window` mode only, one read per tick. */
	const refreshModelWindows = async (id: string | undefined) => {
		try {
			setModelWindows(await readModelWindows(id));
		} catch {
			// keep the last good value
		}
	};

	// One poll in flight at a time. During an outage a single cmduse invocation
	// can sit in its retry ladder for a while, and the 5s interval would stack a
	// new spawn on every tick; when the network returned those landed out of
	// order, repainting the flapping snapshot the user saw. `data.ts` bounds each
	// spawn too, so a black-hole fetch cannot pin this flag forever.
	let inFlight = false;
	const refresh = async () => {
		if (inFlight) return;
		inFlight = true;
		try {
			const kind = sessionKind(providerID());
			const session = sessionID();
			refreshMeta();
			// The OpenDesign block is its own family (its provider, not this store),
			// so it rides the same tick only for that session kind.
			refreshOd(kind);
			refreshVuse();
			if (kind === "ours") {
				const snapshot = keepUsage(await loadUsage(), lastSnapshot);
				rememberSnapshot(snapshot);
				setUsage(usageRows(snapshot));
				refreshCmdModels();
			} else if (kind === "go" || kind === "zen") {
				const snapshot = keepAccount(await loadZen(loadPrefs().ocPlan), lastZen);
				rememberZen(snapshot);
				setZen(snapshot);
				await refreshModelWindows(activeModelId());
			} else if (kind === "ark") {
				const snapshot = keepAccount(await loadArk(), lastArk);
				rememberArk(snapshot);
				setArk(snapshot);
			} else if (kind === "qwen") {
				// quse publishes no `account` block, so `keepAccount` has nothing to
				// preserve: a failed run throws and the catch keeps the last snapshot.
				const snapshot = await loadQwen(loadPrefs().qwenPlan);
				rememberQwen(snapshot);
				setQwen(snapshot);
			}
			// The store-backed rows are provider-agnostic and need no network, so
			// every covered section gets them — and pays for them only when the
			// cost mode is on.
			await refreshModelUsage(activeModelId(), session);
		} catch {
			// the CLI is missing, offline, or returned its errored defaults: keep
			// the last snapshot rather than painting "Free" with no windows.
		} finally {
			inFlight = false;
		}
	};
	// Poll only while this session is one we cover. The panel returns no rows
	// otherwise, but an unconditional poll still spawned a CLI for every session
	// on every provider — and cmduse's spinner writes to /dev/tty.
	createEffect(() => {
		const kind = sessionKind(providerID());
		if (!shows(kind)) return;
		setWasOurs(true);
		// Re-read the cadence on every tick, so a settings change lands without a
		// restart; `loadPrefs` is cached, not a file read per render. The first
		// refresh is deferred so setup returns and the first frame paints first.
		let timer: ReturnType<typeof setTimeout> | undefined;
		let stopped = false;
		const tick = () => {
			if (stopped) return;
			void refresh();
			timer = setTimeout(tick, loadPrefs().pollMs);
		};
		const initial = setTimeout(() => {
			if (stopped) return;
			tick();
		}, 0);
		onCleanup(() => {
			stopped = true;
			clearTimeout(initial);
			if (timer) clearTimeout(timer);
		});
	});
	// `refresh` above is keyed on the provider, so a switch between two of our
	// models waited for the next poll — and showed the previous model's figure
	// until it landed. Track the model *and* the session, because the figure
	// counts this conversation's turns: a tab change keeps the provider. Both
	// reads are memoised, so this effect cannot become a per-switch scan.
	createEffect(() => {
		const id = activeModelId();
		const session = sessionID();
		const kind = sessionKind(providerID());
		if (!shows(kind)) return;
		const t = setTimeout(() => {
			// Window starts are account-wide and need no session, so they refresh on a
			// model switch even before the host resolves the conversation.
			if (kind === "go" || kind === "zen") void refreshModelWindows(id);
			void refreshModelUsage(id, session);
		}, 0);
		onCleanup(() => clearTimeout(t));
	});

	/** Only a figure measured for the current model *and* conversation counts;
	 * else the seed (same check), else nothing. Nothing at all while off. */
	const usageFor = (id: string | undefined): ModelUsage | undefined => {
		if (loadPrefs().cost === "off") return undefined;
		const session = sessionID();
		const seen = modelUsage();
		if (
			seen &&
			(id === undefined || seen.key === modelKey(id)) &&
			(seen.session === undefined || session === undefined || seen.session === session)
		) {
			return seen.usage;
		}
		return seededModelUsage(id, session);
	};

	return createMemo(() => {
		const kind = sessionKind(providerID());
		if (!shows(kind) && (kind === "other" || !wasOurs())) return [];
		const id = activeModelId();
		const found = id ? (meta().get(modelKey(id)) ?? meta().get(id)) : undefined;
		// The store-backed rows are the opt-in half; while the cost mode is off
		// they are omitted entirely and the account meters render alone.
		const local = loadPrefs().cost !== "off";
		const session = local ? sessionUsage() : undefined;
		// The session id is the only name available when the catalog is missing;
		// its vendor prefix is noise, so keep the tail.
		const fallbackName = id ? (id.split("/").pop() ?? id) : undefined;
		const rows = ((): SidebarRow[] => {
			if (kind === "go" || kind === "zen") {
				return zenRows(
					zen(),
					found,
					usageFor(id),
					session,
					fallbackName,
					local ? modelWindows() : undefined,
				);
			}
			if (kind === "ark") {
				return arkRows(ark(), fallbackName);
			}
			if (kind === "qwen") {
				return qwenRows(qwen(), fallbackName);
			}
			if (kind === "od") {
				// OpenDesign's block is its whole section: oduse measures the desktop
				// app's store, so there is no account API row to put above it and no
				// mpc side to describe its models with. The pref gates it the way the
				// other sections are gated by their provider — off means no spawn and
				// no block, and the panel then stays empty for this family.
				return loadPrefs().od ? odRows(od()) : [];
			}
			// gating keys are model ids, not display names, so tier comes from the
			// session's id rather than the catalog row.
			const model = found
				? {
						...found,
						tier: found.tier ?? (id ? tierFor(id) : undefined),
						minPlan: id ? liveMinPlan(id) : undefined,
					}
				: undefined;
			// Account block, a rule, then the model block: two different subjects,
			// and without the divider the rows read as one long list.
			return [
				...usage(),
				// Period, then the by-model table, then the rule and the active
				// model — the same order Zen/ARK draw. An empty map adds no rows.
				...cmdModelRows(cmdModels()),
				separator(),
				...modelRows(model, usageFor(id), session, fallbackName),
			];
		})();
		const vuseBlock = vuseRows(vuse());
		return vuseBlock.length ? [...rows, ...vuseBlock] : rows;
	});
}
