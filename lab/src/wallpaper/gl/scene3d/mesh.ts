// The scene3d layer's geometry builder: hand-built typed arrays (boxes,
// lathes, rounded prisms, tubes along a Catmull-Rom curve), pure and
// DOM-free, so the validator can count a prop's triangles exactly and Node
// can hash its geometry without a browser. three.js is not imported here:
// the lab loads three lazily with the first GL draw, and the validator runs
// on every edit.
//
// A builder in count mode records only how many vertices and triangles the
// same calls would make, so a prop's exact triangle count comes from the
// one build function that also makes its geometry (no second, hand-kept
// formula to drift). Topology never depends on the seed, only on params.

/** A point or direction in meters, y up. */
export type Vec3 = [number, number, number]

/** Surface codes the fragment shader branches on (scene3d/shaders.ts). */
export const SURF = {
  plain: 0,
  wood: 1,
  vinyl: 2,
  label: 3,
  sleeve: 4,
  metal: 5,
  gloss: 6,
  /** A VU meter's face: its scale, red zone and needle at the seed's level (uv 0..1 across a face VU_ASPECT wide for 1 high). */
  vu: 7,
} as const
/** The width of a VU meter's face for a height of 1: the shader draws its scale for this shape. */
export const VU_ASPECT = 1.6
export type Surf = (typeof SURF)[keyof typeof SURF]

/** A built mesh in its own frame: meters, y up, origin at the base's center. */
export interface PropMesh {
  positions: Float32Array
  normals: Float32Array
  /** Per vertex: a surface's own coordinates (a disc's x, z offset in meters; a face's 0..1). */
  uvs: Float32Array
  /** Per vertex: the index of the part (its color slot). */
  parts: Uint8Array
  /** Per vertex: surface code times 8 plus a variant (a label's art, a sleeve's family). */
  surfs: Uint8Array
  /** Per vertex: a small seed for the surface's pattern (a sleeve's art). */
  seeds: Uint16Array
  indices: Uint32Array
}

/** A rotation (3x3, row-major) and a translation. */
interface Frame {
  r: number[]
  t: Vec3
}

const IDENTITY = (): Frame => ({ r: [1, 0, 0, 0, 1, 0, 0, 0, 1], t: [0, 0, 0] })

export class MeshBuilder {
  /** Count mode: only `verts` and `tris` move. */
  readonly counting: boolean
  verts = 0
  tris = 0
  private pos: number[] = []
  private nor: number[] = []
  private uv: number[] = []
  private prt: number[] = []
  private srf: number[] = []
  private sd: number[] = []
  private idx: number[] = []
  private frame: Frame = IDENTITY()
  private stack: Frame[] = []
  /** Current part, surface (code * 8 + variant) and pattern seed for new vertices. */
  part = 0
  surf = 0
  seed = 0

  constructor(counting = false) {
    this.counting = counting
  }

  // --- the transform stack ---------------------------------------------------------

  push() {
    this.stack.push({ r: [...this.frame.r], t: [...this.frame.t] })
  }
  pop() {
    const f = this.stack.pop()
    if (f) this.frame = f
  }
  translate(x: number, y: number, z: number) {
    const [a, b, c, d, e, f, g, h, i] = this.frame.r
    this.frame.t = [this.frame.t[0] + a! * x + b! * y + c! * z, this.frame.t[1] + d! * x + e! * y + f! * z, this.frame.t[2] + g! * x + h! * y + i! * z]
  }
  /** Post-multiply the rotation by `m` (3x3 row-major). */
  private rotate(m: number[]) {
    const a = this.frame.r
    const out = new Array<number>(9)
    for (let r = 0; r < 3; r++) for (let c = 0; c < 3; c++) out[r * 3 + c] = a[r * 3]! * m[c]! + a[r * 3 + 1]! * m[3 + c]! + a[r * 3 + 2]! * m[6 + c]!
    this.frame.r = out
  }
  /** Turn about y by `a` radians (counterclockwise seen from above: +x toward -z). */
  rotateY(a: number) {
    const c = Math.cos(a)
    const s = Math.sin(a)
    this.rotate([c, 0, s, 0, 1, 0, -s, 0, c])
  }
  rotateX(a: number) {
    const c = Math.cos(a)
    const s = Math.sin(a)
    this.rotate([1, 0, 0, 0, c, -s, 0, s, c])
  }
  rotateZ(a: number) {
    const c = Math.cos(a)
    const s = Math.sin(a)
    this.rotate([c, -s, 0, s, c, 0, 0, 0, 1])
  }
  /** Point local +y along `dir` (the turn about it is fixed: local x stays horizontal unless `dir` is near vertical). */
  alignY(dir: Vec3) {
    const y = norm(dir)
    const ref: Vec3 = Math.abs(y[1]) > 0.9 ? [1, 0, 0] : [0, 1, 0]
    const x = norm(cross(y, ref))
    const z = cross(x, y)
    // Columns are the new axes.
    this.rotate([x[0], y[0], z[0], x[1], y[1], z[1], x[2], y[2], z[2]])
  }

