// Spawn the cmduse CLI (Rust, cmduse-core) for ALL usage rendering: plan,
// credits, 5-hour/weekly windows, pace — core logic lives in the Rust core,
// this plugin only wraps its output. Piped stdout is plain text (the CLI
// disables SGR when stdout is not a tty), so the output is safe to return
// verbatim as tool content or post as a synthetic message.

import { spawn } from "node:child_process";
import {
	ARKUSE_BIN_CANDIDATES,
	CMDUSE_BIN_CANDIDATES,
	MPC_BIN_CANDIDATES,
	OCUSE_BIN_CANDIDATES,
	ODUSE_BIN_CANDIDATES,
	QUSE_BIN_CANDIDATES,
	VUSE_BIN_CANDIDATES,
} from "./constants/binaries";
import { DEFAULT_ARGS, MPC_DEFAULT_ARGS, SUBCOMMANDS } from "./constants/cli";

/** Fallback lookup paths: the opencode background service's PATH often lacks
 * the homebrew prefix, so the bare name alone is not enough. `CMDUSE_BIN` wins
 * when set — the dev-build hook the sibling cmduse consumers (mpc) honour too. */
export function cmduseCandidates(env: Record<string, string | undefined> = process.env): string[] {
	const candidates = [env.CMDUSE_BIN, ...CMDUSE_BIN_CANDIDATES];
	return candidates.filter((bin): bin is string => Boolean(bin));
}

const CANDIDATES = cmduseCandidates();

/** Same lookup for mpc, the per-model price comparison: `MPC_BIN`
 * wins when set (the `bun link` dev hook oc-cmd-compare installs),
 * then the bun/homebrew fallbacks. */
export function mpcCandidates(env: Record<string, string | undefined> = process.env): string[] {
	const candidates = [env.MPC_BIN, ...MPC_BIN_CANDIDATES];
	return candidates.filter((bin): bin is string => Boolean(bin));
}

const MPC_CANDIDATES = mpcCandidates();

/** Same lookup for ocuse, the OpenCode Go/Zen reader shipped in the cmd-usage
 * crate: `OCUSE_BIN` wins when set, then the homebrew fallbacks. */
export function ocuseCandidates(env: Record<string, string | undefined> = process.env): string[] {
	const candidates = [env.OCUSE_BIN, ...OCUSE_BIN_CANDIDATES];
	return candidates.filter((bin): bin is string => Boolean(bin));
}

const OCUSE_CANDIDATES = ocuseCandidates();

/** Same lookup for arkuse, the Volcengine ARK Agent Plan reader in the same
 * crate: `ARKUSE_BIN` wins when set, then the homebrew fallbacks. */
export function arkuseCandidates(env: Record<string, string | undefined> = process.env): string[] {
	const candidates = [env.ARKUSE_BIN, ...ARKUSE_BIN_CANDIDATES];
	return candidates.filter((bin): bin is string => Boolean(bin));
}

const ARKUSE_CANDIDATES = arkuseCandidates();

/** Same lookup for oduse, the OpenDesign reader in the same crate: `ODUSE_BIN`
 * wins when set, then the homebrew fallbacks. */
export function oduseCandidates(env: Record<string, string | undefined> = process.env): string[] {
	const candidates = [env.ODUSE_BIN, ...ODUSE_BIN_CANDIDATES];
	return candidates.filter((bin): bin is string => Boolean(bin));
}

const ODUSE_CANDIDATES = oduseCandidates();

/** Same lookup for quse, the Qwen Cloud Token Plan reader in the same crate:
 * `QUSE_BIN` wins when set, then the homebrew fallbacks. */
export function quseCandidates(env: Record<string, string | undefined> = process.env): string[] {
	const candidates = [env.QUSE_BIN, ...QUSE_BIN_CANDIDATES];
	return candidates.filter((bin): bin is string => Boolean(bin));
}

const QUSE_CANDIDATES = quseCandidates();

/** Same lookup for vuse, the Vercel Token Pass reader in the same crate:
 * `VUSE_BIN` wins when set, then the homebrew fallbacks. */
export function vuseCandidates(env: Record<string, string | undefined> = process.env): string[] {
	const candidates = [env.VUSE_BIN, ...VUSE_BIN_CANDIDATES];
	return candidates.filter((bin): bin is string => Boolean(bin));
}

const VUSE_CANDIDATES = vuseCandidates();

/** Shell-words split: whitespace-separated, with single/double quoting and
 * backslash escapes ("--tz +05:30", arg='a b'). Unterminated quotes close at
 * end of input. */
