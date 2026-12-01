// The bake's page script with the fixture stages registered: what
// scripts/style-check.cjs and gl-determinism.cjs --styles bundle (with the
// fixture that does not compile, which only style-check.cjs names).

import { registerStage } from "../../src/wallpaper/chain/registry.ts"
import { broken, registerFixtureStages } from "./fixture-stages.ts"

export * from "../../src/wallpaper/chain/page.ts"

registerFixtureStages()
registerStage(broken)
