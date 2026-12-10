# Sidebar width is owned by the host

A plugin that renders into `sidebar.content` cannot measure or guess the sidebar width. The slot carries only a session id.

Evidence:

- `packages/plugin/src/tui/context.ts:205` in the opencode monorepo: `readonly "sidebar.content": { readonly sessionID: string }`. No width field.
- Same file, `PanelInput` at lines 173-183 carries `readonly width: number` (line 177). The sidebar slot does not.

Because the host owns width, a sidebar plugin must size content to its container rather than emit fixed-length glyph runs. opentui provides:

- `renderables/TextBufferRenderable.d.ts:16` `wrapMode?: "none" | "char" | "word"` and line 20 `truncate?: boolean`. Use `wrapMode: "none"` with `truncate: true` for a divider, or let text wrap.
- `renderables/Box.d.ts:9-10`: `borderStyle?` and `border?: boolean | BorderSides[]`, with `BorderSides` defined in `lib/border.d.ts:16` as `"top" | "right" | "bottom" | "left"`. A container-drawn top border is the correct divider; a hand-drawn rule line is not.

Rule: a fixed-length glyph run in a sidebar is a defect, because the host owns width. A divider either comes from a container-drawn border (`border: ["top"]`) or clips via `truncate`, never wraps.

Verification: render the plugin at several narrow widths and assert no rule line wraps onto a second row. A single glyph run spanning the full width at one tested width is not proof.