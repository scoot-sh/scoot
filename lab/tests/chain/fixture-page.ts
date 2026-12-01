// The bake's page script with the fixture stages registered: what
// scripts/style-check.cjs and gl-determinism.cjs --styles bundle.

import { registerFixtureStages } from "./fixture-stages.ts"

export * from "../../src/wallpaper/chain/page.ts"

registerFixtureStages()
