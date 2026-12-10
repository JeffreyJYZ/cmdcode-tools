// Worker that owns every SQLite read for the sidebar. Runs on a separate
// thread so the TUI host (opencode v2.5.1 kills it after 1000 ms of silence)
// never blocks on bun:sqlite. The host sends a request and reads a result.
import { Database } from "bun:sqlite";
import { homedir } from "node:os";
import { join } from "node:path";
import { OPENCODE_DB_FILE, OPENCODE_DIR } from "../constants/paths";
import { modelKey } from "./rows";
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

interface AssistantData {
	role?: string;
	cost?: number;
	modelID?: string;
	tokens?: unknown;
}

function usage(value: unknown): number {
	return typeof value === "number" && Number.isFinite(value) ? value : 0;
}

function hasV2(db: Database): boolean {
	const row = db
		.query(
			"SELECT 1 AS found FROM sqlite_master WHERE type = 'table' AND name = 'session_message'",
		)
		.get();
	return Boolean(row);
}

export function loadModelUsage(
	modelID: string,
	sinceMs: number,
	path = usageDbPath(),
	sessionID?: string,
): ModelUsage | null {
	let db: Database;
	try {
		db = new Database(path, { readonly: true });
	} catch {
		return null;
	}
	try {
		if (hasV2(db)) {
			const rows = db
				.query(
					`SELECT json_extract(data, '$.model.id') AS model,
					        count(*) AS c,
					        coalesce(sum(json_extract(data, '$.cost')), 0) AS cost
					 FROM session_message
					 WHERE type = 'assistant'
					   ${sessionID ? "AND session_id = ?" : "AND time_created >= ?"}
					 GROUP BY model`,
				)
				.all(sessionID ?? sinceMs) as Array<{
				model: string | null;
				c: number;
				cost: number;
			}>;
			const key = modelKey(modelID);
			let requests = 0;
			let cost = 0;
			for (const row of rows) {
				if (row.model && modelKey(row.model) === key) {
					requests += row.c;
					cost += row.cost;
				}
			}
			return { requests, cost };
		}
		const rows = db
			.query(
				`SELECT data, time_created FROM message
				 WHERE data LIKE '%"tokens"%'
				   ${sessionID ? "AND session_id = ?" : "AND time_created >= ?"}`,
			)
			.all(sessionID ?? sinceMs) as Array<{
			data: string;
			time_created: number;
		}>;
		const key = modelKey(modelID);
		const seen = new Set<string>();
		let requests = 0;
		let cost = 0;
		for (const row of rows) {
			let data: AssistantData;
			try {
				data = JSON.parse(row.data) as AssistantData;
			} catch {
				continue;
			}
			if (data.role !== "assistant" || !data.modelID || !data.tokens) continue;
			if (modelKey(data.modelID) !== key) continue;
			const id = `${data.modelID}@${row.time_created}`;
			if (seen.has(id)) continue;
			seen.add(id);
			requests += 1;
			cost += usage(data.cost);
		}
		return { requests, cost };
	} catch {
		return null;
	} finally {
		db.close();
	}
}

export function loadModelWindowStart(
	modelID: string,
	sinceMs: number,
	path = usageDbPath(),
): number | null {
	let db: Database;
	try {
		db = new Database(path, { readonly: true });
	} catch {
		return null;
	}
	try {
		const key = modelKey(modelID);
		if (hasV2(db)) {
			const rows = db
				.query(
					`SELECT json_extract(data, '$.model.id') AS model,
					        min(time_created) AS start
					 FROM session_message
					 WHERE type = 'assistant' AND time_created >= ?
					 GROUP BY model`,
				)
				.all(sinceMs) as Array<{ model: string | null; start: number }>;
			for (const row of rows) {
				if (row.model && modelKey(row.model) === key) return row.start;
			}
			return null;
		}
		const rows = db
			.query(
				`SELECT data, time_created FROM message
				 WHERE data LIKE '%"tokens"%' AND time_created >= ?`,
			)
			.all(sinceMs) as Array<{ data: string; time_created: number }>;
		let oldest: number | null = null;
		for (const row of rows) {
			let data: AssistantData;
			try {
				data = JSON.parse(row.data) as AssistantData;
			} catch {
				continue;
			}
			if (data.role !== "assistant" || !data.tokens || !data.modelID) continue;
			if (modelKey(data.modelID) !== key) continue;
			if (oldest === null || row.time_created < oldest) oldest = row.time_created;
		}
		return oldest;
	} catch {
		return null;
	} finally {
		db.close();
	}
}

export function loadSessionUsage(sessionID: string, path = usageDbPath()): ModelUsage | null {
	let db: Database;
	try {
		db = new Database(path, { readonly: true });
	} catch {
		return null;
	}
	try {
		if (hasV2(db)) {
			const totals = db.query("SELECT cost FROM session_v2 WHERE id = ?").get(sessionID) as {
				cost?: number;
			} | null;
			const counted = db
				.query(
					"SELECT count(*) AS c FROM session_message WHERE session_id = ? AND type = 'assistant'",
				)
				.get(sessionID) as { c: number };
			return {
				requests: counted.c,
				cost: typeof totals?.cost === "number" ? totals.cost : 0,
			};
		}
		const rows = db
			.query(
				`SELECT id, data FROM message
				 WHERE session_id = ? AND data LIKE '%"tokens"%'`,
			)
			.all(sessionID) as Array<{ id: string; data: string }>;
		const seen = new Set<string>();
		let requests = 0;
		let cost = 0;
		for (const row of rows) {
			if (seen.has(row.id)) continue;
			seen.add(row.id);
			let data: AssistantData;
			try {
				data = JSON.parse(row.data) as AssistantData;
			} catch {
				continue;
			}
			if (data.role !== "assistant" || !data.tokens) continue;
			requests += 1;
			cost += usage(data.cost);
		}
		return { requests, cost };
	} catch {
		return null;
	} finally {
		db.close();
	}
}

// Worker message loop.
self.onmessage = (event: MessageEvent) => {
	const { id, op, args } = event.data as { id: number; op: string; args: unknown[] };
	try {
		let result: unknown = null;
		if (op === "loadModelUsage") {
			result = loadModelUsage(
				args[0] as string,
				args[1] as number,
				args[2] as string | undefined,
				args[3] as string | undefined,
			);
		} else if (op === "loadModelWindowStart") {
			result = loadModelWindowStart(
				args[0] as string,
				args[1] as number,
				args[2] as string | undefined,
			);
		} else if (op === "loadSessionUsage") {
			result = loadSessionUsage(args[0] as string, args[1] as string | undefined);
		}
		self.postMessage({ id, result });
	} catch (error) {
		self.postMessage({ id, error: String(error) });
	}
};
