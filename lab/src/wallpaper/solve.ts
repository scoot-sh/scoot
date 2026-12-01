// The camera solver: put a 3D target where the composition wants it.
// Closed-form and pure (no DOM, no three.js), so a GL layer can call it
// while it builds a job and the validator can call it to report a framing
// that cannot work.
//
// Conventions match three.js and gl/draw.ts: y up, the camera looks down
// -z at yaw 0, rotation order "YXZ" (yaw about y, then pitch about x), yaw
// positive turns left, pitch positive looks up. `fov` is the vertical field
// of view in degrees (three.js PerspectiveCamera.fov) and the horizontal
// half-angle follows the aspect (terrain.ts halfHfov). Screen positions are
// NDC: x -1 left .. 1 right, y -1 bottom .. 1 top (screenToNdc converts
// design px). Pitch is an input, never solved: callers pin it to the
// horizon (terrain.ts pitchFor), so the SVG sky and the 3D ground agree.
//
// Every solve returns a finite camera. A request that cannot be met (a
// non-finite input, a target with no size, an anchor outside the frame, a
// target straight above the camera or behind it) is clamped to the nearest
// one that can, and `error` says what was changed, in a sentence.

/** World position: x right, y up, z toward the viewer. */
export type Vec3 = readonly [number, number, number]

export interface Camera {
  position: [number, number, number]
  /** Radians, about y; positive turns left. */
  yaw: number
  /** Radians, about x; positive looks up. */
  pitch: number
  /** Vertical field of view, degrees. */
  fov: number
  /** Width over height. */
  aspect: number
}

/** Where a point lands: NDC x and y, and its depth along the view axis (positive in front). */
export interface Projected {
  x: number
  y: number
  depth: number
}

/** Ranges the solver clamps to. `size` is the projected share of the output height (the scene param's range). */
export const SOLVE = {
  size: { min: 0.18, max: 0.45 },
  fov: { min: 10, max: 120 },
  aspect: { min: 0.2, max: 5 },
  /** Short of straight up or down, where yaw stops meaning anything. */
  pitch: { max: Math.PI / 2 - 0.01 },
  /** Smallest target radius, world units. */
  radius: 1e-3,
  /** Largest coordinate or radius, world units: past it the math loses every digit (1e308 squared is Infinity). */
  extent: 1e9,
} as const

const finite = (v: unknown): v is number => typeof v === "number" && Number.isFinite(v)
const clamp = (v: number, a: number, b: number) => Math.min(b, Math.max(a, v))
const vFinite = (v: unknown): v is Vec3 => Array.isArray(v) && v.length === 3 && v.every(finite)

/**
 * A number input's reader: a non-finite value takes the fallback and a
 * value out of range is clamped, each noted in `errors` as a clause.
 * `range` names the range in the note ("the frame"); default "lo to hi".
 */
function reader(errors: string[]) {
  return (v: unknown, name: string, fallback: number, lo: number, hi: number, range = `${lo} to ${hi}`): number => {
    if (!finite(v)) {
      errors.push(`${name} is not a finite number, so ${round(fallback)} was used`)
      return fallback
    }
    const c = clamp(v, lo, hi)
    if (c !== v) errors.push(`${name} (${round(v)}) is outside ${range}, so it was clamped to ${round(c)}`)
    return c
  }
}

/** A point input: three finite numbers within SOLVE.extent, or the origin (noted in `errors`). */
function point(v: unknown, name: string, errors: string[]): [number, number, number] {
  if (!vFinite(v)) {
    errors.push(`${name} is not three finite numbers, so the origin was used`)
    return [0, 0, 0]
  }
  const e = SOLVE.extent
  const c: [number, number, number] = [clamp(v[0], -e, e), clamp(v[1], -e, e), clamp(v[2], -e, e)]
  if (c[0] !== v[0] || c[1] !== v[1] || c[2] !== v[2]) errors.push(`${name} is farther than ${e} from the origin on an axis, so it was clamped to ${e}`)
  return c
}

