import { describe, expect, test } from "bun:test";

import { RGBA } from "@opentui/core";
import { testRender } from "@opentui/solid";
import { ROW_WIDTH } from "../src/constants/sidebar";
import { hostColors, Panel } from "../src/sidebar/panel";
import { parts, rowWidth, separator, type SidebarRow } from "../src/sidebar/rows";

const theme = {
	text: {
		base: RGBA.fromValues(1, 1, 1, 1),
		muted: RGBA.fromValues(0.5, 0.5, 0.5, 1),
		feedback: {
			success: { base: RGBA.fromValues(0.5, 0.85, 0.56, 1) },
			warning: { base: RGBA.fromValues(0.96, 0.65, 0.26, 1) },
			error: { base: RGBA.fromValues(0.88, 0.42, 0.46, 1) },
			info: { base: RGBA.fromValues(0.34, 0.71, 0.76, 1) },
		},
	},
	hue: { accent: { 200: RGBA.fromValues(0.62, 0.49, 0.85, 1) } },
};
const colors = hostColors(theme);
const hex = (c: RGBA) =>
	`#${[c.r, c.g, c.b]
		.map((v) =>
			Math.round(v * 255)
				.toString(16)
				.padStart(2, "0"),
		)
		.join("")}`;
const mutedHex = hex(colors.muted);

const isRuleLine = (text: string): boolean => /^─+$/.test(text) && text.length > 0;

for (const width of [20, 30, 60]) {
	describe(`sidebar divider at ${width} columns`, () => {
		test("the rule occupies exactly one line of the container width", async () => {
			const rows: SidebarRow[] = [separator()];
			const setup = await testRender(
				() =>
					Panel({ title: () => "Command Code", rows: () => rows, colors: () => colors }),
				{ width, height: 4 },
			);
			await setup.renderOnce();
			const lines = setup.captureSpans().lines;
			const ruleLines = lines.filter((line) =>
				isRuleLine(line.spans.map((s) => s.text).join("")),
			);
			expect(
				ruleLines.length,
				`expected one rule line at width ${width}, measured ${ruleLines.length}`,
			).toBe(1);
			const ruleLine = ruleLines[0];
			expect(ruleLine).toBeDefined();
			if (!ruleLine) return;
			const measured = ruleLine.spans.map((s) => s.text).join("").length;
			expect(
				measured,
				`rule run length ${measured} does not match container width ${width}`,
			).toBe(width);
		});

		test("the rule keeps the muted colour", async () => {
			const rows: SidebarRow[] = [separator()];
			const setup = await testRender(
				() =>
					Panel({ title: () => "Command Code", rows: () => rows, colors: () => colors }),
				{ width, height: 4 },
			);
			await setup.renderOnce();
			const lines = setup.captureSpans().lines;
			const ruleLine = lines.find((line) =>
				isRuleLine(line.spans.map((s) => s.text).join("")),
			);
			expect(ruleLine).toBeDefined();
			if (!ruleLine) return;
			for (const span of ruleLine.spans) {
				expect(
					hex(span.fg),
					`rule span colour ${hex(span.fg)} is not the muted colour ${mutedHex}`,
				).toBe(mutedHex);
			}
		});

		test("body rows are not drawn as a rule and keep their text", async () => {
			const rows: SidebarRow[] = [
				["Tier", "open source", "base"],
				separator(),
				["Model", "DeepSeek V4.1 Flash", "strong", true],
			];
			const setup = await testRender(
				() =>
					Panel({ title: () => "Command Code", rows: () => rows, colors: () => colors }),
				{ width, height: 8 },
			);
			await setup.renderOnce();
			const text = setup
				.captureSpans()
				.lines.flatMap((line) => line.spans.map((s) => s.text))
				.join("");
			expect(text).toContain("Tier: open source");
			expect(text).toContain("DeepSeek");
			// The border mode is applied to the rule only: no body row becomes a
			// run of rule glyphs.
			const ruleLines = setup
				.captureSpans()
				.lines.filter((line) => isRuleLine(line.spans.map((s) => s.text).join("")));
			expect(ruleLines.length).toBe(1);
		});
	});
}

describe("sidebar divider row model", () => {
	test("the rule row carries the muted tone and a blank value", () => {
		const row = separator();
		expect(row[2]).toBe("muted");
		expect(row[1]).toBe("");
	});

	test("the rule row is still detectable by the panel", () => {
		const row = separator();
		expect(rowWidth(row)).toBeLessThanOrEqual(ROW_WIDTH);
		expect(parts(row).join("").length).toBeLessThanOrEqual(ROW_WIDTH);
	});
});
