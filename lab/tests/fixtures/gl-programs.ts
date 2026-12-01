// Test-only shader programs: they prove the shared enablers end to end
// (density output, resolution, the sun and horizon uniforms, fbmD) before a
// shipped program uses them. Not in PROGRAMS: no scene can name one. The
// scripts draw them through draw.ts's fixture argument
// (scripts/gl-determinism.cjs), and a page can swap one in for a shader
// layer's program with setGlDrawer (the enabler screenshots).

import type { ProgramDef } from "../../src/wallpaper/gl/programs.ts"

/**
 * A fog bank: densest at the scene's horizon, thinning and fraying upward
 * over `uH * 0.3`, lit on the slopes that face the sun (fbmD's gradient, no
 * second sample) and warmest near it. colors: shade, body, lit.
 */
export const FOG_FIXTURE: ProgramDef = {
  output: "density",
  body: `
vec4 shadeA(vec2 p) {
  vec2 q = field(p);
  vec3 n = fbmD(q);
  float above = max(uHorizon - p.y, 0.0) / (uH * 0.3);
  float body = exp(-above * 2.2) * (1.0 - smoothstep(0.0, 0.2, (p.y - uHorizon) / uH - 0.1));
  float d = smoothstep(0.15, 0.75, (0.5 + 0.5 * n.x * uContrast) * body + 0.35 * body);
  // The field's gradient in design px (chain rule through field()).
  vec2 g = (n.yz * uRot) * (uScale / uW);
  vec2 toSun = normalize(uSun - p + vec2(0.0, 1e-3));
  float facing = clamp(0.5 + 0.5 * dot(g, toSun) * uW * 0.35 / max(uScale, 0.2), 0.0, 1.0);
  float near = exp(-length(uSun - p) / (uW * 0.18));
  vec3 c = mix(mix(uColors[0], uColors[1], facing), uColors[2], clamp(0.65 * near + 0.35 * facing * near, 0.0, 1.0));
  return vec4(c * d, d);
}`,
}