/** Whether every field of a camera is a finite number. */
const cameraFinite = (c: Camera) => c.position.every(finite) && finite(c.yaw) && finite(c.pitch) && finite(c.fov) && finite(c.aspect)

/** The camera a solve falls back to when its arithmetic still overflowed: at the origin, looking down -z. */
const fallbackCamera = (): Camera => ({ position: [0, 0, 0], yaw: 0, pitch: 0, fov: DEFAULTS.fov, aspect: DEFAULTS.aspect })

/** A solve's result: the errors as one sentence, and never a non-finite camera. */
function result(camera: Camera, errors: string[]): Solved {
  if (!cameraFinite(camera)) {
    errors.push("the solution overflowed, so the default camera was returned")
    camera = fallbackCamera()
  }
  if (!errors.length) return { camera, error: null }
  const text = errors.join("; ")
  return { camera, error: `${text[0]!.toUpperCase()}${text.slice(1)}.` }
}

/** Wrap an angle to (-pi, pi]. */
export function wrapAngle(a: number): number {
  const t = a - 2 * Math.PI * Math.floor((a + Math.PI) / (2 * Math.PI))
  return t <= -Math.PI ? t + 2 * Math.PI : t
}

/** tan of the vertical and horizontal half-angles. */
export function halfTans(fov: number, aspect: number): { v: number; h: number } {
  const v = Math.tan((fov * Math.PI) / 360)
  return { v, h: v * aspect }
}

/** Design px (y down) to NDC (y up) on a W x H canvas. */
export const screenToNdc = (x: number, y: number, W: number, H: number) => ({ x: (2 * x) / W - 1, y: 1 - (2 * y) / H })

/** NDC back to design px. */
export const ndcToScreen = (x: number, y: number, W: number, H: number) => ({ x: ((x + 1) * W) / 2, y: ((1 - y) * H) / 2 })

/** Project a world point through a camera. Behind the camera, depth is 0 or less and x, y are not meaningful. */
export function project(cam: Camera, p: Vec3): Projected {
  const dx = p[0] - cam.position[0]
  const dy = p[1] - cam.position[1]
  const dz = p[2] - cam.position[2]
  // World to camera: Rx(-pitch) . Ry(-yaw).
  const cy = Math.cos(cam.yaw)
  const sy = Math.sin(cam.yaw)
  const ux = dx * cy - dz * sy
  const uz = dx * sy + dz * cy
  const cp = Math.cos(cam.pitch)
  const sp = Math.sin(cam.pitch)
  const vy = dy * cp + uz * sp
  const vz = -dy * sp + uz * cp
  const depth = -vz
  const t = halfTans(cam.fov, cam.aspect)
  const d = depth > 0 ? depth : Number.EPSILON
  return { x: ux / (d * t.h), y: vy / (d * t.v), depth }
}

/** A target's bounding sphere from its axis-aligned box. */
export function sphereOf(min: Vec3, max: Vec3): { center: Vec3; radius: number } {
  const c: Vec3 = [(min[0] + max[0]) / 2, (min[1] + max[1]) / 2, (min[2] + max[2]) / 2]
  return { center: c, radius: Math.hypot(max[0] - c[0], max[1] - c[1], max[2] - c[2]) }
}

export interface FrameRequest {
  /** The target's bounding sphere, world units. */
  center: Vec3
  radius: number
  /** Where its center lands, NDC (-1..1 each). */
  at: { x: number; y: number }
  /** The share of the output height its bounding sphere spans, SOLVE.size. */
  size: number
  /** Radians, pinned by the caller (terrain.ts pitchFor). */
  pitch: number
  fov: number
  aspect: number
  /**
   * The horizontal direction the camera sees the target along, radians in
   * the yaw convention (0: the camera stands on the +z side looking toward
   * -z). Default 0.
   */
  bearing?: number
}

export interface Solved {
  camera: Camera
  /** What was clamped or could not be met, or null when the request was met exactly. */
  error: string | null
}

