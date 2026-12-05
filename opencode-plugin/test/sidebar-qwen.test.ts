import { describe, expect, test } from "bun:test";
import { ROW_WIDTH } from "../src/constants/sidebar";
import { parseQwenJson, qwenRows } from "../src/sidebar/qwen";
import { rowWidth } from "../src/sidebar/rows";

/** A snapshot in `quse -1 --json`'s shape: the server metered, one model. */
const withMeter = () =>
	JSON.stringify({
		source: "qwencloud",
		plan: "essential",
		planName: "Essential",
		periodStart: 1796215316000,
		periodStartAt: 1796215316000,
		periodEndAt: 1798905600000,
		periodEnd: "2027-01-02",
		credits: { used: 1_495.54, total: 45_000, perUsd: 400 },
		usd: { used: 3.74, cap: 112.5, source: "server" },
		meter: {
			usedPct: 3.32,
			remainingPct: 96.68,
			status: "active",
			resetAt: 1798905600000,
			tier: "essential",
			tierName: "Essential",
		},
		meterError: null,
		meterSource: "server",
		summary: { turns: 255, tokens: 70_074_106, source: "local" },
		usdUpperBound: {
			used: 21.15,
			credits: 8_461.7,
			label: "upper bound (cache at input rate)",
			conservative: true,
			source: "local estimate",
		},
		planCost: { listUsd: 16, promoUsd: 10, usageValue: 112.5 },
		models: [
			{
				id: "deepseek-v4.1-flash-1017",
				turns: 255,
				tokens: 70_074_106,
				usd: 21.15,
				credits: 8_461.7,
				cacheWrite: null,
			},
		],
	});

describe("parseQwenJson", () => {
	test("reads the meter, the tier quota and the model row", () => {
		const usage = parseQwenJson(withMeter());
		expect(usage.plan).toBe("essential");
		expect(usage.credits).toEqual({ used: 1_495.54, total: 45_000 });
		expect(usage.usd).toEqual({ used: 3.74, cap: 112.5, source: "server" });
		expect(usage.meter?.usedPct).toBe(3.32);
		expect(usage.models.get("deepseek-v4.1-flash-1017")?.credits).toBe(8_461.7);
	});

	test("malformed input reads as an empty snapshot, never a fabricated plan", () => {
		const usage = parseQwenJson("{not json");
		expect(usage.plan).toBe("essential");
		expect(usage.meter).toBeUndefined();
		expect(usage.models.size).toBe(0);
	});

	test("a null tier quota stays absent, never 0", () => {
		// No known tier means no denominator; `0` would claim an empty plan.
		const body = JSON.parse(withMeter()) as Record<string, unknown>;
		body.credits = { used: null, total: null, perUsd: 400 };
		const usage = parseQwenJson(JSON.stringify(body));
		expect(usage.credits.total).toBeUndefined();
		expect(usage.credits.used).toBeUndefined();
	});

	test("a null cache write is not turned into 0", () => {
		const usage = parseQwenJson(withMeter());
		const raw = JSON.parse(withMeter()) as { models: Array<Record<string, unknown>> };
		expect(raw.models[0]?.cacheWrite).toBeNull();
		// The builder never reads cacheWrite at all, so it cannot print a
		// `cache write 0` row; the only "cache" on screen is the upper bound's
		// own note, which describes how cache READS were priced.
		const flat = qwenRows(usage, undefined)
			.map((row) => row[1])
			.join("\n");
		expect(flat).not.toContain("cache write");
		expect(flat).not.toContain("$0.00");
	});
});

