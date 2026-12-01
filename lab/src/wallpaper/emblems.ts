// The emblem subjects: one iconic shape in flat fills, for a bold flat
// field (catalog type `emblem`). Each is drawn around (x, y) at a unit `s`
// (half its height, design px) from three colors: the body, a detail (a
// ring, a snowcap, a trunk, the arch's middle band) and a flat highlight
// (a crescent of light on the upper left). A hard shadow is the same
// shapes in one color, offset: no blur, so the subject stays poster-flat.

import { f, type Ctx } from "./svg.ts"

export const EMBLEMS = ["sun", "planet", "peak", "arch", "wave", "tree", "sprout"] as const
export type Emblem = (typeof EMBLEMS)[number]

export const EMBLEM_HELP: Record<Emblem, string> = {
  sun: "a disc with a thin ring (detail)",
  planet: "a disc with a tilted ring (detail) passing in front of it",
  peak: "a mountain with a snowcap (detail) and a lit face",
  arch: "a rainbow arch of three bands (body, detail, highlight)",
  wave: "a curling wave with a foam line (highlight) and a swell (detail)",
  tree: "a lone round tree on a trunk (detail)",
  sprout: "a sprout of two leaves on a stem (detail)",
}

/** Each emblem's size, in units of s: its half-width and its extent above and below y. */
export const EMBLEM_BOX: Record<Emblem, { half: number; up: number; down: number }> = {
  sun: { half: 1.3, up: 1.3, down: 1.3 },
  planet: { half: 2, up: 1, down: 1 },
  peak: { half: 1.4, up: 1, down: 0.75 },
  arch: { half: 1, up: 0.5, down: 0.5 },
  wave: { half: 1.45, up: 1, down: 0.8 },
  tree: { half: 0.75, up: 1, down: 0.95 },
  sprout: { half: 1, up: 1, down: 0.95 },
}

export interface EmblemColors {
  body: string
  detail: string | null
  highlight: string | null
}

/** A crescent highlight on a disc: the disc in the highlight color, the body over it nudged down-right, both clipped to the disc. */
function litDisc(c: Ctx, x: number, y: number, r: number, body: string, highlight: string | null): string {
  if (!highlight) return `<circle cx="${f(x)}" cy="${f(y)}" r="${f(r)}" fill="${body}"/>`
  const id = c.uid("ec")
  c.defs.push(`<clipPath id="${id}"><circle cx="${f(x)}" cy="${f(y)}" r="${f(r)}"/></clipPath>`)
  return `<g clip-path="url(#${id})"><circle cx="${f(x)}" cy="${f(y)}" r="${f(r)}" fill="${highlight}"/><circle cx="${f(x + r * 0.14)}" cy="${f(y + r * 0.14)}" r="${f(r)}" fill="${body}"/></g>`
}

