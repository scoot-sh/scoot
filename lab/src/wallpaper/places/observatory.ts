// An observatory: a white dome on its drum with the slit open and a faint
// warm light inside, and a door with a small lamp. Drawn by `building` with
// kind "observatory", standing on the ground the way the cabin does.
//
// The slit is a band of constant width over the dome, turned a little toward
// the viewer's right, seen in true projection: each edge is where a plane
// parallel to the slit's centerline cuts the hemisphere (a half-ellipse on
// screen), from the dome's base up to where it passes over the top and out
// of sight (it meets the dome's outline there). So it reads as a slit in a
// sphere, not a stripe painted on a half-disc.

import { glow } from "../prims.ts"
import { f, type Ctx } from "../svg.ts"

/** How far the dome is turned (radians): the slit's centerline faces this far right of the viewer. */
const TURN = 0.45

export interface ObservatoryColors {
  /** The drum's walls and the dome's lip. */
  body: string
  /** The dome. */
  dome: string
  /** The slit's interior and the door. */
  slit: string
  /** The light: the door lamp and the glow inside the slit. */
  light: string
}

/** Width of the observatory at size 1, design px (the dome's lip, its widest part). */
export const OBSERVATORY_W = 64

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
 * An observatory standing at (x, y) (y is the ground), at scale `s`, with
 * the slit `slit` open (0 closed: a seam; 1 a fifth of the dome wide).
 */
export function observatory(c: Ctx, x: number, y: number, s: number, slit: number, col: ObservatoryColors): string {
  const drumW = 56 * s
  const drumH = 22 * s
  const lipH = 3 * s
  const r = 29 * s
  const cy = y - drumH - lipH
  // The drum runs a little into the ground, so a slope never shows a gap under it.
  const foot = y + 4 * s
  const dome = `M${f(x - r)} ${f(cy)}A${f(r)} ${f(r)} 0 0 1 ${f(x + r)} ${f(cy)}Z`
  // The drum, the lip, and the dome's shape again in the body color: the
  // dome over it is shaded by letting this show through its far side.
  let svg = `<path d="M${f(x - drumW / 2)} ${f(foot)}V${f(y - drumH)}H${f(x + drumW / 2)}V${f(foot)}Z M${f(x - (OBSERVATORY_W * s) / 2)} ${f(y - drumH)}V${f(cy)}H${f(x + (OBSERVATORY_W * s) / 2)}V${f(y - drumH)}Z ${dome}" fill="${col.body}"/>`
  const shade = c.uid("o")
  c.defs.push(`<linearGradient id="${shade}" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="${col.dome}" stop-opacity="0.7"/><stop offset="0.5" stop-color="${col.dome}"/></linearGradient>`)
  svg += `<path d="${dome}" fill="url(#${shade})"/>`
  // The door, left of center (the slit turns right), and its lamp above it.
  const doorX = x - 14 * s
  const doorW = 8 * s
  const doorH = 13 * s
  const door = `M${f(doorX - doorW / 2)} ${f(y)}V${f(y - doorH)}H${f(doorX + doorW / 2)}V${f(y)}Z`
  const half = Math.min(1, Math.max(0, slit)) * r * 0.2
  if (half > 0.25) {
    const L = edge(x, cy, r, -half)
    const R = edge(x, cy, r, half)
    const band = `M${f(L.foot[0])} ${f(L.foot[1])}A${f(L.a)} ${f(L.b)} 0 0 0 ${f(L.exit[0])} ${f(L.exit[1])}A${f(r)} ${f(r)} 0 0 1 ${f(R.exit[0])} ${f(R.exit[1])}A${f(R.a)} ${f(R.b)} 0 0 1 ${f(R.foot[0])} ${f(R.foot[1])}Z`
    svg += `<path d="${band}${door}" fill="${col.slit}"/>`
    // The warm light inside, strongest low in the slit where the telescope stands.
    const id = c.uid("o")
    c.defs.push(`<linearGradient id="${id}" x1="0" y1="1" x2="0" y2="0"><stop offset="0" stop-color="${col.light}" stop-opacity="0.7"/><stop offset="0.55" stop-color="${col.light}" stop-opacity="0.18"/><stop offset="1" stop-color="${col.light}" stop-opacity="0"/></linearGradient>`)
    svg += `<path d="${band}" fill="url(#${id})"/>`
  } else {
    // Closed: the shutter's seam along the slit's centerline, and the door.
    const M = edge(x, cy, r, 0)
    svg += `<path d="${door}" fill="${col.slit}"/><path d="M${f(M.foot[0])} ${f(M.foot[1])}A${f(M.a)} ${f(M.b)} 0 0 0 ${f(M.exit[0])} ${f(M.exit[1])}" fill="none" stroke="${col.slit}" stroke-width="${f(Math.max(0.6, 0.8 * s))}" stroke-opacity="0.5"/>`
  }
  const lampY = y - doorH - 4 * s
  svg += glow(c, doorX, lampY, 16 * s, col.light, 0.55, 12 * s)
  svg += `<circle cx="${f(doorX)}" cy="${f(lampY)}" r="${f(1.6 * s)}" fill="${col.light}"/>`
  return svg
}
