import { beforeAll, describe, expect, test } from "bun:test";
import { existsSync, readFileSync, readdirSync, statSync } from "node:fs";
import { join } from "node:path";

const ROOT = join(import.meta.dir, "..");
const DIST = join(ROOT, "dist");

type TuiPlugin = { setup?: (ctx: unknown) => void };

let buildOk = false;
let buildErr = "";

beforeAll(async () => {
	const distPath = join(DIST, "tui.js");
	const needsBuild = (() => {
		if (!existsSync(distPath)) return true;
		const distMtime = statSync(distPath).mtimeMs;
		// Walk src/ recursively for the newest source mtime; a warm tree skips.
		let newest = 0;
		const walk = (dir: string) => {
			for (const entry of readdirSync(dir, { withFileTypes: true })) {
				const p = join(dir, entry.name);
				if (entry.isDirectory()) walk(p);
				else if (entry.isFile()) newest = Math.max(newest, statSync(p).mtimeMs);
			}
		};
		walk(join(ROOT, "src"));
		return distMtime < newest;
	})();
	if (!needsBuild) {
		buildOk = true;
		return;
	}
	const proc = Bun.spawnSync(["bun", "run", "build"], {
		cwd: ROOT,
		stdout: "pipe",
		stderr: "pipe",
		timeout: 30000,
	});
	buildOk = proc.exitCode === 0;
	if (!buildOk)
		buildErr = new TextDecoder().decode(proc.stderr) || new TextDecoder().decode(proc.stdout);
}, 30000);

async function loadHost(): Promise<TuiPlugin> {
	if (!buildOk) throw new Error(`build failed: ${buildErr}`);
	const mod = (await import(join(DIST, "tui.js"))) as { default?: TuiPlugin } & TuiPlugin;
	return mod.default ?? mod;
}

function makeCtx(claims: { append?: string; render?: (input: unknown) => unknown }[]) {
	return {
		ui: { slot: (c: unknown) => void claims.push(c as never) },
		keymap: { layer: () => {} },
		data: { session: { get: () => ({ model: { providerID: "command-code", id: "x" } }) } },
		theme: {},
	};
}

describe("host block regression (sidebar TUI)", () => {
	test("host: dist/tui.js is emitted by the build", () => {
		expect(buildOk).toBe(true);
		const p = join(DIST, "tui.js");
		expect(existsSync(p)).toBe(true);
		expect(statSync(p).size).toBeGreaterThan(0);
	});

	test("host: setup returns without blocking on database I/O", async () => {
		expect(buildOk).toBe(true);
		const tuiPlugin = await loadHost();
		const claims: { append?: string; render?: (input: unknown) => unknown }[] = [];
		const ctx = makeCtx(claims);
		const t0 = performance.now();
		tuiPlugin.setup?.(ctx as never);
		const setupMs = performance.now() - t0;
		expect(setupMs).toBeLessThan(1000);
		if (setupMs >= 500) {
			throw new Error(`host block: setup took ${setupMs.toFixed(2)} ms (>= 500 ms)`);
		}
	});

	test("host: measured first-frame duration is reported on failure", async () => {
		expect(buildOk).toBe(true);
		const tuiPlugin = await loadHost();
		const claims: { append?: string; render?: (input: unknown) => unknown }[] = [];
		const ctx = makeCtx(claims);
		const t0 = performance.now();
		tuiPlugin.setup?.(ctx as never);
		const sidebar = claims.find((c) => c.append === "sidebar.content");
		let renderMs = 0;
		if (sidebar?.render) {
			const r0 = performance.now();
			try {
				sidebar.render({ sessionID: "s1" });
			} catch {
				// host provides the renderer; a missing renderer here is not a block
			}
			renderMs = performance.now() - r0;
		}
		const totalMs = performance.now() - t0;
		console.log(
			`host first-frame: ${totalMs.toFixed(2)} ms (render ${renderMs.toFixed(2)} ms)`,
		);
		expect(totalMs).toBeLessThan(1000);
		if (totalMs >= 500) {
			throw new Error(
				`host block: first frame took ${totalMs.toFixed(2)} ms (render ${renderMs.toFixed(2)} ms)`,
			);
		}
	});

	test("host: worker bundle is emitted by the build", () => {
		expect(buildOk).toBe(true);
		const candidates = [
			join(DIST, "usageDbWorker.js"),
			join(DIST, "sidebar", "usageDb.worker.js"),
			join(DIST, "usageDb.worker.js"),
			join(DIST, "worker.js"),
			join(DIST, "db.worker.js"),
		];
		const found = candidates.filter((p) => existsSync(p));
		expect(found.length).toBeGreaterThan(0);
		for (const p of found) {
			expect(statSync(p).size).toBeGreaterThan(0);
			const src = readFileSync(p, "utf8");
			expect(src.length).toBeGreaterThan(0);
		}
		const distFiles = readdirSync(DIST, { recursive: true }) as string[];
		expect(distFiles.some((f) => String(f).endsWith(".js"))).toBe(true);
	});
});
