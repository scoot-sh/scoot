// An observatory: a white dome on its drum with the slit open, a warm light
// inside it that spills a faint beam up into the sky, the sky's light along
// the dome's rim, and a door with a lamp that pools light on the ground.
// Drawn by `building` with kind "observatory", standing on the ground the
// way the cabin does.
//
// The slit is a band of constant width over the dome, turned a little toward
// the viewer's right, seen in true projection: each edge is where a plane
// parallel to the slit's centerline cuts the hemisphere (a half-ellipse on
// screen), from the dome's base up to where it passes over the top and out
// of sight (it meets the dome's outline there). So it reads as a slit in a
// sphere, not a stripe painted on a half-disc.

import { mixOklab } from "../../tokens/color.ts"
import { glow } from "../prims.ts"
import { f, radial, type Ctx } from "../svg.ts"

/** How far the dome is turned (radians): the slit's centerline faces this far right of the viewer. */
const TURN = 0.45

/** The observatory's scale at size 1 against the cabin's units: it is the scene's subject, so larger. */
export const OBSERVATORY_SCALE = 1.4

/** Elements an observatory draws, at most (the building's estimate for this kind). */
export const OBSERVATORY_ELEMENTS = 10

export interface ObservatoryColors {
  /** The drum's walls and the dome's lip. */
  body: string
  /** The dome's lit side (its shadow side mixes it toward the body). */
  dome: string
  /** The slit's interior and the door. */
  slit: string
  /** The warm light: the slit's glow and beam, the door lamp and its pool. */
  light: string
  /** The sky's light along the dome's rim, or none. */
  rim?: string
}

/**
 * One edge of the slit, the plane at signed offset `c` from the slit's
 * centerline: its foot on the dome's base and where it leaves sight over the
 * top, plus its half-ellipse's radii.
 */
function edge(x: number, cy: number, r: number, c: number) {
  const q = Math.sqrt(Math.max(0, r * r - c * c))
  const a = q * Math.sin(TURN)
  // Where the edge passes behind the dome: its depth toward the viewer is 0.
  const t = Math.acos(Math.max(-1, Math.min(1, q > 0 ? (c * Math.tan(TURN)) / q : 1)))
  const x0 = x + c * Math.cos(TURN)
  return { foot: [x0 + a, cy] as const, exit: [x0 + a * Math.cos(t), cy - q * Math.sin(t)] as const, a, b: q }
}

/**
 * An observatory standing at (x, y) (y is the ground), at size `size`, with
 * the slit `slit` open (0 closed: a seam; 1 a fifth of the dome wide).
 * `ground` gives the ground's height elsewhere (its drum reaches down to it).
 */
