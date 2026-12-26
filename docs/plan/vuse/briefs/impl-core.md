# Brief: core data and math for `vuse`

Repo `/Users/jyz/dev/cmdcode-tools`, one tree, no worktree. Read `docs/plan/vuse/design.md` first: it is the authoritative contract, including the exact core API, plans, list prices and multipliers. Do not use `docs/plan/vuse/recon-api.md` for local rows or DeepSeek pricing; design.md corrects it.

You own only:
- `core/vuse.json` (new)
- `core/src/vuse.rs` (new)
- `core/src/lib.rs` (only add `pub mod vuse;` and any required re-export; do not touch unrelated code)
- `core/tests/vuse.rs` (new)

Deliverable:

- `core/vuse.json` holds plans `token-pass` and `token-pass-plus` with price/granted/window fraction, and the nine featured models with exact documented Token Pass list prices and both tier multipliers from design.md, plus source URL/notes/extracted date. Do not add volatile numbers anywhere else.
- `core/src/vuse.rs` follows `core/src/qwen.rs`: hand statics and `VUSE_JSON: &str = include_str!("../vuse.json")`, no runtime serde_json dependency. Implement every public item listed in design.md's Core API section with the exact names and signatures. `price` bills output+reasoning at output rate, cache read at cache rate, cache write at input rate when present, and computes allowance_usd = list_usd / multiplier. `infer_plan` follows design.md. Include the pricing formula unit tests (including cache write, reasoning, deepseek, glm, kimi, plus tier).
- `core/tests/vuse.rs`: parse `vuse.json` and assert every static matches the JSON field by field, assert all nine ids and multipliers, equivalent full-month list coverage values from design.md, and price examples. Match the style of `core/tests/qwen.rs`.
- Run `cargo test -p cmduse-core` and `cargo fmt --all -- --check` in the foreground; both must pass.

Never commit, push, tag or publish. Use `rg`/`fd` with explicit paths, never `grep`, `find` or `sed`. Never use `agent-desktop`, never move the cursor or synthesize input on the user's screen.

DO NOT WASTE TURNS: do as much as possible in one turn/response, batch every independent call, chain dependent steps, never yield between them.