const DEFAULTS = { fov: 50, aspect: 16 / 9 } as const

/**
 * Frame a target: place and turn the camera so the target's center lands
 * on `at` and its bounding sphere spans `size` of the output height, at
 * the given pitch, seen along `bearing`. Distance follows from the size
 * (depth = radius / (size · tan(fov/2))); yaw from the bearing less the
 * anchor's angle off the view axis (at pitch 0 exactly
 * yaw = bearing + atan(ndcX · tan(hfov/2))); the camera's position is then
 * the target less the view ray. Never NaN: see the module comment.
 */
export function solveFrame(req: FrameRequest): Solved {
  const errors: string[] = []
  const num = reader(errors)
  const center = point(req?.center, "the target's center", errors)
  let radius = finite(req?.radius) ? req.radius : 0
  if (!(radius >= SOLVE.radius)) {
    errors.push(`the target has no size (its radius is ${finite(req?.radius) ? round(req.radius) : "not a number"}), so a ${SOLVE.radius} radius was framed`)
    radius = SOLVE.radius
  } else if (radius > SOLVE.extent) {
    errors.push(`the target's radius (${round(radius)}) is over ${SOLVE.extent}, so it was clamped to ${SOLVE.extent}`)
    radius = SOLVE.extent
  }
  const fov = num(req?.fov, "fov", DEFAULTS.fov, SOLVE.fov.min, SOLVE.fov.max)
  const aspect = num(req?.aspect, "aspect", DEFAULTS.aspect, SOLVE.aspect.min, SOLVE.aspect.max)
  const pitch = num(req?.pitch, "pitch", 0, -SOLVE.pitch.max, SOLVE.pitch.max)
  const size = num(req?.size, "size", (SOLVE.size.min + SOLVE.size.max) / 2, SOLVE.size.min, SOLVE.size.max)
  const bearing = req?.bearing === undefined ? 0 : num(req.bearing, "bearing", 0, -Infinity, Infinity)
  const ax = num(req?.at?.x, "the anchor's x", 0, -1, 1, "the frame (-1 to 1)")
  const ay = num(req?.at?.y, "the anchor's y", 0, -1, 1, "the frame (-1 to 1)")
  const t = halfTans(fov, aspect)
  const depth = radius / (size * t.v)
  // The view ray to the target in camera space, then pitched (Rx(pitch)).
  const vx = depth * ax * t.h
  const vy = depth * ay * t.v
  const vz = -depth
  const cp = Math.cos(pitch)
  const sp = Math.sin(pitch)
  const qx = vx
  const qy = vy * cp - vz * sp
  const qz = vy * sp + vz * cp
  let yaw: number
  if (Math.hypot(qx, qz) < 1e-9 * depth) {
    // The ray is vertical: any yaw frames it; keep the bearing.
    errors.push("the anchor puts the target straight above or below the camera, so yaw was kept at the bearing")
    yaw = wrapAngle(bearing)
  } else yaw = wrapAngle(bearing - Math.atan2(-qx, -qz))
  // Turn the ray into world space (Ry(yaw)) and step back from the target along it.
  const cy = Math.cos(yaw)
  const sy = Math.sin(yaw)
  const wx = cy * qx + sy * qz
  const wz = -sy * qx + cy * qz
  return result({ position: [center[0] - wx, center[1] - qy, center[2] - wz], yaw, pitch, fov, aspect }, errors)
}

export interface AimRequest {
  /** The camera's fixed position. */
  position: Vec3
  /** The point to aim at. */
  target: Vec3
  /** Where it should land across the screen, NDC x (-1..1). */
  x: number
  pitch: number
  fov: number
  aspect: number
}