/** The emblem's markup in its colors. */
export function emblem(c: Ctx, kind: Emblem, x: number, y: number, s: number, k: EmblemColors): string {
  const P = (u: number, v: number) => `${f(x + u * s)},${f(y + v * s)}`
  const { body, detail, highlight } = k
  switch (kind) {
    case "sun":
      return (detail ? `<circle cx="${f(x)}" cy="${f(y)}" r="${f(1.25 * s)}" fill="none" stroke="${detail}" stroke-width="${f(0.035 * s)}"/>` : "") + litDisc(c, x, y, s, body, highlight)
    case "planet": {
      // The ring: an ellipse tilted 16 degrees; its back half behind the disc, its front half over it.
      const rot = `rotate(-16 ${f(x)} ${f(y)})`
      const rx = 1.95 * s
      const ry = 0.42 * s
      const w = f(0.11 * s)
      const back = detail ? `<path d="M${f(x - rx)},${f(y)} A${f(rx)},${f(ry)} 0 0 1 ${f(x + rx)},${f(y)}" fill="none" stroke="${detail}" stroke-width="${w}" transform="${rot}"/>` : ""
      const front = detail ? `<path d="M${f(x - rx)},${f(y)} A${f(rx)},${f(ry)} 0 0 0 ${f(x + rx)},${f(y)}" fill="none" stroke="${detail}" stroke-width="${w}" transform="${rot}"/>` : ""
      return back + litDisc(c, x, y, s, body, highlight) + front
    }
    case "peak": {
      const lit = highlight ? `<polygon points="${P(0, -1)} ${P(-1.4, 0.75)} ${P(-0.18, 0.75)}" fill="${highlight}"/>` : ""
      const snow = detail ? `<polygon points="${P(0, -1)} ${P(-0.43, -0.46)} ${P(-0.2, -0.38)} ${P(-0.04, -0.5)} ${P(0.16, -0.36)} ${P(0.4, -0.5)}" fill="${detail}"/>` : ""
      return `<polygon points="${P(0, -1)} ${P(1.4, 0.75)} ${P(-1.4, 0.75)}" fill="${body}"/>${lit}${snow}`
    }
    case "arch": {
      // Three half-annuli standing on y + 0.5 s.
      const by = y + 0.5 * s
      const band = (R: number, r: number, fill: string) => `<path d="M${f(x - R * s)},${f(by)} A${f(R * s)},${f(R * s)} 0 0 1 ${f(x + R * s)},${f(by)} L${f(x + r * s)},${f(by)} A${f(r * s)},${f(r * s)} 0 0 0 ${f(x - r * s)},${f(by)} Z" fill="${fill}"/>`
      return band(1, 0.76, body) + band(0.76, 0.54, detail ?? body) + band(0.54, 0.34, highlight ?? body)
    }
    case "wave": {
      // A swell rising to a crest that curls over to the left.
      const d = `M${P(-1.45, 0.8)} L${P(1.45, 0.8)} C${P(1.45, 0.1)} ${P(1.05, -0.92)} ${P(0.12, -0.98)} C${P(-0.62, -1.02)} ${P(-1.02, -0.5)} ${P(-0.82, -0.08)} C${P(-0.66, 0.24)} ${P(-0.2, 0.22)} ${P(-0.16, -0.12)} C${P(-0.13, -0.38)} ${P(-0.42, -0.42)} ${P(-0.46, -0.24)} C${P(-0.2, -0.62)} ${P(0.5, -0.5)} ${P(0.5, 0.1)} C${P(0.5, 0.4)} ${P(0.1, 0.62)} ${P(-1.45, 0.62)} Z`
      const swell = detail ? `<path d="M${P(-1.45, 0.8)} L${P(1.45, 0.8)} L${P(1.45, 0.55)} C${P(0.9, 0.4)} ${P(0.4, 0.7)} ${P(-0.2, 0.6)} C${P(-0.7, 0.52)} ${P(-1.1, 0.62)} ${P(-1.45, 0.58)} Z" fill="${detail}"/>` : ""
      const foam = highlight ? `<path d="M${P(1.05, -0.55)} C${P(0.7, -0.88)} ${P(0.0, -0.95)} ${P(-0.5, -0.7)}" fill="none" stroke="${highlight}" stroke-width="${f(0.07 * s)}" stroke-linecap="round"/>` : ""
      return `<path d="${d}" fill="${body}"/>${swell}${foam}`
    }
    case "tree": {
      const trunk = `<path d="M${P(-0.07, 0.95)} L${P(-0.05, 0.1)} L${P(0.05, 0.1)} L${P(0.07, 0.95)} Z" fill="${detail ?? body}"/>`
      return trunk + litDisc(c, x, y - 0.28 * s, 0.72 * s, body, highlight)
    }
    case "sprout": {
      const stem = `<path d="M${P(0, 0.95)} C${P(0.02, 0.5)} ${P(-0.04, 0.2)} ${P(0, -0.1)}" fill="none" stroke="${detail ?? body}" stroke-width="${f(0.07 * s)}" stroke-linecap="round"/>`
      // A leaf from the stem's top to its tip, a vesica of two quadratic arcs.
      const leaf = (tu: number, tv: number, bend: number) => {
        const mu = tu / 2
        const mv = -0.1 + (tv + 0.1) / 2
        const nu = -(tv + 0.1)
        const nv = tu
        const len = Math.hypot(nu, nv) || 1
        const o = (bend * 0.5) / len
        return { d: `M${P(0, -0.1)} Q${P(mu + nu * o, mv + nv * o)} ${P(tu, tv)} Q${P(mu - nu * o, mv - nv * o)} ${P(0, -0.1)} Z`, rib: `M${P(0, -0.1)} Q${P(mu + nu * o * 0.25, mv + nv * o * 0.25)} ${P(tu * 0.85, -0.1 + (tv + 0.1) * 0.85)}` }
      }
      const L = leaf(-0.95, -0.6, 0.62)
      const R = leaf(0.88, -0.95, -0.62)
      const rib = (d: string) => (highlight ? `<path d="${d}" fill="none" stroke="${highlight}" stroke-width="${f(0.03 * s)}" stroke-linecap="round"/>` : "")
      return `${stem}<path d="${L.d}" fill="${body}"/>${rib(L.rib)}<path d="${R.d}" fill="${body}"/>${rib(R.rib)}`
    }
  }
}
