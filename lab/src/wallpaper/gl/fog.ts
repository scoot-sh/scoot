// The golden and blue hours' height fog: fog whose density falls with
// height as e^(-b y), integrated in closed form along the ray from the
// camera. draw.ts puts HEIGHT_FOG_GLSL in the lit terrain shader; heightFog
// is the same math in JS, in float32 like the GPU, for the tests.
//
// Overflow-safe by construction: every exponential is e^(-b h) of a height
// h >= 0 (the camera and the land are never below 0, and so is every point
// of the straight ray between them), so it lies in 0..1. An earlier form
// split it as e^(-b cam.y) times e^(-b rd.y t), and a camera b·cam.y above
// about 88 (flat or low land, a high camera) underflowed the first to 0 and
// overflowed the second to infinity: 0 x Inf, NaN, black land.

/**
 * GLSL: the integral of e^(-b y) ds along the ray from s = t0 to s = t,
 * where the ray starts at height camY and climbs rdY per unit (rd is a
 * unit vector) and reaches height y1 at t. Never negative, never NaN.
 */
export const HEIGHT_FOG_GLSL = `float heightFog(float camY, float rdY, float t0, float t, float y1, float b) {
  float h0 = max(camY + rdY * t0, 0.0);
  float e1 = exp(-b * max(y1, 0.0));
  float k = b * rdY;
  // A level ray (the exponent barely changes along it): the limit.
  if (abs(k * (t - t0)) < 1e-4) return (t - t0) * e1;
  return max((exp(-b * h0) - e1) / k, 0.0);
}
`

const f = Math.fround

/** HEIGHT_FOG_GLSL in JS, every step rounded to float32 as the GPU computes it. */
export function heightFog(camY: number, rdY: number, t0: number, t: number, y1: number, b: number): number {
  const h0 = Math.max(f(f(camY) + f(f(rdY) * f(t0))), 0)
  const e1 = f(Math.exp(f(-f(b) * Math.max(f(y1), 0))))
  const k = f(f(b) * f(rdY))
  const span = f(f(t) - f(t0))
  if (Math.abs(f(k * span)) < 1e-4) return f(span * e1)
  return Math.max(f(f(f(Math.exp(f(-f(b) * h0))) - e1) / k), 0)
}