  // --- vertices and triangles ------------------------------------------------------

  /** Add a vertex in the current frame; returns its index. */
  vert(x: number, y: number, z: number, nx: number, ny: number, nz: number, u = 0, v = 0): number {
    const i = this.verts++
    if (this.counting) return i
    const { r, t } = this.frame
    this.pos.push(t[0] + r[0]! * x + r[1]! * y + r[2]! * z, t[1] + r[3]! * x + r[4]! * y + r[5]! * z, t[2] + r[6]! * x + r[7]! * y + r[8]! * z)
    const wx = r[0]! * nx + r[1]! * ny + r[2]! * nz
    const wy = r[3]! * nx + r[4]! * ny + r[5]! * nz
    const wz = r[6]! * nx + r[7]! * ny + r[8]! * nz
    const l = Math.hypot(wx, wy, wz) || 1
    this.nor.push(wx / l, wy / l, wz / l)
    this.uv.push(u, v)
    this.prt.push(this.part)
    this.srf.push(this.surf)
    this.sd.push(this.seed)
    return i
  }
  tri(a: number, b: number, c: number) {
    this.tris++
    if (!this.counting) this.idx.push(a, b, c)
  }
  /** Two triangles a-b-c, a-c-d (counterclockwise seen from the front). */
  quad(a: number, b: number, c: number, d: number) {
    this.tri(a, b, c)
    this.tri(a, c, d)
  }

  // --- shapes ----------------------------------------------------------------------

  /**
   * A box centered on the frame's origin, flat-shaded (24 vertices, 12
   * triangles). Each face's uv runs 0..1 across it; `faceSurf` names a
   * face's surface (+x, -x, +y, -y, +z, -z), the builder's own otherwise.
   */
  box(sx: number, sy: number, sz: number, faceSurf?: (face: number) => number) {
    const hx = sx / 2
    const hy = sy / 2
    const hz = sz / 2
    // Each face: normal, then its u and v axes (u x v = normal).
    const faces: [Vec3, Vec3, Vec3][] = [
      [[1, 0, 0], [0, 0, -1], [0, 1, 0]],
      [[-1, 0, 0], [0, 0, 1], [0, 1, 0]],
      [[0, 1, 0], [1, 0, 0], [0, 0, -1]],
      [[0, -1, 0], [1, 0, 0], [0, 0, 1]],
      [[0, 0, 1], [1, 0, 0], [0, 1, 0]],
      [[0, 0, -1], [-1, 0, 0], [0, 1, 0]],
    ]
    const own = this.surf
    faces.forEach(([n, u, v], f) => {
      this.surf = faceSurf ? faceSurf(f) : own
      const c: Vec3 = [n[0] * hx, n[1] * hy, n[2] * hz]
      const eu: Vec3 = [u[0] * hx, u[1] * hy, u[2] * hz]
      const ev: Vec3 = [v[0] * hx, v[1] * hy, v[2] * hz]
      const at = (su: number, sv: number) => this.vert(c[0] + su * eu[0] + sv * ev[0], c[1] + su * eu[1] + sv * ev[1], c[2] + su * eu[2] + sv * ev[2], n[0], n[1], n[2], (su + 1) / 2, (sv + 1) / 2)
      const a = at(-1, -1)
      const b = at(1, -1)
      const cc = at(1, 1)
      const d = at(-1, 1)
      this.quad(a, b, cc, d)
    })
    this.surf = own
  }

