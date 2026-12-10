// Per-model usage for the sidebar, read from opencode's own message store.
// Every SQLite call runs on a worker thread (see usageDbWorker.ts).
import { homedir } from "node:os";
import { join } from "node:path";
import { OPENCODE_DB_FILE, OPENCODE_DIR } from "../constants/paths";
import type { ModelUsage } from "./rows";

export function usageDbPath(): string {
	if (process.env.OPENCODE_DB) return process.env.OPENCODE_DB;
	const base = process.env.XDG_DATA_HOME ?? join(homedir(), ".local", "share");
	return join(base, OPENCODE_DIR, OPENCODE_DB_FILE);
}

export function periodStart(
	usage: { periodStartAt?: number; periodEnd?: string },
	now = Date.now(),
): number {
	if (typeof usage.periodStartAt === "number") return usage.periodStartAt;
	const end = usage.periodEnd ? Date.parse(`${usage.periodEnd}T23:59:59`) : Number.NaN;
	if (!Number.isFinite(end)) return now - 30 * 24 * 60 * 60 * 1000;
	const start = new Date(end);
	start.setMonth(start.getMonth() - 1);
	return start.getTime();
}

function workerUrl(): URL {
	const isTs = import.meta.url.endsWith(".ts");
	return new URL(isTs ? "./usageDbWorker.ts" : "./usageDbWorker.js", import.meta.url);
}

let worker: Worker | null = null;
let seq = 0;
const pending = new Map<number, { resolve: (v: unknown) => void; reject: (e: unknown) => void }>();

function getWorker(): Worker {
	if (!worker) {
		worker = new Worker(workerUrl());
		worker.onmessage = (event: MessageEvent) => {
			const { id, result, error } = event.data as {
				id: number;
				result?: unknown;
				error?: string;
			};
			const p = pending.get(id);
			if (!p) return;
			pending.delete(id);
			if (error) p.reject(new Error(error));
			else p.resolve(result);
		};
	}
	return worker;
}

function call(op: string, args: unknown[]): Promise<unknown> {
	return new Promise((resolve, reject) => {
		const id = ++seq;
		pending.set(id, { resolve, reject });
		getWorker().postMessage({ id, op, args });
	});
}

export function loadModelUsage(
	modelID: string,
	sinceMs: number,
	path = usageDbPath(),
	sessionID?: string,
): Promise<ModelUsage | null> {
	return call("loadModelUsage", [
		modelID,
		sinceMs,
		path,
		sessionID,
	]) as Promise<ModelUsage | null>;
}

export function loadModelWindowStart(
	modelID: string,
	sinceMs: number,
	path = usageDbPath(),
): Promise<number | null> {
	return call("loadModelWindowStart", [modelID, sinceMs, path]) as Promise<number | null>;
}

export function loadSessionUsage(
	sessionID: string,
	path = usageDbPath(),
): Promise<ModelUsage | null> {
	return call("loadSessionUsage", [sessionID, path]) as Promise<ModelUsage | null>;
}