export function splitCliArgs(input: string): string[] {
	const out: string[] = [];
	let cur = "";
	let has = false;
	let quote: '"' | "'" | undefined;
	for (let i = 0; i < input.length; i++) {
		const ch = input[i] ?? "";
		if (quote) {
			if (ch === quote) {
				quote = undefined;
			} else if (ch === "\\" && quote === '"' && i + 1 < input.length) {
				cur += input[++i];
			} else {
				cur += ch;
			}
			continue;
		}
		if (ch === '"' || ch === "'") {
			quote = ch;
			has = true;
		} else if (ch === "\\") {
			if (i + 1 < input.length) cur += input[++i];
			has = true;
		} else if (/\s/.test(ch)) {
			if (has) out.push(cur);
			cur = "";
			has = false;
		} else {
			cur += ch;
			has = true;
		}
	}
	if (has) out.push(cur);
	return out;
}

/** Shared argv rule for all four readers. A subcommand (or an already explicit
 * `-1`/`--once`) passes through untouched; any other flags are a dashboard
 * request, so the one-shot default is prepended. Without that guard a flag-only
 * tool arg is read as "no one-shot requested" and starts the live watch loop —
 * which never returns to the tool caller. */
function dashboardArgs(arg: string | undefined, defaults: readonly string[]): string[] {
	const tokens = splitCliArgs(arg ?? "");
	if (!tokens.length) return [...defaults];
	// Subcommands may follow their own flags (--tz +05:30 daily), so scan all
	// tokens; a dashboard invocation never names one.
	if (tokens.some((t) => SUBCOMMANDS.has(t))) return tokens;
	// An explicit one-shot is already safe — never duplicate it.
	if (tokens.some((t) => t === "-1" || t === "--once")) return tokens;
	return [...defaults, ...tokens];
}

/** argv for a cmduse invocation: the default one-shot dashboard plus any
 * pass-through flags, or a subcommand invocation ("plans",
 * "--tz +05:30 daily") passed through untouched. */
export function buildCmduseArgs(arg: string): string[] {
	return dashboardArgs(arg, DEFAULT_ARGS);
}

/** argv for an mpc invocation: mpc has no subcommands, so the arg
 * string is split and passed straight through; an empty arg means
 * the fewest-columns view (see MPC_DEFAULT_ARGS). */
export function buildMpcArgs(arg: string): string[] {
	const tokens = splitCliArgs(arg);
	if (!tokens.length) return [...MPC_DEFAULT_ARGS];
	return tokens;
}

/** argv for the ocuse_usage tool and the /ocuse-usage dialog. Always a token
 * array: `dashboardArgs` gives flags the one-shot guard, so neither an empty
 * arg nor a flag-only arg can start the live watch loop and hang the caller. */
export function ocuseArgs(arg: string | undefined): string[] {
	return dashboardArgs(arg, ["-1"]);
}

/** argv for the arkuse_usage tool and the /arkuse-usage dialog (same rule). */
export function arkuseArgs(arg: string | undefined): string[] {
	return dashboardArgs(arg, ["-1"]);
}

/** argv for the oduse_usage tool and the /oduse-usage dialog (same rule). */
export function oduseArgs(arg: string | undefined): string[] {
	return dashboardArgs(arg, ["-1"]);
}

export type RunOptions = {
	signal?: AbortSignal;
	/** Extra env for the child (CMD_API_KEY when the plugin resolved one). */
	env?: Record<string, string>;
	/** Overridable for tests. */
	candidates?: readonly string[];
	/** Extra spawn options. Excludes `stdio`: the callbacks below assume stdout
	 * and stderr are piped (the default here), so callers may only add fields
	 * that leave that contract intact — the sidebar passes `detached` (see
	 * constants/cli.ts; its own stdio equals the default). */
	spawnOptions?: Omit<NonNullable<Parameters<typeof spawn>[2]>, "stdio">;
	/** Kill the child after this many ms. The sidebar bounds each poll; the
	 * tool spawns leave it unset. */
	timeoutMs?: number;
};

function stderrTail(text: string): string {
	const lines = text.trimEnd().split("\n");
	return lines.slice(-3).join("\n").slice(-400);
}

