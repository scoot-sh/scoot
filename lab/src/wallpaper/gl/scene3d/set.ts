// The scene3d layer's room: a desk (a gridded top for smooth contact AO,
// its edges and legs), a back wall with an optional window hole (its
// reveal, frame, mullions and sill), and a floor. The window's glass is
// nothing at all: the hole stays transparent in the bitmap, so the layers
// before the scene3d layer (the scene's own sky and sun) are the view outside.
// Pure: the same calls count (validator) and build (renderer).

import { SURF, type MeshBuilder } from "./mesh.ts"

export interface DeskSet {
  x: number
  z: number
  w: number
  d: number
  /** The top's height above the floor. */
  y: number
  thick: number
  grain: number
  legs: boolean
}
export interface WallSet {
  z: number
}
export interface WindowSet {
  /** The opening's center and size, meters. */
  x: number
  y: number
  w: number
  h: number
  /** Vertical and horizontal mullion bars. */
  mullions: [number, number]
  sill: boolean
  /** How deep the opening's reveal runs back into the wall. */
  depth: number
  glass: "clear"
}
export interface SetGeometry {
  desk: DeskSet | null
  wall: WallSet | null
  floor: boolean
  window: WindowSet | null
}

/** The set's color slots (part indices of its geometry). */
export const SET_PARTS = ["deskTop", "deskEdge", "wall", "floor", "frame"] as const
const part = (n: (typeof SET_PARTS)[number]) => SET_PARTS.indexOf(n)

/** How far the wall and floor reach: past any framing a scene can ask for. */
export const ROOM = { half: 8, height: 6, depth: 8 } as const
/** Grid steps: fine near the props (smooth AO), coarse beyond. */
const DESK_CELL = 0.02
const WALL_FINE = 0.05
const COARSE = 0.5

/** Sorted grid lines from lo to hi: `fine` apart inside [f0, f1], `coarse` apart outside, plus every `extra` line. */
export function gridLines(lo: number, hi: number, f0: number, f1: number, fine: number, coarse: number, extra: number[] = []): number[] {
  const out = new Set<number>([lo, hi, ...extra.filter((e) => e > lo && e < hi)])
  for (let v = lo; v < hi; v += coarse) out.add(round(v))
  const a = Math.max(lo, f0)
  const b = Math.min(hi, f1)
  for (let i = 0, v = a; v < b; v = a + ++i * fine) out.add(round(v))
  if (b > a) out.add(round(b))
  return [...out].sort((x, y) => x - y)
}
// Grid lines are rounded to 0.1 mm so near-duplicates collapse to one.
const round = (v: number) => Math.round(v * 1e4) / 1e4

/** A grid of quads on a plane: `at(u, v)` places a point; `skip` drops a cell. */
function grid(b: MeshBuilder, us: number[], vs: number[], at: (u: number, v: number) => [number, number, number], n: [number, number, number], skip?: (u0: number, u1: number, v0: number, v1: number) => boolean) {
  const base = b.verts
  for (const v of vs)
    for (const u of us) {
      const p = at(u, v)
      b.vert(p[0], p[1], p[2], n[0], n[1], n[2], p[0], p[2])
    }
  const row = us.length
  for (let j = 0; j + 1 < vs.length; j++)
    for (let i = 0; i + 1 < us.length; i++) {
      if (skip?.(us[i]!, us[i + 1]!, vs[j]!, vs[j + 1]!)) continue
      const a = base + j * row + i
      b.quad(a, a + 1, a + row + 1, a + row)
    }
}

function box(b: MeshBuilder, x: number, y: number, z: number, sx: number, sy: number, sz: number) {
  b.push()
  b.translate(x, y, z)
  b.box(sx, sy, sz)
  b.pop()
}