/**
 * Aim a camera that cannot move: the yaw that puts `target` at NDC `x`,
 * at the given pitch. With d the target less the camera, r its horizontal
 * length and a its bearing, the target's camera-space x over its depth is
 * tan(hfov/2) · x, which is r sin(b) = x T (dy sin p + r cos(b) cos p) for
 * b = yaw - a: one sine equation, solved in closed form. The solution with
 * the target in front is taken.
 *
 * Not every x is reachable. With A = dy sin p and B = r cos p, the x a yaw
 * gives is r sin(b) / (T (A + B cos b)). When A <= B it sweeps every x
 * before the target leaves the front. When A > B (a target far enough
 * above a camera pitched up, or below one pitched down) it peaks at
 * cos b = -B/A, at |x| = r / (T sqrt(A^2 - B^2)): an x past that is aimed
 * at that peak, the reachable x nearest to it, and the error says so.
 */
export function solveYaw(req: AimRequest): Solved {
  const errors: string[] = []
  const num = reader(errors)
  const position = point(req?.position, "the camera's position", errors)
  const fov = num(req?.fov, "fov", DEFAULTS.fov, SOLVE.fov.min, SOLVE.fov.max)
  const aspect = num(req?.aspect, "aspect", DEFAULTS.aspect, SOLVE.aspect.min, SOLVE.aspect.max)
  const pitch = num(req?.pitch, "pitch", 0, -SOLVE.pitch.max, SOLVE.pitch.max)
  const x = num(req?.x, "the anchor's x", 0, -1, 1, "the frame (-1 to 1)")
  const cam = (yaw: number): Solved => result({ position, yaw: wrapAngle(yaw), pitch, fov, aspect }, errors)
  if (!vFinite(req?.target)) {
    errors.push("the target is not three finite numbers, so yaw was left at 0")
    return cam(0)
  }
  const target = point(req.target, "the target", errors)
  const dx = target[0] - position[0]
  const dy = target[1] - position[1]
  const dz = target[2] - position[2]
  const r = Math.hypot(dx, dz)
  if (r < 1e-9 * Math.max(1, Math.abs(dy))) {
    errors.push("the target is straight above or below the camera, so no yaw moves it across the screen and yaw was left at 0")
    return cam(0)
  }
  const a = Math.atan2(-dx, -dz)
  const T = halfTans(fov, aspect).h
  const cp = Math.cos(pitch)
  const sp = Math.sin(pitch)
  const A = dy * sp
  const Bc = r * cp
  if (A <= -Bc) {
    errors.push("the target cannot be brought in front of the camera at this pitch, so yaw faces it")
    return cam(a)
  }
  if (A > Bc) {
    const reach = r / (T * Math.sqrt((A - Bc) * (A + Bc)))
    if (Math.abs(x) > reach) {
      errors.push(`no yaw puts a target that far ${dy > 0 ? "above" : "below"} the camera at x ${round(x)}, so it was aimed at x ${round(Math.sign(x) * reach)}, the nearest x it can reach`)
      // The peak: cos b = -B/A, sin b on the asked side.
      return cam(a + Math.atan2(Math.sign(x) * Math.sqrt((A - Bc) * (A + Bc)), -Bc))
    }
  }
  // r sin b - x T cos p r cos b = x T sin p dy  ->  R sin(b - phi) = C.
  const B = x * T * cp * r
  const R = Math.hypot(r, B)
  const phi = Math.atan2(B, r)
  const C = x * T * sp * dy
  // In range by the reach check above; the clamp absorbs rounding only.
  const base = Math.asin(clamp(C / R, -1, 1))
  // Two solutions; the target must be in front (positive depth).
  const front = (b: number) => dy * sp + r * Math.cos(b) * cp
  const b1 = phi + base
  const b2 = phi + Math.PI - base
  const b = front(b1) > 0 ? b1 : front(b2) > 0 ? b2 : null
  if (b === null) {
    errors.push("the target cannot be brought in front of the camera at this pitch, so yaw faces it")
    return cam(a)
  }
  return cam(a + b)
}

/** Three decimals for an error sentence; a value too large to scale is shown as it is. */
const round = (v: number) => (Math.abs(v) < 1e12 ? Math.round(v * 1000) / 1000 : v)