  /**
   * A surface of revolution about the frame's y axis: `profile` is [radius,
   * height] points, ordered so the outside is on the right walking along it
   * (up the outside, then inward across the top). Each profile segment is
   * its own ring of `segs` quads with its own normal (crisp creases between
   * segments, smooth around the axis). uv is the vertex's x, z offset from
   * the axis in meters (a disc's polar pattern reads it).
   */
  lathe(profile: readonly [number, number][], segs: number) {
    for (let i = 0; i + 1 < profile.length; i++) {
      const [r0, y0] = profile[i]!
      const [r1, y1] = profile[i + 1]!
      const dr = r1 - r0
      const dy = y1 - y0
      const l = Math.hypot(dr, dy) || 1
      const nr = dy / l
      const ny = -dr / l
      const base = this.verts
      for (let s = 0; s <= segs; s++) {
        // The seam's last ring repeats the first exactly (no float drift).
        const a = s === segs ? 0 : (s / segs) * Math.PI * 2
        const c = Math.cos(a)
        const sn = Math.sin(a)
        this.vert(r0 * c, y0, -r0 * sn, nr * c, ny, -nr * sn, r0 * c, -r0 * sn)
        this.vert(r1 * c, y1, -r1 * sn, nr * c, ny, -nr * sn, r1 * c, -r1 * sn)
      }
      for (let s = 0; s < segs; s++) {
        const a = base + s * 2
        this.quad(a, a + 2, a + 3, a + 1)
      }
    }
  }

  /**
   * A prism over a convex outline (x, z points with positive signed area,
   * as roundedRect makes them) from y0 up to y1, with smooth side normals, an optional bevel of
   * `bevel` m around the top edge and a top cap (a fan from the centroid).
   */
  prism(outline: readonly [number, number][], y0: number, y1: number, bevel = 0, bottom = false) {
    const n = outline.length
    // Outward normals per outline point: the average of its two edges'.
    const nx = new Array<number>(n)
    const nz = new Array<number>(n)
    for (let i = 0; i < n; i++) {
      const [ax, az] = outline[(i + n - 1) % n]!
      const [bx, bz] = outline[i]!
      const [cx, cz] = outline[(i + 1) % n]!
      const e1 = edgeNormal(ax, az, bx, bz)
      const e2 = edgeNormal(bx, bz, cx, cz)
      const l = Math.hypot(e1[0] + e2[0], e1[1] + e2[1]) || 1
      nx[i] = (e1[0] + e2[0]) / l
      nz[i] = (e1[1] + e2[1]) / l
    }
    const top = y1 - bevel
    const ring = (y: number, inset: number, nyMix: number) => {
      const start = this.verts
      for (let i = 0; i <= n; i++) {
        const k = i % n
        const [x, z] = outline[k]!
        const ny = nyMix
        const s = Math.sqrt(Math.max(0, 1 - ny * ny))
        this.vert(x - nx[k]! * inset, y, z - nz[k]! * inset, nx[k]! * s, ny, nz[k]! * s, x, z)
      }
      return start
    }
    // Bottom ring a, top ring b: the quad's winding faces outward.
    const strip = (a: number, b: number) => {
      for (let i = 0; i < n; i++) this.quad(a + i, b + i, b + i + 1, a + i + 1)
    }
    // Sides.
    const s0 = ring(y0, 0, 0)
    const s1 = ring(top, 0, 0)
    strip(s0, s1)
    let rim = 0
    if (bevel > 0) {
      const b0 = ring(top, 0, Math.SQRT1_2)
      const b1 = ring(y1, bevel, Math.SQRT1_2)
      strip(b0, b1)
      rim = bevel
    }
    // Top cap.
    let cx = 0
    let cz = 0
    for (const [x, z] of outline) {
      cx += x / n
      cz += z / n
    }
    const c = this.vert(cx, y1, cz, 0, 1, 0, cx, cz)
    const t0 = this.verts
    for (let i = 0; i < n; i++) {
      const [x, z] = outline[i]!
      this.vert(x - nx[i]! * rim, y1, z - nz[i]! * rim, 0, 1, 0, x, z)
    }
    for (let i = 0; i < n; i++) this.tri(c, t0 + ((i + 1) % n), t0 + i)
    if (bottom) {
      const d = this.vert(cx, y0, cz, 0, -1, 0, cx, cz)
      const u0 = this.verts
      for (let i = 0; i < n; i++) {
        const [x, z] = outline[i]!
        this.vert(x, y0, z, 0, -1, 0, x, z)
      }
      for (let i = 0; i < n; i++) this.tri(d, u0 + i, u0 + ((i + 1) % n))
    }
  }

