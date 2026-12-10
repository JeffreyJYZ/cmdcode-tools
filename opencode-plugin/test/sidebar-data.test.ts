import { Database } from "bun:sqlite";
import { describe, expect, test } from "bun:test";
import { mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { SPAWN_OPTIONS } from "../src/constants/cli";
import {
	cmdModelsArgs,
	keepCmdModels,
	metaArgs,
	parseCmdModelsJson,
	parseMpcJson,
	parseUsageJson,
	requireSnapshot,
	zenArgs,
} from "../src/sidebar/data";
import { cmdModelRows } from "../src/sidebar/rows";
import {
	loadModelUsage,
	loadModelWindowStart,
	loadSessionUsage,
	periodStart,
} from "../src/sidebar/usageDb";

const USAGE = JSON.stringify({
	error: null,
	plan: "GOAT",
	monthlyCap: 70,
	monthlyCredits: 19.44,
	periodEnd: "2026-09-27",
	fiveHour: { cap: 14, exceeded: false, resetAt: 1790258372737, used: 1.17 },
	weekly: { cap: 35, exceeded: false, resetAt: 1790331314090, used: 12.43 },
	summary: { requests: 6296, cost: 46.31, tokensIn: 1, tokensOut: 2 },
});

describe("parseUsageJson", async () => {
	test("lifts the fields the sidebar needs", async () => {
		const usage = parseUsageJson(USAGE);
		expect(usage.plan).toBe("GOAT");
		expect(usage.monthlyCap).toBe(70);
		expect(usage.monthlyCredits).toBe(19.44);
		expect(usage.fiveHour?.cap).toBe(14);
		expect(usage.weekly?.used).toBe(12.43);
		expect(usage.requests).toBe(6296);
		expect(usage.cost).toBe(46.31);
	});
	test("tolerates a partial payload", async () => {
		expect(parseUsageJson("{}")).toEqual({
			plan: undefined,
			monthlyCap: undefined,
			monthlyCredits: undefined,
			fiveHour: undefined,
			weekly: undefined,
			periodEnd: undefined,
			requests: undefined,
			cost: undefined,
			error: undefined,
		});
	});
});

describe("requireSnapshot", async () => {
	// cmduse -1 --json exits 0 when the account API is unreachable and publishes
	// the defaults (plan "Free", no windows) beside `error`. Painting that over a
	// good snapshot is what made the Monthly row flash during an outage.
	test("rejects the errored defaults so the panel keeps its last snapshot", async () => {
		const usage = parseUsageJson(
			JSON.stringify({ error: "credits: transport error", plan: "Free" }),
		);
		expect(usage.error).toBe("credits: transport error");
		expect(() => requireSnapshot(usage)).toThrow("transport error");
	});

	test("passes a healthy snapshot through", async () => {
		expect(requireSnapshot(parseUsageJson(USAGE)).plan).toBe("GOAT");
	});

	test("a null error is not an error", async () => {
		expect(requireSnapshot(parseUsageJson(USAGE)).error).toBeUndefined();
	});

	test("a fixable reason passes through so the builder can name it", async () => {
		const usage = parseUsageJson(
			JSON.stringify({ error: "HTTP 401 api_key_expired", plan: "Free" }),
		);
		expect(requireSnapshot(usage)).toBe(usage);
		expect(usage.error).toBe("HTTP 401 api_key_expired");
	});
});

describe("cmduse model --json", async () => {
	// The real shape: models keyed by id, spend under `costUsd` (not `cost`).
	const MODEL_JSON = JSON.stringify({
		source: "local",
		since: null,
		models: {
			"deepseek/deepseek-v4.1-flash": {
				cacheRead: 4096,
				cacheWrite: 0,
				costUsd: 0.0044,
				requests: 1,
				tokensIn: 33234,
				tokensOut: 2,
			},
			"zai-org/GLM-5.2": {
				cacheRead: 7742976,
				cacheWrite: 0,
				costUsd: 15.72,
				requests: 142,
				tokensIn: 9637736,
				tokensOut: 49466,
			},
		},
	});

	test("lifts the per-model map from the documented contract", async () => {
		const models = parseCmdModelsJson(MODEL_JSON);
		expect(models.size).toBe(2);
		expect(models.get("zai-org/GLM-5.2")).toEqual({
			id: "zai-org/GLM-5.2",
			requests: 142,
			cost: 15.72,
		});
		expect(models.get("deepseek/deepseek-v4.1-flash")?.cost).toBe(0.0044);
	});

	test("an empty window yields an empty map — the builder then adds no table", async () => {
		// Verified on this machine: `--days 1` and `--days 7` both return `{}`.
		expect(parseCmdModelsJson(JSON.stringify({ source: "local", models: {} })).size).toBe(0);
		expect(cmdModelRows(parseCmdModelsJson(JSON.stringify({ models: {} })))).toEqual([]);
	});

	test("a malformed body reads as an empty map, never a fabricated table", async () => {
		expect(parseCmdModelsJson("not json").size).toBe(0);
		expect(parseCmdModelsJson("{}").size).toBe(0);
	});

	test("keeps the documented args and never adds a window flag", async () => {
		// The CLI's own period window is the one the account snapshot describes;
		// `--shape off` belongs to mpc, not here.
		expect(cmdModelsArgs()).toEqual(["model", "--json", "--plain"]);
	});

	test("a failed poll keeps the last good rows; a real answer wins", async () => {
		const last = parseCmdModelsJson(MODEL_JSON);
		const kept = keepCmdModels(undefined, last);
		expect(kept).toBe(last);
		expect(
			cmdModelRows(kept)
				.slice(1)
				.map((row) => row[1]),
		).toEqual(["$15.72", "$0"]);
		// A genuine answer — even an empty one meaning "no local turns" — wins:
		// the table drops out rather than showing yesterday's models.
		const empty = new Map();
		expect(keepCmdModels(empty, last)).toBe(empty);
		expect(cmdModelRows(keepCmdModels(empty, last))).toEqual([]);
	});
});

const MPC = JSON.stringify({
	plans: { cc: { label: "GOAT" } },
	rows: [
		{
			key: "deepseekv41flash",
			name: "DeepSeek V4.1 Flash",
			cc: {
				allowance: 60,
				pricing: {
					input: 0.15,
					output: 0.6,
					cacheRead: 0.003,
					cacheWrite: null,
				},
				ability: 39.5,
				tps: 237,
				deal: { badge: "-98%", ends: "Ends September 30, 2026" },
			},
			oc: {
				provider: "oc-go",
				plan: "Go",
				allowance: 60,
				pricing: { input: 0.1, output: 0.2, cacheRead: 0.002 },
				ability: 48,
				tps: 120,
			},
		},
		{
			key: "opencodeonly",
			name: "Some OC Model",
			oc: {
				provider: "oc-go",
				plan: "Go",
				allowance: 60,
				pricing: { input: 0.1, output: 0.2, cacheRead: 0.002 },
				ability: 48,
				tps: 120,
			},
		},
		{ key: "neitherside", name: "Neither Side" },
	],
});

describe("parseMpcJson", async () => {
	test("maps the CommandCode side and the OpenCode side of the same row", async () => {
		const meta = parseMpcJson(MPC);
		const entry = meta.get("deepseekv41flash");
		expect(entry?.allowance).toBe(60);
		expect(entry?.intelligence).toBe(39.5);
		expect(entry?.tps).toBe(237);
		expect(entry?.rates?.cacheRead).toBe(0.003);
		expect(entry?.tier).toBeUndefined(); // tier is resolved from the model id at render
		// The Go/Zen panel reads the other side of the same catalog row.
		expect(entry?.deal).toEqual({
			badge: "-98%",
			ends: "Ends September 30, 2026",
		});
		expect(entry?.oc).toEqual({
			provider: "oc-go",
			plan: "Go",
			allowance: 60,
			rates: { input: 0.1, output: 0.2, cacheRead: 0.002 },
			ability: 48,
			tps: 120,
		});
	});
	test("keeps a row with only an OpenCode side, drops one with neither", async () => {
		const meta = parseMpcJson(MPC);
		const names = [...meta.values()].map((m) => m.name);
		expect(names).toContain("Some OC Model");
		expect(meta.get("someocmodel")?.oc?.allowance).toBe(60);
		expect(meta.get("someocmodel")?.allowance).toBeUndefined();
		expect(names).not.toContain("Neither Side");
	});

	test("keeps the `free` flag on both sides so a zero allowance is read as unbounded", async () => {
		// mpc marks a free/unbounded row free and gives it allowance 0; without
		// the flag the panel cannot tell that from an empty $0 budget.
		const meta = parseMpcJson(
			JSON.stringify({
				rows: [
					{
						key: "step5preview",
						name: "Step 5 Preview",
						cc: { allowance: 20, free: false },
						oc: { allowance: 0, free: true },
					},
					{
						key: "ccfree",
						name: "CC Free",
						cc: { allowance: 0, free: true },
						oc: { allowance: 60, free: false },
					},
				],
			}),
		);
		expect(meta.get("step5preview")?.free).toBeUndefined();
		expect(meta.get("step5preview")?.oc?.free).toBe(true);
		expect(meta.get("ccfree")?.free).toBe(true);
		expect(meta.get("ccfree")?.oc?.free).toBeUndefined();
	});
});

describe("CLI args", async () => {
	test("ocuse is asked for the selected Go plan", async () => {
		expect(zenArgs("go")).toEqual(["-1", "--json", "--plan", "go"]);
		expect(zenArgs("go-plus")).toEqual(["-1", "--json", "--plan", "go-plus"]);
	});

	test("mpc keeps `--shape off` and takes the plan", async () => {
		// `--shape off` is the recursion break (mpc -> reqshape -> mpc); it must
		// survive alongside the plan flag.
		expect(metaArgs("go")).toEqual(["--json", "--shape", "off", "--oc-plan", "go"]);
		expect(metaArgs("go-plus")).toEqual(["--json", "--shape", "off", "--oc-plan", "go-plus"]);
	});
});

test("parseMpcJson keeps the mpc key and a local key for lookup", async () => {
	const meta = parseMpcJson(
		JSON.stringify({
			rows: [
				{
					key: "tencenthy3",
					name: "Tencent Hy3",
					cc: {
						allowance: 70,
						pricing: {
							input: 0.14,
							output: 0.58,
							cacheRead: 0.035,
						},
					},
				},
			],
		}),
	);
	const tencent = meta.get("tencenthy3");
	expect(tencent).toBeDefined();
	expect(tencent).toBe(meta.get("tencenthy3"));
});

// Regression: cmduse's snapshot() writes a "fetching usage…" spinner directly
// to /dev/tty, so without `detached` (no controlling terminal) it overpaints
// the opencode TUI prompt on every poll.
test("spawns cmduse with no controlling terminal", async () => {
	expect(SPAWN_OPTIONS.detached).toBe(true);
});

/** Minimal stand-in for opencode's `message` store. */
function fixtureDb(): string {
	const path = join(mkdtempSync(join(tmpdir(), "cc-usage-")), "opencode.db");
	const db = new Database(path);
	db.run("CREATE TABLE message (data TEXT, time_created INTEGER)");
	const row = (data: object, at: number) =>
		db.run("INSERT INTO message VALUES (?, ?)", [JSON.stringify(data), at]);
	const model = "deepseek/deepseek-v4.1-flash";
	const now = Date.now();
	row({ role: "assistant", modelID: model, tokens: { input: 1 }, cost: 0.5 }, now - 1_000);
	row({ role: "assistant", modelID: model, tokens: { input: 1 }, cost: 1.25 }, now - 2_000);
	row(
		{
			role: "assistant",
			modelID: "other/model",
			tokens: { input: 1 },
			cost: 9,
		},
		now - 1_000,
	);
	row({ role: "user", modelID: model, tokens: { input: 1 }, cost: 3 }, now - 1_000);
	row(
		{ role: "assistant", modelID: model, tokens: { input: 1 }, cost: 5 },
		now - 40 * 86_400_000,
	);
	db.close();
	return path;
}

/** v2-store mirror of fixtureDb(): same rows, v2 schema. */
function dbV2With(): string {
	const path = join(mkdtempSync(join(tmpdir(), "cc-v2with-")), "opencode.db");
	const db = new Database(path);
	db.run(
		"CREATE TABLE session_message (id TEXT, session_id TEXT, type TEXT, time_created INTEGER, data TEXT)",
	);
	const now = Date.now();
	const model = "deepseek/deepseek-v4.1-flash";
	const ins = (id: string, type: string, data: object, at: number) =>
		db.run("INSERT INTO session_message VALUES (?, ?, ?, ?, ?)", [
			id,
			"ses_x",
			type,
			at,
			JSON.stringify(data),
		]);
	ins("m1", "assistant", { model: { id: model }, cost: 0.5 }, now - 1_000);
	ins("m2", "assistant", { model: { id: model }, cost: 1.25 }, now - 2_000);
	ins("m3", "assistant", { model: { id: "other/model" }, cost: 9 }, now - 1_000);
	ins("m4", "user", { model: { id: model }, cost: 3 }, now - 1_000);
	ins("m5", "assistant", { model: { id: model }, cost: 5 }, now - 40 * 86_400_000);
	db.close();
	return path;
}

describe("loadModelUsage", async () => {
	test("sums the window for one model only", async () => {
		const path = fixtureDb();
		const week = Date.now() - 7 * 86_400_000;
		expect(await loadModelUsage("deepseek/deepseek-v4.1-flash", week, path)).toEqual({
			requests: 2,
			cost: 1.75,
		});
		// the vendored id and the bare one share a canonical key
		expect((await loadModelUsage("deepseek-v4.1-flash", week, path))?.requests).toBe(2);
	});
	test("returns null without a store", async () => {
		expect(
			await loadModelUsage("deepseek/deepseek-v4.1-flash", 0, "/nope/missing.db"),
		).toBeNull();
	});

	test("sums the window for one model only (v2 store)", async () => {
		const path = dbV2With();
		const week = Date.now() - 7 * 86_400_000;
		expect(await loadModelUsage("deepseek/deepseek-v4.1-flash", week, path)).toEqual({
			requests: 2,
			cost: 1.75,
		});
		expect((await loadModelUsage("deepseek-v4.1-flash", week, path))?.requests).toBe(2);
	});
});

describe("loadSessionUsage", async () => {
	test("counts one session, once per message id", async () => {
		const dir = mkdtempSync(join(tmpdir(), "cc-session-"));
		const path = join(dir, "opencode.db");
		const db = new Database(path);
		db.run("CREATE TABLE message (id TEXT, session_id TEXT, data TEXT, time_created INTEGER)");
		const row = (id: string, session: string, data: object) =>
			db.run("INSERT INTO message VALUES (?, ?, ?, ?)", [
				id,
				session,
				JSON.stringify(data),
				Date.now(),
			]);
		row("m1", "ses_a", {
			role: "assistant",
			modelID: "x/y",
			tokens: { input: 1 },
			cost: 0.5,
		});
		row("m2", "ses_a", {
			role: "assistant",
			modelID: "x/y",
			tokens: { input: 1 },
			cost: 1.25,
		});
		// Same id again: opencode rewrites message rows in place, and a rewrite
		// must not count twice.
		row("m2", "ses_a", {
			role: "assistant",
			modelID: "x/y",
			tokens: { input: 1 },
			cost: 1.25,
		});
		row("m3", "ses_b", {
			role: "assistant",
			modelID: "x/y",
			tokens: { input: 1 },
			cost: 9,
		});
		row("m4", "ses_a", { role: "user", tokens: { input: 1 }, cost: 3 });
		db.close();

		expect(await loadSessionUsage("ses_a", path)).toEqual({
			requests: 2,
			cost: 1.75,
		});
		expect(await loadSessionUsage("ses_b", path)).toEqual({
			requests: 1,
			cost: 9,
		});
	});

	test("returns null without a store", async () => {
		expect(await loadSessionUsage("ses_a", "/nope/missing.db")).toBeNull();
	});
});

/**
 * opencode v2's store: messages in `session_message` (with a model ref per
 * assistant turn) and per-session totals as columns in `session_v2`.
 */
function v2Db(): string {
	const dir = mkdtempSync(join(tmpdir(), "cc-v2-"));
	const path = join(dir, "opencode.db");
	const db = new Database(path);
	db.run("CREATE TABLE session_v2 (id TEXT, cost REAL)");
	db.run(
		"CREATE TABLE session_message (id TEXT, session_id TEXT, type TEXT, time_created INTEGER, data TEXT)",
	);
	db.run("INSERT INTO session_v2 VALUES (?, ?)", ["ses_a", 3.5]);
	const insert = (id: string, session: string, type: string, at: number, data: object) =>
		db.run("INSERT INTO session_message VALUES (?, ?, ?, ?, ?)", [
			id,
			session,
			type,
			at,
			JSON.stringify(data),
		]);
	const now = Date.now();
	insert("u1", "ses_a", "user", now, { text: "hi" });
	insert("m1", "ses_a", "assistant", now - 1_000, {
		model: { id: "deepseek/deepseek-v4.1-flash" },
	});
	// The same model under its bare spelling: canonical keys must agree.
	insert("m2", "ses_a", "assistant", now - 2_000, {
		model: { id: "deepseek-v4.1-flash" },
	});
	insert("m3", "ses_a", "assistant", now - 1_000, {
		model: { id: "kimi-k2.7" },
	});
	// Another session on the same model: the period figure is account-wide.
	insert("m4", "ses_b", "assistant", now - 1_000, {
		model: { id: "deepseek/deepseek-v4.1-flash" },
	});
	insert("old", "ses_a", "assistant", now - 40 * 86_400_000, {
		model: { id: "deepseek/deepseek-v4.1-flash" },
	});
	db.close();
	return path;
}

describe("v2 store (session_message + session_v2)", async () => {
	test("session totals come from session_v2, requests from assistant turns", async () => {
		// Every assistant turn of the conversation counts, however old: the row
		// describes the session, not the billing period.
		expect(await loadSessionUsage("ses_a", v2Db())).toEqual({
			requests: 4,
			cost: 3.5,
		});
		expect(await loadSessionUsage("ses_b", v2Db())).toEqual({
			requests: 1,
			cost: 0,
		});
	});

	test("per-model requests match on the canonical key, period-wide", async () => {
		const day = Date.now() - 86_400_000;
		// m1 + m4 (same model, two sessions) + m2 through its bare spelling.
		expect(await loadModelUsage("deepseek-v4.1-flash", day, v2Db())).toEqual({
			requests: 3,
			cost: 0,
		});
		// The 40-day-old turn is outside the window.
		expect((await loadModelUsage("deepseek/deepseek-v4.1-flash", day, v2Db()))?.requests).toBe(
			3,
		);
		expect((await loadModelUsage("kimi-k2.7", day, v2Db()))?.requests).toBe(1);
	});

	test("scoped to a session, the window is that conversation", async () => {
		// What the panel shows beside the session's own row: this model's share of
		// this conversation, so the two figures are comparable. A session scope
		// ignores the period, including the 40-day-old turn.
		const path = v2Db();
		expect(await loadModelUsage("deepseek-v4.1-flash", 0, path, "ses_a")).toEqual({
			requests: 3,
			cost: 0,
		});
		expect((await loadModelUsage("kimi-k2.7", 0, path, "ses_a"))?.requests).toBe(1);
		expect((await loadModelUsage("deepseek-v4.1-flash", 0, path, "ses_b"))?.requests).toBe(1);
	});
});

/** A legacy store with assistant turns at explicit epochs, for the window scan. */
function windowDb(
	rows: Array<{ id?: string; modelID: string; at: number; role?: string }>,
): string {
	const dir = mkdtempSync(join(tmpdir(), "cc-window-"));
	const path = join(dir, "opencode.db");
	const db = new Database(path);
	db.run("CREATE TABLE message (data TEXT, time_created INTEGER)");
	for (const row of rows) {
		db.run("INSERT INTO message VALUES (?, ?)", [
			JSON.stringify({
				role: row.role ?? "assistant",
				modelID: row.modelID,
				tokens: { input: 1 },
				cost: 0.1,
			}),
			row.at,
		]);
	}
	db.close();
	return path;
}

/** A v2 store with assistant turns at explicit epochs. */
function windowV2Db(rows: Array<{ model: string; at: number; type?: string }>): string {
	const dir = mkdtempSync(join(tmpdir(), "cc-window-v2-"));
	const path = join(dir, "opencode.db");
	const db = new Database(path);
	db.run(
		"CREATE TABLE session_message (id TEXT, session_id TEXT, type TEXT, time_created INTEGER, data TEXT)",
	);
	rows.forEach((row, i) => {
		db.run("INSERT INTO session_message VALUES (?, ?, ?, ?, ?)", [
			`m${i}`,
			"ses_a",
			row.type ?? "assistant",
			row.at,
			JSON.stringify({ model: { id: row.model } }),
		]);
	});
	db.close();
	return path;
}

describe("loadModelWindowStart", async () => {
	test("returns the oldest in-window turn for one model", async () => {
		const now = Date.now();
		const path = windowDb([
			{ modelID: "deepseek/deepseek-v4.1-flash", at: now - 3_600_000 },
			// 6h ago: inside the week, outside the 5-hour window.
			{ modelID: "deepseek-v4.1-flash", at: now - 6 * 3_600_000 },
			{ modelID: "other/model", at: now - 2 * 3_600_000 },
			// A month ago: outside both rolling windows.
			{ modelID: "deepseek-v4.1-flash", at: now - 40 * 86_400_000 },
		]);
		// The two spellings share a canonical key, so both turns count.
		expect(await loadModelWindowStart("deepseek-v4.1-flash", now - 5 * 3_600_000, path)).toBe(
			now - 3_600_000,
		);
		expect(await loadModelWindowStart("deepseek-v4.1-flash", now - 7 * 86_400_000, path)).toBe(
			now - 6 * 3_600_000,
		);
	});

	test("null when the model has no turn in the window", async () => {
		const now = Date.now();
		const path = windowDb([{ modelID: "deepseek-v4.1-flash", at: now - 3_600_000 }]);
		expect(await loadModelWindowStart("kimi-k2.7", now - 7 * 86_400_000, path)).toBeNull();
		// A bound at `now` excludes the turn one hour old.
		expect(await loadModelWindowStart("deepseek-v4.1-flash", now, path)).toBeNull();
	});

	test("ignores non-assistant turns", async () => {
		const now = Date.now();
		const path = windowDb([
			{ modelID: "deepseek-v4.1-flash", at: now - 2_000, role: "user" },
			{ modelID: "deepseek-v4.1-flash", at: now - 3_600_000 },
		]);
		expect(await loadModelWindowStart("deepseek-v4.1-flash", now - 5 * 3_600_000, path)).toBe(
			now - 3_600_000,
		);
	});

	test("reads the v2 store, grouping by model key", async () => {
		const now = Date.now();
		const path = windowV2Db([
			{ model: "deepseek/deepseek-v4.1-flash", at: now - 3_600_000 },
			{ model: "deepseek-v4.1-flash", at: now - 6 * 3_600_000 },
			{ model: "kimi-k2.7", at: now - 1_000 },
			{ model: "deepseek-v4.1-flash", at: now - 40 * 86_400_000 },
			{ model: "deepseek-v4.1-flash", at: now - 500, type: "user" },
		]);
		expect(await loadModelWindowStart("deepseek-v4.1-flash", now - 5 * 3_600_000, path)).toBe(
			now - 3_600_000,
		);
		expect(await loadModelWindowStart("deepseek-v4.1-flash", now - 7 * 86_400_000, path)).toBe(
			now - 6 * 3_600_000,
		);
		expect(await loadModelWindowStart("missing/model", now - 7 * 86_400_000, path)).toBeNull();
	});

	test("returns null without a store", async () => {
		expect(await loadModelWindowStart("deepseek-v4.1-flash", 0, "/nope/missing.db")).toBeNull();
	});
});

describe("periodStart", async () => {
	const now = Date.UTC(2026, 8, 24);
	test("uses the published period start when cmduse sends one", async () => {
		const startAt = Date.UTC(2026, 7, 27, 12, 23);
		expect(periodStart({ periodStartAt: startAt, periodEnd: "2026-09-27" }, now)).toBe(startAt);
	});
	test("takes the period end one calendar month back without one", async () => {
		expect(
			new Date(periodStart({ periodEnd: "2026-09-27" }, now)).toISOString().slice(0, 10),
		).toBe("2026-08-27");
	});
	test("falls back to 30 days", async () => {
		expect(periodStart({}, now)).toBe(now - 30 * 86_400_000);
	});
});
