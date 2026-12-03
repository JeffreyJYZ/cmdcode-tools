// Provider/integration identity and the two-wire lane table.

/** Provider-id prefix shared by both Command Code lanes and the plugin id. */
export const PROVIDER_ID_PREFIX = "command-code";

/** Plugin id (stable contract; the v2 `setup` definition and the TUI share it). */
export const PLUGIN_ID = PROVIDER_ID_PREFIX;

/** Integration id backing both lanes' credentials (/connect + env). */
export const INTEGRATION_ID = PROVIDER_ID_PREFIX;

/** Display name for the integration and the no-key warning. */
export const INTEGRATION_NAME = "Command Code";

/** OpenCode Go provider id (ocuse reads its store). */
export const GO_PROVIDER_ID = "opencode-go";

/** OpenCode Zen provider id and its `opencode-zen` alias prefix. */
export const ZEN_PROVIDER_ID = "opencode";
export const ZEN_PROVIDER_PREFIX = "opencode-zen";

/** Volcengine ARK Agent Plan provider id (what opencode records for its rows). */
export const ARK_PROVIDER_ID = "agent-plan";

/** Qwen Cloud Token Plan provider id. It deliberately keeps a suffix: the block
 *  mirrors a hand-written `opencode.json` lane, so `qwencloud-token-plan` alone
 *  would miss it, and a second profile or a rename must still match. */
export const QWEN_PROVIDER_ID = "qwencloud-token-plan";

/** Any of this vendor's provider ids: `qwencloud` is the prefix `quse` itself
 *  filters on, and a `qwencloud-2` or `<name>-tmp` spelling is the same plan. */
export function isQwenProvider(providerID: string | undefined): boolean {
	return typeof providerID === "string" && providerID.startsWith("qwencloud");
}

/** OpenDesign provider id. Deliberately not `open-design-tmp`: a hand-edited
 * block under that id may still be in `opencode.json` while a user migrates, and
 * the two must be able to coexist rather than overwrite each other. */
export const OPEN_DESIGN_PROVIDER_ID = "open-design";

/**
 * Is this session's provider one of ours (OpenDesign)?
 *
 * The prefix, not equality: a session records whichever provider id it ran
 * under, and a hand-written block such as `open-design-tmp` is the same lane as
 * the plugin's own `open-design`. Matching the id alone left every turn on the
 * hand-written spelling invisible — the session never reached the `od` kind, so
 * its section had no rows while `oduse` was fine. A future third spelling
 * (`open-design-2`, a renamed block) is covered for the same reason, and this is
 * the single predicate every "is this OpenDesign" decision uses.
 */
export function isOpenDesignProvider(providerID: string | undefined): boolean {
	return typeof providerID === "string" && providerID.startsWith(OPEN_DESIGN_PROVIDER_ID);
}

/** Integration id backing the OpenDesign key (/connect + env). Its own id, so a
 * Command Code /connect can never hand this lane the wrong credential. */
export const OPEN_DESIGN_INTEGRATION_ID = "open-design";

/** Display name for the provider, the integration and the no-key warning. */
export const OPEN_DESIGN_NAME = "OpenDesign";

/** v2 runtime package: the host's own openai-compatible transport. The endpoint
 * speaks Chat Completions, so this lane needs no hook of its own. */
export const OPEN_DESIGN_PACKAGE = "@opencode/ai/providers/openai-compatible";

/** Env var the integration's `env` method and the registration-time key read. */
export const OPEN_DESIGN_ENV = "OPEN_DESIGN_API_KEY";

/** TUI plugin id (stable contract; test/tui.test.ts pins it). */
export const TUI_ID = "command-code.tui";

/** The v2 /cmd-usage slash command id (registered and bound in tui.tsx). */
export const CMD_USAGE_COMMAND_ID = "command-code.cmd-usage";

/** The v2 /ocuse-usage slash command id (registered and bound in tui.tsx). */
export const OCUSE_USAGE_COMMAND_ID = "command-code.ocuse-usage";

/** The v2 /arkuse-usage slash command id (registered and bound in tui.tsx). */
export const ARKUSE_USAGE_COMMAND_ID = "command-code.arkuse-usage";

/** Normative rule every usage tool states in its `arg` description: an arg is
 * added to the one-shot dashboard (or a subcommand runs as-is), never the live
 * watch loop. One source of truth — the guard test in plugin.test.ts checks all
 * four usage tools contain it, so a fifth tool cannot silently drop it. */
export const TOOL_ARG_WATCH_LOOP_CLAUSE = "never starts the live watch loop";

/** The cmd_usage `arg` description, shared by the v1 and v2 halves. */
export const TOOL_ARG_DESCRIPTION =
	"Optional: extra cmduse flags (e.g. '--tz +05:30', '--json') added to the one-shot dashboard, or a subcommand (e.g. 'plans', 'daily') run as-is; " +
	TOOL_ARG_WATCH_LOOP_CLAUSE;