  /**
   * A tube of `radius` along a polyline (frame coordinates), rings oriented
   * by parallel transport (no twist), `radial` sides, both ends capped.
   */
  tube(path: readonly Vec3[], radius: number, radial: number) {
    const m = path.length
    if (m < 2) return
    const tangents: Vec3[] = path.map((_, i) => norm(sub(path[Math.min(m - 1, i + 1)]!, path[Math.max(0, i - 1)]!)))
    // A first normal perpendicular to the first tangent, then transported.
    let nrm = norm(cross(tangents[0]!, Math.abs(tangents[0]![1]) > 0.9 ? [1, 0, 0] : [0, 1, 0]))
    const frames: [Vec3, Vec3][] = []
    const ring = (i: number, s: number): [Vec3, Vec3] => {
      const [n, b] = frames[i]!
      const a = s % radial === 0 ? 0 : (s / radial) * Math.PI * 2
      const c = Math.cos(a)
      const sn = Math.sin(a)
      const d: Vec3 = [n[0] * c + b[0] * sn, n[1] * c + b[1] * sn, n[2] * c + b[2] * sn]
      const p = path[i]!
      return [[p[0] + d[0] * radius, p[1] + d[1] * radius, p[2] + d[2] * radius], d]
    }
    const rings: number[] = []
    for (let i = 0; i < m; i++) {
      const t = tangents[i]!
      if (i > 0) {
        // Project the last normal onto the new ring's plane.
        const d = dot(nrm, t)
        nrm = norm([nrm[0] - d * t[0], nrm[1] - d * t[1], nrm[2] - d * t[2]])
      }
      frames.push([nrm, cross(t, nrm)])
      rings.push(this.verts)
      for (let s = 0; s <= radial; s++) {
        const [p, d] = ring(i, s)
        this.vert(p[0], p[1], p[2], d[0], d[1], d[2], i / (m - 1), s / radial)
      }
    }
    for (let i = 0; i + 1 < m; i++) for (let s = 0; s < radial; s++) this.quad(rings[i]! + s, rings[i]! + s + 1, rings[i + 1]! + s + 1, rings[i + 1]! + s)
    // Caps: a fan at each end, facing out along the path.
    for (const [end, sign] of [
      [0, -1],
      [m - 1, 1],
    ] as const) {
      const t = tangents[end]!
      const p = path[end]!
      const c = this.vert(p[0], p[1], p[2], t[0] * sign, t[1] * sign, t[2] * sign)
      const r0 = this.verts
      for (let s = 0; s < radial; s++) {
        const [q] = ring(end, s)
        this.vert(q[0], q[1], q[2], t[0] * sign, t[1] * sign, t[2] * sign)
      }
      for (let s = 0; s < radial; s++) {
        const a = r0 + s
        const b = r0 + ((s + 1) % radial)
        if (sign > 0) this.tri(c, a, b)
        else this.tri(c, b, a)
      }
    }
  }

