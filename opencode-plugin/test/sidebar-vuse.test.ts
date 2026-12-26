import { describe, expect, test } from "bun:test";
import { ROW_WIDTH } from "../src/constants/sidebar";
import { parseVuseJson, vuseRows } from "../src/sidebar/vuse";
import { rowWidth } from "../src/sidebar/rows";

const active = () =>
	JSON.stringify({
		source: "vercel-token-pass",
		generatedAt: 0,
		plan: "token-pass",
		planName: "Token Pass",
		planCost: { listUsd: 5.0, grantedUsd: 5.0 },
		periodStartAt: 1796215316000,
		periodEndAt: 1798905600000,
		periodLabel: "billing period (from reset)",
		periodInferred: false,
		meterSource: "server",
		meterError: null,
		meter: {
			grantedUsd: 5.0,
			remainingUsd: 4.9,
			usedUsd: 0.1,
			usedPct: 2.0,
			resetsAt: 1798905600000,
			resetsAtIso: "2027-01-02T08:00:00.000Z",
			gatewayBalanceUsd: 3.26,
			totalUsedUsd: 6.83,
			window: {
				limitUsd: 1.0,
				usedUsd: 0.05,
				usedPct: 5.0,
				active: true,
				startedAt: 1798900000000,
				resetAt: 1798905600000,
				resetAtIso: "2026-12-26T06:49:42.021Z",
				state: "active",
			},
		},
		summary: {
			turns: 146,
			tokens: 10,
			input: 1,
			output: 2,
			reasoning: 3,
			cacheRead: 4,
			cacheWrite: 0,
			costUsd: 0.1,
			listCostUsd: 0.7,
			source: "local",
		},
		models: [
			{
				id: "deepseek/deepseek-v4.1-flash",
				turns: 146,
				tokens: 10,
				input: 1,
				output: 2,
				reasoning: 3,
				cacheRead: 4,
				cacheWrite: 0,
				costUsd: 0.1,
				listCostUsd: 0.7,
				lastSeenMs: 0,
				multiplier: 10.0,
			},
		],
		providers: ["vercel"],
		sources: ["opencode"],
	});

describe("parseVuseJson", () => {
	test("reads meter, window and local summary", () => {
		const usage = parseVuseJson(active());
		expect(usage.plan).toBe("token-pass");
		expect(usage.meter?.usedPct).toBe(2.0);
		expect(usage.meter?.remainingUsd).toBe(4.9);
		expect(usage.meter?.window?.active).toBe(true);
		expect(usage.meter?.window?.usedPct).toBe(5.0);
		expect(usage.summary.turns).toBe(146);
		expect(usage.models.get("deepseek/deepseek-v4.1-flash")?.costUsd).toBe(0.1);
	});

	test("malformed input reads as empty snapshot", () => {
		const usage = parseVuseJson("{nope");
		expect(usage.plan).toBe("token-pass");
		expect(usage.meter).toBeUndefined();
		expect(usage.models.size).toBe(0);
	});

	test("null remaining/pct and null meter survive", () => {
		const body = JSON.parse(active()) as Record<string, unknown>;
		const meter = body.meter as Record<string, unknown>;
		meter.remainingUsd = null;
		meter.usedPct = null;
		const usage = parseVuseJson(JSON.stringify(body));
		expect(usage.meter?.remainingUsd).toBeUndefined();
		expect(usage.meter?.usedPct).toBeUndefined();
	});

	test("token-pass-plus has no 5-hour window object", () => {
		const body = JSON.parse(active()) as Record<string, unknown>;
		body.plan = "token-pass-plus";
		body.planName = "Token Pass Plus";
		(body.meter as Record<string, unknown>).window = null;
		const usage = parseVuseJson(JSON.stringify(body));
		expect(usage.plan).toBe("token-pass-plus");
		expect(usage.meter?.window).toBeUndefined();
	});
});

describe("vuseRows", () => {
	test("shows monthly meter and active 5-hour window", () => {
		const rows = vuseRows(parseVuseJson(active()), "deepseek/deepseek-v4.1-flash");
		const monthly = rows.find((r) => r[0] === "Monthly");
		expect(monthly?.[1]).toContain("$0.10 of $5");
		expect(monthly?.[1]).toContain("2.0%");
		const five = rows.find((r) => r[0] === "5-hour");
		expect(five?.[1]).toContain("5.0%");
		const flat = rows.map((r) => r[1]).join("\n");
		expect(flat).toContain("local estimate");
	});

	test("idle window is stated, never 0%", () => {
		const body = JSON.parse(active()) as Record<string, unknown>;
		(body.meter as Record<string, unknown>).window = {
			limitUsd: 1.0,
			usedUsd: 0,
			usedPct: null,
			active: false,
			startedAt: null,
			resetAt: null,
			resetAtIso: null,
			state: "idle",
		};
		const rows = vuseRows(parseVuseJson(JSON.stringify(body)), undefined);
		const five = rows.find((r) => r[0] === "5-hour");
		expect(five?.[1]).toContain("idle");
		expect(rows.map((r) => r[1]).join("\n")).not.toContain("0.0%");
	});

	test("plus/no window does not render 5-hour row as active", () => {
		const body = JSON.parse(active()) as Record<string, unknown>;
		body.plan = "token-pass-plus";
		(body.meter as Record<string, unknown>).window = null;
		const rows = vuseRows(parseVuseJson(JSON.stringify(body)), undefined);
		expect(rows.some((r) => r[0] === "5-hour")).toBe(false);
	});

	test("meter error is compactly shown and no-api/no meter renders nothing", () => {
		const body = JSON.parse(active()) as Record<string, unknown>;
		body.meter = null;
		body.meterError = "no Token Pass credential found";
		const rows = vuseRows(parseVuseJson(JSON.stringify(body)), undefined);
		expect(rows.some((r) => r[2] === "warn" && r[1].includes("usage API"))).toBe(true);
		expect(vuseRows(undefined, undefined)).toEqual([]);
	});

	test("gateway balance is separate footnote, not mixed into Token Pass figures", () => {
		const rows = vuseRows(parseVuseJson(active()), undefined);
		const flat = rows.map((r) => r.join(" ")).join("\n");
		expect(flat).toContain("gateway balance $3.26");
		expect(rows.find((r) => r[0] === "Monthly")?.[1]).not.toContain("3.26");
		expect(rows.find((r) => r[0] === "5-hour")?.[1]).not.toContain("3.26");
	});

	test("rows fit sidebar width", () => {
		const rows = vuseRows(parseVuseJson(active()), "deepseek/deepseek-v4.1-flash");
		for (const row of rows) expect(rowWidth(row)).toBeLessThanOrEqual(ROW_WIDTH);
	});
});