describe("qwenRows", () => {
	test("one monthly row: the server's share over the tier quota", () => {
		const rows = qwenRows(parseQwenJson(withMeter()), "deepseek-v4.1-flash-1017");
		const monthly = rows.find((row) => row[0] === "Monthly");
		expect(monthly?.[1]).toContain("1.5K/45K");
		expect(monthly?.[1]).toContain("3.3%");
		// No 5-hour or weekly row exists on this plan, so none is drawn.
		expect(rows.some((row) => row[0] === "5-hour")).toBe(false);
		expect(rows.some((row) => row[0] === "Weekly")).toBe(false);
	});

	test("3.3% of the month is never LIMIT EXCEEDED", () => {
		// The defect this pins: `meter.status !== "ok"` read this plan's own
		// healthy word (`active`) as a failure, so a 3% month printed
		// `LIMIT EXCEEDED` every day. Only the percentage may earn it.
		const rows = qwenRows(parseQwenJson(withMeter()), undefined);
		expect(rows.map((row) => row[1]).join("\n")).not.toContain("EXCEEDED");
		expect(rows.find((row) => row[0] === "Monthly")?.[2]).not.toBe("crit");
	});

	test("the label appears only once the server's share reaches 100", () => {
		const at = (usedPct: number) => {
			const body = JSON.parse(withMeter()) as Record<string, unknown>;
			(body.meter as Record<string, unknown>).usedPct = usedPct;
			return qwenRows(parseQwenJson(JSON.stringify(body)), undefined);
		};
		expect(at(99.9).some((row) => row[1].includes("EXCEEDED"))).toBe(false);
		expect(at(100).some((row) => row[1].includes("LIMIT EXCEEDED"))).toBe(true);
		expect(at(104.2).some((row) => row[1].includes("LIMIT EXCEEDED"))).toBe(true);
		// The near-limit month is carried by the row's own tone, never by words
		// that mean over the quota.
		const near = at(94);
		expect(near.some((row) => row[1].includes("EXCEEDED"))).toBe(false);
		expect(near.find((row) => row[0] === "Monthly")?.[2]).toBe("crit");
	});

	test("a vendor-cut plan is its own sentence, not a reached quota", () => {
		const body = JSON.parse(withMeter()) as Record<string, unknown>;
		(body.meter as Record<string, unknown>).status = "suspended";
		const rows = qwenRows(parseQwenJson(JSON.stringify(body)), undefined);
		expect(rows.some((row) => row[1].includes("EXCEEDED"))).toBe(false);
		expect(rows.some((row) => row[1] === "plan suspended")).toBe(true);
	});

	test("the local upper bound is subordinate to the server's figure", () => {
		const rows = qwenRows(parseQwenJson(withMeter()), undefined);
		const flat = rows.map((row) => row[1]).join("\n");
		expect(flat).toContain("$3.74 of $112.50");
		// Labelled before any number, and its ratio stated, so the biggest figure
		// in the block cannot read as a rival measurement.
		expect(flat).toContain("upper bound (cache at input)");
		expect(flat).toContain("5.7× server · $21.15");
		const labelRow = rows.find((row) => row[1].startsWith("upper bound"));
		expect(labelRow?.[1]).not.toContain("$");
		expect(rows.some((row) => row[1].includes("$3.74") && row[1].includes("$21.15"))).toBe(
			false,
		);
		// It sits below the server's line, never above it.
		const server = rows.findIndex((row) => row[1].includes("$3.74"));
		const bound = rows.findIndex((row) => row[1].startsWith("upper bound"));
		expect(bound).toBeGreaterThan(server);
	});

	test("the plan's own cost is labelled as what was paid", () => {
		const rows = qwenRows(parseQwenJson(withMeter()), undefined);
		expect(rows.some((row) => row[1] === "paid $10 (list $16)")).toBe(true);
	});

	test("absent usage renders no rows rather than zeros", () => {
		// A missing `quse`, or an unauthenticated one, must show nothing — never a
		// plan at 0% of a zero-credit quota.
		expect(qwenRows(undefined, "deepseek-v4.1-flash-1017")).toEqual([]);
	});

	test("a null quota prints no monthly row at all, even with a meter", () => {
		// Without a known tier there is no denominator: a share against an invented
		// 100 would read as a real measurement of a quota this build does not know.
		const body = JSON.parse(withMeter()) as Record<string, unknown>;
		body.credits = { used: null, total: null };
		const rows = qwenRows(parseQwenJson(JSON.stringify(body)), undefined);
		expect(rows.some((row) => row[0] === "Monthly")).toBe(false);
		expect(rows.some((row) => row[1].includes("EXCEEDED"))).toBe(false);
	});

	test("an expired login names the fix without truncation", () => {
		const body = JSON.parse(withMeter()) as Record<string, unknown>;
		body.meter = null;
		body.credits = { used: null, total: null };
		body.usd = undefined;
		body.meterError =
			"not logged in to Qwen Cloud (Token expired. Run: qwencloud login); run `qwencloud auth login`";
		const rows = qwenRows(parseQwenJson(JSON.stringify(body)), undefined);
		const row = rows.find((r) => r[2] === "warn");
		expect(row).toBeDefined();
		expect(row?.[1]).not.toContain("…");
		expect(row?.[1]).toContain("qwencloud login");
	});
	test("a plan with no server meter draws no monthly row and no zeros", () => {
		const body = JSON.parse(withMeter()) as Record<string, unknown>;
		body.meter = null;
		body.credits = { used: null, total: null };
		body.usd = undefined;
		body.meterError = "qwencloud CLI not found on PATH";
		const rows = qwenRows(parseQwenJson(JSON.stringify(body)), undefined);
		expect(rows.some((row) => row[0] === "Monthly")).toBe(false);
		// The count line stays (it is local and real), but carries no `0%`.
		expect(rows.some((row) => row[1].includes("0.0%"))).toBe(false);
		// The actionable reason is named.
		expect(rows.some((row) => row[2] === "warn")).toBe(true);
	});

	test("an unread model gets a reason, not a zero-credit row", () => {
		const rows = qwenRows(parseQwenJson(withMeter()), "glm-5.3");
		expect(rows.find((row) => row[0] === "Credits (upper bound)")?.[1]).toBe("");
		expect(rows.some((row) => row[1] === "no usage in this period")).toBe(true);
	});

	test("several models get the by-model table, biggest first", () => {
		const body = JSON.parse(withMeter()) as Record<string, unknown>;
		(body.models as Array<Record<string, unknown>>).push({
			id: "glm-5.3",
			turns: 12,
			tokens: 900_000,
			credits: 9_800,
			usd: 24.5,
		});
		const rows = qwenRows(parseQwenJson(JSON.stringify(body)), "deepseek-v4.1-flash-1017");
		const head = rows.findIndex((row) => row[1] === "by model · this period");
		expect(head).toBeGreaterThan(-1);
		expect(rows[head + 1]).toEqual(["glm-5.3", "9,800 cr", "base"]);
		expect(rows[head + 2]).toEqual(["deepseek-v4.1-flash-1017", "8,462 cr", "base"]);
	});

	test("an unpriced model shows turns, never 0 credits", () => {
		const body = JSON.parse(withMeter()) as Record<string, unknown>;
		(body.models as Array<Record<string, unknown>>).push({
			id: "unlisted-model",
			turns: 7,
			tokens: 1_000,
			credits: null,
			usd: null,
		});
		const rows = qwenRows(parseQwenJson(JSON.stringify(body)), undefined);
		const row = rows.find((r) => r[0] === "unlisted-model");
		expect(row?.[1]).toBe("7 turns");
		expect(row?.[1]).not.toContain("0");
	});

	test("every row fits the 42-column sidebar", () => {
		const rows = qwenRows(parseQwenJson(withMeter()), "deepseek-v4.1-flash-1017");
		for (const row of rows) expect(rowWidth(row)).toBeLessThanOrEqual(ROW_WIDTH);
	});
});
