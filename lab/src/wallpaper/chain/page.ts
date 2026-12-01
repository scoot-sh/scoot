// The bake's page script (window.scootGl, bundled by scripts/bake.cjs): the
// GL layers' renderer and the style chain's runner, which share it.

export * from "../gl/draw.ts"
export { chainCache, idImage, idPixels, runChain, styleCanvas } from "./run.ts"
export { idView, resolveIds } from "./gbuffer.ts"
