// CLI binaries the plugin shells out to. The opencode background service's PATH
// often lacks the homebrew prefix, so the bare name alone is not enough. Each
// caller prepends its env override (`CMDUSE_BIN` / `OCUSE_BIN`) before these
// fallbacks.
import { homedir } from "node:os";
import { join } from "node:path";

/** Fallback lookup paths for the cmduse CLI (CMDUSE_BIN wins when set). */
export const CMDUSE_BIN_CANDIDATES: readonly string[] = [
	"cmduse",
	"/opt/homebrew/bin/cmduse",
	"/usr/local/bin/cmduse",
];

/** Fallback lookup paths for mpc, the per-model catalog scraper. */
export const MPC_BIN_CANDIDATES: readonly string[] = [
	"mpc",
	join(homedir(), ".bun/bin/mpc"),
	"/opt/homebrew/bin/mpc",
];

/** Fallback lookup paths for ocuse (OCUSE_BIN wins when set). */
export const OCUSE_BIN_CANDIDATES: readonly string[] = [
	"ocuse",
	"/opt/homebrew/bin/ocuse",
	"/usr/local/bin/ocuse",
];

/** Fallback lookup paths for arkuse (ARKUSE_BIN wins when set). */
export const ARKUSE_BIN_CANDIDATES: readonly string[] = [
	"arkuse",
	"/opt/homebrew/bin/arkuse",
	"/usr/local/bin/arkuse",
];

/** Fallback lookup paths for oduse (ODUSE_BIN wins when set). */
export const ODUSE_BIN_CANDIDATES: readonly string[] = [
	"oduse",
	"/opt/homebrew/bin/oduse",
	"/usr/local/bin/oduse",
];

/** Fallback lookup paths for quse (QUSE_BIN wins when set). */
export const QUSE_BIN_CANDIDATES: readonly string[] = [
	"quse",
	"/opt/homebrew/bin/quse",
	"/usr/local/bin/quse",
];

/** Fallback lookup paths for vuse (VUSE_BIN wins when set). */
export const VUSE_BIN_CANDIDATES: readonly string[] = [
	"vuse",
	"/opt/homebrew/bin/vuse",
	"/usr/local/bin/vuse",
];
