import type { GapEffect } from "../types"

export default {
  id: "procedural-wallpaper",
  title: "Procedural wallpaper",
  description:
    "The wallpaper drawn from a scene spec (lab.wallpaper-scene: layers of primitives colored by palette roles, so it re-themes with the look) or a gradient (lab.wallpaper-gradient). scootbg draws a color or an image today, so natively the spec ships as its rasterized WebP. The shader, terrain3d and scene3d layers are bake-only: the lab draws them with WebGL2 (three.js) into the WebP, and nothing native can draw them (no scene renderer, and no GPU dependency in scootbg). The filter layers (duotone, pixelate, outline) and the flat and line-art layers (fill, emblem, linework) are plain SVG, so they bake into the same WebP; natively they need the same scene renderer, plus feDisplacementMap, feMorphology and feComponentTransfer equivalents.",
  cost: "free",
  cheaperPath:
    "scootbg would rasterize the spec once at wallpaper-set time, on its worker: the flagship scenes are 1-190 KiB of SVG and take 0.3-0.6 s at 1080p and 1-2 s at 4K in Chromium's rasterizer (a tiny-skia or resvg path is the same order), then free per frame. Its real costs are a vector rasterizer in scootbg and blur/turbulence filters, which the spec bounds with a raster budget (8 full-canvas filter passes, a water mirror doubling everything before it). The shader, terrain3d and scene3d layers would need CPU ports of their programs (rain included), heightfield and lit 3D still (a software rasterizer with a shadow pass), of terrain3d's shapes (dunes, mesas, snowfield: their height functions and the strata and snow shading), and of its golden and blue hours (the shadow bake and the lit shading) (https://linear.app/yackey-labs/issue/YAC-429). The filter layers are per-pixel passes over the canvas once (pixelate's sampling and dither, outline's two morphology passes), the same order as a blur.",
  tokens: ["lab.wallpaper-scene", "lab.wallpaper-gradient"],
  surfaces: ["wallpaper"],
  rendered: true,
} satisfies GapEffect