export function observatory(c: Ctx, x: number, y: number, size: number, slit: number, col: ObservatoryColors, ground?: (x: number) => number): string {
  const s = size * OBSERVATORY_SCALE
  const drumW = 56 * s
  const drumH = 22 * s
  const lipW = 64 * s
  const lipH = 3 * s
  const r = 29 * s
  const cy = y - drumH - lipH
  // The drum runs a little into the ground, down to the lower of the ground
  // under its two sides, so a slope never shows a gap under it.
  const foot = Math.max(y, ground?.(x - drumW / 2) ?? y, ground?.(x + drumW / 2) ?? y) + 4 * s
  const open = Math.min(1, Math.max(0, slit))
  const half = open * r * 0.2
  const L = edge(x, cy, r, -half)
  const R = edge(x, cy, r, half)
  let svg = ""
  // The beam: the slit's light rising faintly into the sky, behind the dome.
  if (half > 0.25) {
    const top = (L.exit[0] + R.exit[0]) / 2
    svg += glow(c, top + 6 * s, cy - r - 34 * s, 16 * s, col.light, 0.16 * open + 0.06, 62 * s)
  }
  const dome = `M${f(x - r)} ${f(cy)}A${f(r)} ${f(r)} 0 0 1 ${f(x + r)} ${f(cy)}Z`
  svg += `<path d="M${f(x - drumW / 2)} ${f(foot)}V${f(y - drumH)}H${f(x + drumW / 2)}V${f(foot)}Z M${f(x - lipW / 2)} ${f(y - drumH)}V${f(cy)}H${f(x + lipW / 2)}V${f(y - drumH)}Z" fill="${col.body}"/>`
  // The dome lit from the upper left (the sky), its shadow side mixed toward the body.
  const shade = c.uid("o")
  c.defs.push(
    `<linearGradient id="${shade}" x1="0.1" y1="0" x2="0.95" y2="0.75"><stop offset="0" stop-color="${col.dome}"/><stop offset="0.45" stop-color="${mixOklab(col.dome, col.body, 0.18)}"/><stop offset="1" stop-color="${mixOklab(col.dome, col.body, 0.62)}"/></linearGradient>`,
  )
  svg += `<path d="${dome}" fill="url(#${shade})"/>`
  // The rim: the sky's light caught along the shadow side's edge (upper
  // right), where it reads against the shade.
  if (col.rim) {
    const a0 = Math.PI * 1.6
    const a1 = Math.PI * 1.97
    svg += `<path d="M${f(x + r * Math.cos(a0))} ${f(cy + r * Math.sin(a0))}A${f(r)} ${f(r)} 0 0 1 ${f(x + r * Math.cos(a1))} ${f(cy + r * Math.sin(a1))}" fill="none" stroke="${col.rim}" stroke-width="${f(Math.max(0.8, 1.1 * s))}" stroke-opacity="0.8" stroke-linecap="round"/>`
  }
  // The door, left of center (the slit turns right), and its lamp above it.
  const doorX = x - 14 * s
  const doorW = 8 * s
  const doorH = 13 * s
  // The door stands on the ground under it (a slope runs down past the dome's foot).
  const doorY = Math.min(foot - 4 * s, Math.max(y, ground?.(doorX) ?? y))
  const door = `M${f(doorX - doorW / 2)} ${f(doorY)}V${f(doorY - doorH)}H${f(doorX + doorW / 2)}V${f(doorY)}Z`
  if (half > 0.25) {
    const band = `M${f(L.foot[0])} ${f(L.foot[1])}A${f(L.a)} ${f(L.b)} 0 0 0 ${f(L.exit[0])} ${f(L.exit[1])}A${f(r)} ${f(r)} 0 0 1 ${f(R.exit[0])} ${f(R.exit[1])}A${f(R.a)} ${f(R.b)} 0 0 1 ${f(R.foot[0])} ${f(R.foot[1])}Z`
    svg += `<path d="${band}${door}" fill="${col.slit}"/>`
    // The warm light inside, strongest low in the slit where the telescope stands.
    const id = c.uid("o")
    c.defs.push(
      `<linearGradient id="${id}" x1="0" y1="1" x2="0" y2="0"><stop offset="0" stop-color="${col.light}" stop-opacity="0.95"/><stop offset="0.5" stop-color="${col.light}" stop-opacity="0.45"/><stop offset="1" stop-color="${col.light}" stop-opacity="0.1"/></linearGradient>`,
    )
    svg += `<path d="${band}" fill="url(#${id})"/>`
  } else {
    // Closed: the shutter's seam along the slit's centerline, and the door.
    const M = edge(x, cy, r, 0)
    svg += `<path d="${door}" fill="${col.slit}"/><path d="M${f(M.foot[0])} ${f(M.foot[1])}A${f(M.a)} ${f(M.b)} 0 0 0 ${f(M.exit[0])} ${f(M.exit[1])}" fill="none" stroke="${col.slit}" stroke-width="${f(Math.max(0.6, 0.8 * s))}" stroke-opacity="0.5"/>`
  }
  // The lamp's pool of light on the ground before the door.
  const pool = radial(c, [
    [0, col.light, 0.42],
    [0.5, col.light, 0.14],
    [1, col.light, 0],
  ])
  svg += `<ellipse cx="${f(doorX)}" cy="${f(doorY + 1.5 * s)}" rx="${f(24 * s)}" ry="${f(4.5 * s)}" fill="url(#${pool})"/>`
  const lampY = doorY - doorH - 4 * s
  svg += glow(c, doorX, lampY, 16 * s, col.light, 0.6, 12 * s)
  svg += `<circle cx="${f(doorX)}" cy="${f(lampY)}" r="${f(1.6 * s)}" fill="${col.light}"/>`
  return svg
}
