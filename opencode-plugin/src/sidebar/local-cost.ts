// Local cost rows, memoised so the panel's poll never pays for the scan.
import { FIVE_HOUR_SECS, WEEKLY_SECS } from "../constants/sidebar";
import { loadPrefs } from "./prefs";
import type { ModelUsage } from "./rows";
import { loadModelUsage, loadModelWindowStart, loadSessionUsage, usageDbPath } from "./usageDb";
import type { ZenWindowStarts } from "./zen";

interface Slot<T> {
	at: number;
	value: T | undefined;
	promise: Promise<T | undefined> | undefined;
}

function memoize<T>() {
	const slots = new Map<string, Slot<T>>();
	return {
		async read(
			key: string,
			costMs: number,
			now: number,
			scan: () => T | undefined | Promise<T | undefined>,
		): Promise<T | undefined> {
			const existing = slots.get(key);
			if (existing && now - existing.at < costMs) {
				if (existing.promise) return existing.promise;
				return existing.value;
			}
			const slot: Slot<T> = {
				at: existing?.at ?? now,
				value: existing?.value,
				promise: undefined,
			};
			slots.set(key, slot);
			const promise = (async () => {
				try {
					const value = await scan();
					slot.value = value;
					slot.at = Date.now();
					return value;
				} catch {
					slot.at = Date.now();
					return slot.value;
				} finally {
					slot.promise = undefined;
				}
			})();
			slot.promise = promise;
			return promise;
		},
		clear(): void {
			slots.clear();
		},
	};
}

const sessionMemo = memoize<ModelUsage>();
const modelMemo = memoize<ModelUsage>();
const windowsMemo = memoize<ZenWindowStarts>();

export function resetLocalCost(): void {
	sessionMemo.clear();
	modelMemo.clear();
	windowsMemo.clear();
}

export async function sessionCost(
	sessionID: string | undefined,
	now = Date.now(),
): Promise<ModelUsage | undefined> {
	const prefs = loadPrefs();
	if (prefs.cost === "off" || !sessionID) return undefined;
	return sessionMemo.read(sessionID, prefs.costMs, now, async () => {
		const result = await loadSessionUsage(sessionID, usageDbPath());
		if (result === null) throw new Error("no store");
		return result;
	});
}

export async function modelCost(
	modelID: string | undefined,
	sessionID: string | undefined,
	now = Date.now(),
): Promise<ModelUsage | undefined> {
	const prefs = loadPrefs();
	if (prefs.cost === "off" || !modelID || !sessionID) return undefined;
	return modelMemo.read(`${sessionID}\u0000${modelID}`, prefs.costMs, now, async () => {
		const result = await loadModelUsage(modelID, 0, usageDbPath(), sessionID);
		if (result === null) throw new Error("no store");
		return result;
	});
}

export async function modelWindows(
	modelID: string | undefined,
	now = Date.now(),
): Promise<ZenWindowStarts | undefined> {
	const prefs = loadPrefs();
	if (prefs.cost !== "window" || !modelID) return undefined;
	return windowsMemo.read(modelID, prefs.costMs, now, async () => {
		return {
			fiveHour:
				(await loadModelWindowStart(modelID, now - FIVE_HOUR_SECS * 1000, usageDbPath())) ??
				undefined,
			weekly:
				(await loadModelWindowStart(modelID, now - WEEKLY_SECS * 1000, usageDbPath())) ??
				undefined,
		};
	});
}