/** The cmd_usage tool description, shared by the v1 and v2 halves. */
export const TOOL_DESCRIPTION =
	"Fetch live Command Code plan/usage: plan name, monthly credits, 5-hour & weekly windows, billing-period summary. Pass arg='plans' for the plan comparison table only, or extra cmduse flags (e.g. '--tz +05:30 daily').";

/** The mpc_prices tool description, shared by the v1 and v2 halves. */
export const MPC_TOOL_DESCRIPTION =
	"Per-model price comparison: what a model costs per request ($/1M input, output and cache rates) and per month (request allowance) on each Command Code (cc) and OpenCode Go (oc) plan side, plus ability, Tok/s, the cheaper-side verdict and running deals. Pass '--model <regex>' to filter rows, '--minimal' | '--medium' | '--detail' for table width, '--json' for the full structured rows, '--cc-plan' / '--oc-plan' to pick a plan, or '--usage' to project real usage.";

/** The mpc_prices `arg` description, shared by the v1 and v2 halves. */
export const MPC_TOOL_ARG_DESCRIPTION =
	"Optional mpc flags: '--model <regex>' filters rows, '--minimal' | '--medium' | '--detail' set table width, '--json' for full structured rows, '--cc-plan'/'--oc-plan' pick a plan, '--usage' projects real usage";

/** The ocuse_usage tool description, shared by the v1 and v2 halves. */
export const OCUSE_TOOL_DESCRIPTION =
	"Fetch live OpenCode Go/Zen usage: the account's window meters, per-model spend against limits, 5-hour & weekly windows, billing-period summary. Defaults to the one-shot dashboard; pass extra ocuse flags for more (e.g. '--plan go-plus', 'daily', '--json').";

/** The ocuse_usage `arg` description, shared by the v1 and v2 halves. */
export const OCUSE_TOOL_ARG_DESCRIPTION =
	"Optional: extra ocuse flags (e.g. '--plan go-plus', '--json') added to the one-shot dashboard, or a subcommand (e.g. 'daily') run as-is; " +
	TOOL_ARG_WATCH_LOOP_CLAUSE;

/** The arkuse_usage tool description, shared by the v1 and v2 halves. */
export const ARKUSE_TOOL_DESCRIPTION =
	"Fetch live Volcengine ARK Agent Plan usage in AFP: the plan's 5-hour/weekly/monthly meters from arkcli, this machine's per-model AFP, and the reconciliation between them. Defaults to the one-shot dashboard; pass extra arkuse flags for more (e.g. 'daily', '--plan medium', '--json').";

/** The arkuse_usage `arg` description, shared by the v1 and v2 halves. */
export const ARKUSE_TOOL_ARG_DESCRIPTION =
	"Optional: extra arkuse flags (e.g. '--plan medium', '--profile <name>', '--json') added to the one-shot dashboard, or a subcommand (e.g. 'daily') run as-is; " +
	TOOL_ARG_WATCH_LOOP_CLAUSE;

/** The oduse_usage tool description, shared by the v1 and v2 halves. */
export const ODUSE_TOOL_DESCRIPTION =
	"Fetch live OpenDesign usage: credits spent against the plan's server windows (5h, weekly) and a local monthly estimate, the wallet balance, and per-model spend. Defaults to the one-shot dashboard; pass extra oduse flags for more (e.g. '--plan plus', 'daily', '--json').";

/** The oduse_usage `arg` description, shared by the v1 and v2 halves. */
export const ODUSE_TOOL_ARG_DESCRIPTION =
	"Optional: extra oduse flags (e.g. '--plan plus', '--session-cookie <path>', '--no-wallet', '--json') added to the one-shot dashboard, or a subcommand (e.g. 'daily') run as-is; " +
	TOOL_ARG_WATCH_LOOP_CLAUSE;

/** The v2 /oduse-usage slash command id (registered and bound in tui-commands.tsx). */
export const ODUSE_USAGE_COMMAND_ID = "command-code.oduse-usage";

export type Lane = {
	id: "command-code-anthropic" | "command-code-openai";
	name: string;
	/** v2 runtime package (first-party, distinct from the v1 `npm` value). */
	pkg: string;
	/** Wire field reasoning must round-trip through on the openai-compatible
	 * lane; v2 spells the old `interleaved: {field}` as `compatibility`. */
	reasoningField?: string;
};

/** The Anthropic and OpenAI-compatible provider lanes this plugin owns. */
export const LANES: [Lane, Lane] = [
	{
		id: "command-code-anthropic",
		name: "Command Code (Anthropic)",
		pkg: "@opencode/ai/providers/anthropic",
	},
	{
		id: "command-code-openai",
		name: "Command Code (OpenAI)",
		pkg: "@opencode/ai/providers/openai-compatible",
		reasoningField: "reasoning_content",
	},
];