function runOnce(bin: string, args: string[], opts: RunOptions, name = "cmduse"): Promise<string> {
	return new Promise((resolve, reject) => {
		const child = spawn(bin, args, {
			env: { ...process.env, ...(opts.env ?? {}) },
			stdio: ["ignore", "pipe", "pipe"],
			...opts.spawnOptions,
		});
		const out: Buffer[] = [];
		const err: Buffer[] = [];
		let settled = false;
		const timer =
			opts.timeoutMs === undefined
				? undefined
				: setTimeout(() => {
						if (settled) return;
						settled = true;
						child.stdout.removeAllListeners("data");
						child.stderr.removeAllListeners("data");
						child.removeAllListeners("error");
						child.removeAllListeners("close");
						child.kill("SIGTERM");
						const killTimer = setTimeout(() => child.kill("SIGKILL"), 3000);
						killTimer.unref();
						reject(
							new Error(
								`${name} ${args.join(" ")}: timed out after ${opts.timeoutMs}ms`,
							),
						);
					}, opts.timeoutMs);
		const onAbort = () => child.kill("SIGTERM");
		opts.signal?.addEventListener("abort", onAbort, { once: true });
		const settle = (fn: () => void) => {
			if (settled) return;
			settled = true;
			if (timer) clearTimeout(timer);
			opts.signal?.removeEventListener("abort", onAbort);
			child.stdout.removeAllListeners("data");
			child.stderr.removeAllListeners("data");
			child.removeAllListeners("error");
			child.removeAllListeners("close");
			fn();
		};
		child.stdout.on("data", (d: Buffer) => out.push(d));
		child.stderr.on("data", (d: Buffer) => err.push(d));
		child.on("error", (e) => settle(() => reject(e)));
		child.on("close", (code, signal) => {
			const stdout = Buffer.concat(out).toString("utf8");
			if (opts.signal?.aborted) {
				settle(() => reject(new Error(`${name} invocation aborted`)));
			} else if (code === 0) {
				settle(() => resolve(stdout));
			} else {
				const why = signal ? `killed by ${signal}` : `exit ${code}`;
				const tail = stderrTail(Buffer.concat(err).toString("utf8"));
				settle(() =>
					reject(
						new Error(`${name} ${args.join(" ")}: ${why}${tail ? `\n${tail}` : ""}`),
					),
				);
			}
		});
	});
}

/** argv for an invocation: a pre-split token array is used as-is, so a caller
 * with its own argv (the sidebar) needs no arg-string round-trip; a string arg
 * goes through that binary's builder. */
function resolveArgs(arg: string | readonly string[], build: (arg: string) => string[]): string[] {
	return typeof arg === "string" ? build(arg) : [...arg];
}

/** Run cmduse and return its plain-text stdout. Tries PATH, then common
 * homebrew locations; every candidate failing with ENOENT yields a single
 * install-hint error. */
export async function runCmduse(
	arg: string | readonly string[],
	opts: RunOptions = {},
): Promise<string> {
	const args = resolveArgs(arg, buildCmduseArgs);
	const candidates = opts.candidates ?? CANDIDATES;
	let last: unknown;
	for (const bin of candidates) {
		try {
			return await runOnce(bin, args, opts);
		} catch (e) {
			last = e;
			if ((e as NodeJS.ErrnoException)?.code !== "ENOENT") throw e;
		}
	}
	throw new Error(
		`cmduse binary not found (install: brew install JeffreyJYZ/tap/cmduse)${last instanceof Error && last.message !== last.name ? ` — ${last.message}` : ""}`,
		{ cause: last },
	);
}

/** Run mpc and return its plain-text stdout (the per-model price
 * comparison). Same contract as runCmduse: `MPC_BIN` wins, then the
 * fallback paths; every candidate failing with ENOENT yields a
 * single install-hint error, and any other failure (a non-zero exit
 * included) surfaces immediately with mpc's last stderr lines. */
export async function runMpc(
	arg: string | readonly string[],
	opts: RunOptions = {},
): Promise<string> {
	const args = resolveArgs(arg, buildMpcArgs);
	const candidates = opts.candidates ?? MPC_CANDIDATES;
	let last: unknown;
	for (const bin of candidates) {
		try {
			return await runOnce(bin, args, opts, "mpc");
		} catch (e) {
			last = e;
			if ((e as NodeJS.ErrnoException)?.code !== "ENOENT") throw e;
		}
	}
	throw new Error(
		`mpc binary not found (install: bun add -g @jeffreyjyz/mpc)${last instanceof Error && last.message !== last.name ? ` — ${last.message}` : ""}`,
		{ cause: last },
	);
}

/** Run ocuse and return its plain-text stdout (OpenCode Go/Zen usage). Same
 * contract as runCmduse; ocuse ships in the cmd-usage crate, so its install
 * hint is the same brew formula. A string arg is shell-split, an array used
 * as-is. */
