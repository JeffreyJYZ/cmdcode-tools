# AGENTS.md

## The sidebar's six families

- **The sidebar has six families**: `rows.ts` (Command Code), `zen.ts` (Go/Zen), `ark.ts` (ARK), `od-rows.ts` (OpenDesign, alongside `od.ts` for the projection), `qwen.ts` (Qwen Cloud), `vuse.ts` (Vercel Token Pass); `useRows` keys the OpenDesign family by `isOpenDesignProvider` (a prefix on `OPEN_DESIGN_PROVIDER_ID`, so both `open-design` and the hand-written `open-design-tmp` count — an equality match left every turn on the hand-written spelling with no section), and only that kind spawns `oduse`; `qwen.ts` spawns `quse` and `vuse.ts` spawns `vuse` on the polled sidebar path.