  /** The arrays (throws in count mode: there are none). */
  finish(): PropMesh {
    if (this.counting) throw new Error("a counting builder has no geometry")
    return {
      positions: new Float32Array(this.pos),
      normals: new Float32Array(this.nor),
      uvs: new Float32Array(this.uv),
      parts: new Uint8Array(this.prt),
      surfs: new Uint8Array(this.srf),
      seeds: new Uint16Array(this.sd),
      indices: new Uint32Array(this.idx),
    }
  }
}

/** Outward normal (x, z) of an edge a -> b on a loop of positive signed area in (x, z). */
function edgeNormal(ax: number, az: number, bx: number, bz: number): [number, number] {
  const dx = bx - ax
  const dz = bz - az
  const l = Math.hypot(dx, dz) || 1
  return [dz / l, -dx / l]
}

/**
 * A rounded rectangle w (x) by d (z), corner radius `r`, `segs` steps per
 * corner, with positive signed area in (x, z) (prism's orientation).
 */
export function roundedRect(w: number, d: number, r: number, segs: number): [number, number][] {
  const hx = w / 2
  const hz = d / 2
  const rr = Math.max(0, Math.min(r, hx, hz))
  const out: [number, number][] = []
  const corners: [number, number][] = [
    [hx - rr, hz - rr],
    [-hx + rr, hz - rr],
    [-hx + rr, -hz + rr],
    [hx - rr, -hz + rr],
  ]
  corners.forEach(([cx, cz], k) => {
    for (let s = 0; s <= segs; s++) {
      const a = ((k + s / segs) * Math.PI) / 2
      out.push([cx + rr * Math.cos(a), cz + rr * Math.sin(a)])
    }
  })
  return out
}

/** Points along a uniform Catmull-Rom spline through `ctrl` (ends repeated), `per` steps per span. */
export function catmullRom(ctrl: readonly Vec3[], per: number): Vec3[] {
  const out: Vec3[] = []
  const n = ctrl.length
  for (let i = 0; i + 1 < n; i++) {
    const p0 = ctrl[Math.max(0, i - 1)]!
    const p1 = ctrl[i]!
    const p2 = ctrl[i + 1]!
    const p3 = ctrl[Math.min(n - 1, i + 2)]!
    for (let s = 0; s < per; s++) {
      const t = s / per
      const t2 = t * t
      const t3 = t2 * t
      const k = (a: number, b: number, c: number, d: number) => 0.5 * (2 * b + (-a + c) * t + (2 * a - 5 * b + 4 * c - d) * t2 + (-a + 3 * b - 3 * c + d) * t3)
      out.push([k(p0[0], p1[0], p2[0], p3[0]), k(p0[1], p1[1], p2[1], p3[1]), k(p0[2], p1[2], p2[2], p3[2])])
    }
  }
  out.push([...ctrl[n - 1]!])
  return out
}

export const sub = (a: Vec3, b: Vec3): Vec3 => [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
export const add = (a: Vec3, b: Vec3): Vec3 => [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
export const scale = (a: Vec3, k: number): Vec3 => [a[0] * k, a[1] * k, a[2] * k]
export const dot = (a: Vec3, b: Vec3) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
export const cross = (a: Vec3, b: Vec3): Vec3 => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
export const norm = (a: Vec3): Vec3 => {
  const l = Math.hypot(a[0], a[1], a[2]) || 1
  return [a[0] / l, a[1] / l, a[2] / l]
}

/** FNV-1a over a typed array's bytes: a geometry's fingerprint (8 hex digits). */
export function bytesHash(...arrays: ArrayBufferView[]): string {
  let h = 0x811c9dc5
  for (const a of arrays) {
    const b = new Uint8Array(a.buffer, a.byteOffset, a.byteLength)
    for (let i = 0; i < b.length; i++) {
      h ^= b[i]!
      h = Math.imul(h, 0x01000193) >>> 0
    }
  }
  return h.toString(16).padStart(8, "0")
}
