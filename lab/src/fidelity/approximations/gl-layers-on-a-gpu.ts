import type { LabApproximation } from "../types"

export default {
  id: "gl-layers-on-a-gpu",
  what: "A scene's shader, terrain3d and scene3d layers are drawn by the browser's WebGL, and the lab's export bakes its WebP in the browser that exports it, so scootbg shows the pixels that browser drew. A real GPU and SwiftShader (headless Chromium, which the engine's checks draw with) can differ in the last bit of a float (a level here and there; in a scene3d layer a shadow edge or a poster band's edge can move by a pixel; in a rain layer a drop's rim; in a sea one of its sparks a cell over, where a pixel sits on a cell's edge; in a clouds layer a cloud's edge by a level, in a mist layer a wisp's edge by a level, in an aurora layer a ray's edge by a level, in a nebula layer a star's or the moon's edge by a level), which no eye sees. The contours and grooves programs also read screen-space derivatives, which a GPU may take per pixel where SwiftShader takes them per 2x2 quad: their anti-aliased edges can differ by a fraction of a pixel.",
} satisfies LabApproximation