/** Build (or count) the set. `focusX` is where the fine wall and floor grids center (the scene's props). */
export function buildSet(s: SetGeometry, b: MeshBuilder, focusX = 0) {
  b.seed = 0
  const d = s.desk
  if (d) {
    // The top: a fine grid (its quads wind to face up), the grain along x.
    b.part = part("deskTop")
    b.surf = SURF.wood * 8
    const xs = gridLines(d.x - d.w / 2, d.x + d.w / 2, -Infinity, Infinity, Math.max(DESK_CELL, d.w / 200), COARSE)
    const zs = gridLines(d.z - d.d / 2, d.z + d.d / 2, -Infinity, Infinity, Math.max(DESK_CELL, d.d / 100), COARSE)
    grid(b, xs, [...zs].reverse(), (u, v) => [u, d.y, v], [0, 1, 0])
    // Edges and legs.
    b.part = part("deskEdge")
    box(b, d.x, d.y - d.thick / 2 - 0.0005, d.z, d.w, d.thick - 0.001, d.d)
    if (d.legs && d.y > 0.1) {
      const lx = d.w / 2 - 0.06
      const lz = d.d / 2 - 0.06
      for (const [sx, sz] of [
        [1, 1],
        [-1, 1],
        [-1, -1],
        [1, -1],
      ] as const)
        box(b, d.x + sx * lx, (d.y - d.thick) / 2, d.z + sz * lz, 0.05, d.y - d.thick, 0.05)
    }
  }
  if (s.wall) {
    const z = s.wall.z
    const w = s.window
    b.part = part("wall")
    b.surf = SURF.plain * 8
    const hole = w ? { x0: w.x - w.w / 2, x1: w.x + w.w / 2, y0: w.y - w.h / 2, y1: w.y + w.h / 2 } : null
    // The wall reaches ROOM.half either side of the props, and always past the window.
    const x0 = Math.min(focusX - ROOM.half, hole ? hole.x0 - 1 : Infinity)
    const x1 = Math.max(focusX + ROOM.half, hole ? hole.x1 + 1 : -Infinity)
    const xs = gridLines(x0, x1, focusX - 2, focusX + 2, WALL_FINE * 2, COARSE, hole ? [hole.x0, hole.x1] : [])
    const ys = gridLines(0, ROOM.height, 0, 2.6, WALL_FINE * 2, COARSE, hole ? [hole.y0, hole.y1] : [])
    grid(b, xs, ys, (u, v) => [u, v, z], [0, 0, 1], hole ? (u0, u1, v0, v1) => u0 >= hole.x0 - 1e-6 && u1 <= hole.x1 + 1e-6 && v0 >= hole.y0 - 1e-6 && v1 <= hole.y1 + 1e-6 : undefined)
    if (w && hole) {
      // The reveal: four faces running back from the wall, facing into the opening.
      const back = z - w.depth
      const face = (a: [number, number, number], c: [number, number, number], n: [number, number, number]) => {
        const p0 = b.vert(a[0], a[1], z, ...n)
        const p1 = b.vert(c[0], c[1], z, ...n)
        const p2 = b.vert(c[0], c[1], back, ...n)
        const p3 = b.vert(a[0], a[1], back, ...n)
        b.quad(p0, p1, p2, p3)
      }
      face([hole.x0, hole.y1, 0], [hole.x0, hole.y0, 0], [1, 0, 0])
      face([hole.x1, hole.y0, 0], [hole.x1, hole.y1, 0], [-1, 0, 0])
      face([hole.x0, hole.y0, 0], [hole.x1, hole.y0, 0], [0, 1, 0])
      face([hole.x1, hole.y1, 0], [hole.x0, hole.y1, 0], [0, -1, 0])
      // The frame around the opening and its mullions, set back into the reveal.
      b.part = part("frame")
      const t = 0.045
      const fz = z - Math.min(w.depth * 0.5, 0.08)
      const fd = 0.05
      box(b, w.x, hole.y1 - t / 2, fz, w.w, t, fd)
      box(b, w.x, hole.y0 + t / 2, fz, w.w, t, fd)
      box(b, hole.x0 + t / 2, w.y, fz, t, w.h - 2 * t, fd)
      box(b, hole.x1 - t / 2, w.y, fz, t, w.h - 2 * t, fd)
      const m = 0.028
      for (let i = 1; i <= w.mullions[0]; i++) box(b, hole.x0 + (i * w.w) / (w.mullions[0] + 1), w.y, fz, m, w.h - 2 * t, fd * 0.8)
      for (let i = 1; i <= w.mullions[1]; i++) box(b, w.x, hole.y0 + (i * w.h) / (w.mullions[1] + 1), fz, w.w - 2 * t, m, fd * 0.8)
      if (w.sill) box(b, w.x, hole.y0 - 0.015, z + 0.05, w.w + 0.12, 0.03, 0.1 + 0.002)
    }
  }
  if (s.floor) {
    b.part = part("floor")
    b.surf = SURF.plain * 8
    const z0 = s.wall ? s.wall.z : -ROOM.depth
    const xs = gridLines(-ROOM.half + focusX, ROOM.half + focusX, focusX - 2, focusX + 2, 0.1, COARSE)
    const zs = gridLines(z0, z0 + ROOM.depth, z0, z0 + 2.5, 0.1, COARSE)
    grid(b, xs, [...zs].reverse(), (u, v) => [u, 0, v], [0, 1, 0])
  }
}