export async function runOcuse(
	arg: string | readonly string[],
	opts: RunOptions = {},
): Promise<string> {
	const args = resolveArgs(arg, splitCliArgs);
	const candidates = opts.candidates ?? OCUSE_CANDIDATES;
	let last: unknown;
	for (const bin of candidates) {
		try {
			return await runOnce(bin, args, opts, "ocuse");
		} catch (e) {
			last = e;
			if ((e as NodeJS.ErrnoException)?.code !== "ENOENT") throw e;
		}
	}
	throw new Error(
		`ocuse binary not found (install: brew install JeffreyJYZ/tap/cmduse)${last instanceof Error && last.message !== last.name ? ` — ${last.message}` : ""}`,
		{ cause: last },
	);
}

/** Run arkuse and return its plain-text stdout (Volcengine ARK usage). Same
 *  contract as runCmduse; arkuse ships in the cmd-usage crate, so its install
 *  hint is the same brew formula. */
export async function runArkuse(
	arg: string | readonly string[],
	opts: RunOptions = {},
): Promise<string> {
	const args = resolveArgs(arg, splitCliArgs);
	const candidates = opts.candidates ?? ARKUSE_CANDIDATES;
	let last: unknown;
	for (const bin of candidates) {
		try {
			return await runOnce(bin, args, opts, "arkuse");
		} catch (e) {
			last = e;
			if ((e as NodeJS.ErrnoException)?.code !== "ENOENT") throw e;
		}
	}
	throw new Error(
		`arkuse binary not found (install: brew install JeffreyJYZ/tap/cmduse)${last instanceof Error && last.message !== last.name ? ` — ${last.message}` : ""}`,
		{ cause: last },
	);
}

/** Run oduse and return its plain-text stdout (OpenDesign usage). Same contract
 *  as runCmduse; oduse ships in the cmd-usage crate, so its install hint is the
 *  same brew formula. */
export async function runOduse(
	arg: string | readonly string[],
	opts: RunOptions = {},
): Promise<string> {
	const args = resolveArgs(arg, splitCliArgs);
	const candidates = opts.candidates ?? ODUSE_CANDIDATES;
	let last: unknown;
	for (const bin of candidates) {
		try {
			return await runOnce(bin, args, opts, "oduse");
		} catch (e) {
			last = e;
			if ((e as NodeJS.ErrnoException)?.code !== "ENOENT") throw e;
		}
	}
	throw new Error(
		`oduse binary not found (install: brew install JeffreyJYZ/tap/cmduse)${last instanceof Error && last.message !== last.name ? ` — ${last.message}` : ""}`,
		{ cause: last },
	);
}

/** Run quse and return its plain-text stdout (Qwen Cloud Token Plan usage). Same
 *  contract as runCmduse; quse ships in the cmd-usage crate, so its install hint
 *  is the same brew formula. */
export async function runQuse(
	arg: string | readonly string[],
	opts: RunOptions = {},
): Promise<string> {
	const args = resolveArgs(arg, splitCliArgs);
	const candidates = opts.candidates ?? QUSE_CANDIDATES;
	let last: unknown;
	for (const bin of candidates) {
		try {
			return await runOnce(bin, args, opts, "quse");
		} catch (e) {
			last = e;
			if ((e as NodeJS.ErrnoException)?.code !== "ENOENT") throw e;
		}
	}
	throw new Error(
		`quse binary not found (install: brew install JeffreyJYZ/tap/cmduse)${last instanceof Error && last.message !== last.name ? ` — ${last.message}` : ""}`,
		{ cause: last },
	);
}

/** Run vuse and return its plain-text stdout (Vercel Token Pass usage). Same
 *  contract as runCmduse; vuse ships in the cmd-usage crate, so its install hint
 *  is the same brew formula. */
export async function runVuse(
	arg: string | readonly string[],
	opts: RunOptions = {},
): Promise<string> {
	const args = resolveArgs(arg, splitCliArgs);
	const candidates = opts.candidates ?? VUSE_CANDIDATES;
	let last: unknown;
	for (const bin of candidates) {
		try {
			return await runOnce(bin, args, opts, "vuse");
		} catch (e) {
			last = e;
			if ((e as NodeJS.ErrnoException)?.code !== "ENOENT") throw e;
		}
	}
	throw new Error(
		`vuse binary not found (install: brew install JeffreyJYZ/tap/cmduse)${last instanceof Error && last.message !== last.name ? ` — ${last.message}` : ""}`,
		{ cause: last },
	);
}
