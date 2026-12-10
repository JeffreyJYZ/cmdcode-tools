/** @jsxImportSource @opentui/solid */
// Sidebar panel: the row list plus the host-theme colours it draws with.
//
// Rows stay pure data (see rows.ts) and carry a `tone`; this module is the only
// place that knows how a tone becomes an RGBA, so both TUI hosts share it.
//
// Only text tokens are read (`text.base` / `text.muted` / `text.feedback.*`).
// The theme's `hue` scales are widget colours — `hue.interactive[400]` is a dull
// orange-brown (#b67c56) in the default dark theme — so using them for rows
// painted the panel dark orange. `info` is the cyan mpc and cmduse use for
// figures.
import { RGBA } from "@opentui/core";
import { For, Show } from "solid-js";
import { parts, type SidebarRow, type Tone } from "./rows";

/** One colour per row tone, plus the two label colours (plain rows, headlines). */
export type PanelColors = Readonly<Record<Tone, RGBA>> & {
	readonly label: RGBA;
	readonly headline: RGBA;
};

/**
 * The slice of the v2 host theme the panel reads. `@opencode/theme` is not a
 * dependency here (the host rewrites its own module instances in), so the shape
 * is declared structurally — and read defensively, since the theme package has
 * renamed tokens before (`text.default` -> `text.base`).
 */
export interface HostTheme {
	readonly text: {
		readonly base: RGBA;
		readonly muted: RGBA;
		readonly feedback: Readonly<
			Record<"success" | "warning" | "error" | "info", { readonly base: RGBA }>
		>;
	};
	readonly hue?: {
		readonly accent?: Readonly<Record<number, RGBA>>;
	};
}

/**
 * v2 host theme -> panel colours. There is no accent left on purpose: the
 * accent hue is #9d7cd8 (purple) in dark themes and a peach in light ones, and
 * a heading in either read as decoration rather than hierarchy. Bold marks the
 * headings; the only hues are amber and red on a limit that needs attention.
 */
export function hostColors(theme: HostTheme): PanelColors {
	return {
		base: theme.text.base,
		muted: theme.text.muted,
		// Bold is the emphasis; `strong` shares the plain text colour so the
		// model name never borrows a chromatic token.
		strong: theme.text.base,
		// One accent for headings, one traffic scale for percentages. A healthy
		// figure stays plain: painting every percentage green made "12% of limit"
		// and "98% of session" read identically.
		label: theme.text.base,
		headline: theme.text.base,
		// `ok` is now only the deal badge: a promotion is news worth a tint, while a
		// healthy percentage no longer is (see pctTone).
		ok: theme.text.feedback.success.base,
		warn: theme.text.feedback.warning.base,
		crit: theme.text.feedback.error.base,
	};
}

/** v1 hosts expose only a text/muted pair, so the semantic roles are literals. */
export function legacyColors(theme: { text: RGBA; textMuted: RGBA }): PanelColors {
	return {
		base: theme.text,
		muted: theme.textMuted,
		strong: theme.text,
		label: theme.text,
		headline: theme.text,
		ok: theme.text,
		warn: RGBA.fromValues(0.96, 0.65, 0.26, 1),
		crit: RGBA.fromValues(0.88, 0.42, 0.46, 1),
	};
}

/**
 * Colours off: every tone renders as plain text, so only bold and dim carry
 * structure. Headlines lose their accent, status rows their green/amber/red —
 * which is the point of the default.
 */
export function mono(colors: PanelColors): PanelColors {
	return {
		base: colors.base,
		muted: colors.muted,
		strong: colors.base,
		label: colors.base,
		headline: colors.base,
		ok: colors.base,
		warn: colors.base,
		crit: colors.base,
	};
}

/**
 * opentui styles a text-node span through `style` (`<span style={{ fg }}>`, as
 * opencode's own v2 UI does), yet types the prop as an empty bag. Passing `fg`
 * directly is silently ignored — the run then inherits no colour at all, which
 * is how the panel briefly lost every colour. Verified against the installed
 * opentui in test/sidebar-panel.test.ts.
 */
const spanStyle = (fg: RGBA): { style: { fg: RGBA } } =>
	({ style: { fg } }) as unknown as { style: { fg: RGBA } };

/**
 * A headline row (the plan, the active model) is drawn whole in one shade: its
 * label and its value share the colour, rather than the label being tinted alone.
 */
const rowColors = (colors: PanelColors, row: SidebarRow): { label: RGBA; value: RGBA } =>
	row[3]
		? { label: colors.headline, value: colors.headline }
		: { label: colors.label, value: colors[row[2] ?? "base"] };

/** One row: a bold label, then its value in the row's tone. */
function Row(props: { row: SidebarRow; colors: PanelColors }) {
	const [label, value] = parts(props.row);
	const tone = props.row[2] ?? "base";
	const fg = rowColors(props.colors, props.row);
	if (!value) {
		return <text fg={props.colors.muted}>{label}</text>;
	}
	return (
		<text>
			<span {...spanStyle(fg.label)}>
				{tone === "strong" || props.row[3] ? <b>{label}</b> : label}
			</span>
			<span {...spanStyle(fg.value)}>
				{tone === "strong" || props.row[3] ? <b>{value}</b> : value}
			</span>
		</text>
	);
}

/**
 * Bold title, then one line per row. Renders nothing when there are no rows.
 *
 * The `fallback` is load-bearing, not decoration: opentui's reconciler throws
 * `Orphan text error: "" must have a <text> as a parent` when a `<Show>` with
 * no fallback is false, because the empty string it inserts has no node to sit
 * in. Every panel is empty on its first paint — `useRows` starts from the last
 * snapshot, and on a cold start there is none — so without this the host's
 * `PluginBoundary` caught the throw and replaced the whole section with a
 * "crashed in slot sidebar.content" toast. A zero-height box paints nothing,
 * which is what "no rows" is supposed to look like.
 */
/** A separator row: a run of rule glyphs with no value. The panel draws it as a
 *  host-sized top border so it spans the real column width instead of wrapping. */
const isSeparator = (row: SidebarRow): boolean =>
	row[1] === "" && row[0].length > 0 && /^─+$/.test(row[0]);

export function Panel(props: {
	title: () => string;
	rows: () => SidebarRow[];
	colors: () => PanelColors;
}) {
	return (
		<Show when={props.rows().length > 0} fallback={<box height={0} />}>
			<box>
				<text fg={props.colors().base}>
					<b>{props.title()}</b>
				</text>
				<For each={props.rows()}>
					{(row) =>
						isSeparator(row) ? (
							<box border={["top"]} borderColor={props.colors().muted} width="100%" />
						) : (
							<Row row={row} colors={props.colors()} />
						)
					}
				</For>
			</box>
		</Show>
	);
}
