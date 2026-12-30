// The camera solver (src/wallpaper/solve.ts): every solution is checked by
// projecting the target back through the camera it returns, and every
// degenerate request returns a finite camera and an error sentence.
import { describe, expect, it } from "vitest"
import { halfTans, ndcToScreen, project, screenToNdc, solveFrame, solveYaw, sphereOf, SOLVE, wrapAngle, type Camera, type Vec3 } from "../src/wallpaper/solve"
import { halfHfov, pitchFor } from "../src/wallpaper/gl/terrain"
import { rng } from "../src/wallpaper/svg"

const finiteCamera = (c: Camera) => {
  for (const v of [...c.position, c.yaw, c.pitch, c.fov, c.aspect]) expect(Number.isFinite(v)).toBe(true)
}

describe("projection", () => {
  it("puts a point on the view axis at the center, and the frame's edges at +-1", () => {
    const cam: Camera = { position: [0, 0, 0], yaw: 0, pitch: 0, fov: 50, aspect: 16 / 9 }
    expect(project(cam, [0, 0, -10])).toMatchObject({ x: 0, y: 0, depth: 10 })
    const t = halfTans(50, 16 / 9)
    expect(project(cam, [10 * t.h, 0, -10]).x).toBeCloseTo(1, 12)
    expect(project(cam, [0, 10 * t.v, -10]).y).toBeCloseTo(1, 12)
    // The horizontal half-angle is terrain.ts's.
    expect(Math.atan(t.h)).toBeCloseTo(halfHfov(50, 16 / 9), 12)
    // Behind the camera: depth says so.
    expect(project(cam, [0, 0, 10]).depth).toBeLessThan(0)
  })
  it("follows three.js: yaw positive turns left, pitch positive looks up", () => {
    const left: Camera = { position: [0, 0, 0], yaw: 0.3, pitch: 0, fov: 50, aspect: 1.5 }
    // A point straight ahead lands right of center once the camera turns left.
    expect(project(left, [0, 0, -10]).x).toBeGreaterThan(0)
    const up: Camera = { position: [0, 0, 0], yaw: 0, pitch: 0.2, fov: 50, aspect: 1.5 }
    expect(project(up, [0, 0, -10]).y).toBeLessThan(0)
  })
  it("puts the flat ground's vanishing line where pitchFor says", () => {
    for (const frac of [0.3, 0.5, 0.72, 0.9]) {
      const cam: Camera = { position: [0, 2, 0], yaw: 0, pitch: pitchFor(frac, 50), fov: 50, aspect: 16 / 9 }
      // A ground point very far away sits on the horizon line.
      const p = project(cam, [0, 0, -1e7])
      expect(ndcToScreen(p.x, p.y, 1920, 1080).y / 1080).toBeCloseTo(frac, 4)
    }
  })
  it("converts between design px and NDC both ways", () => {
    const n = screenToNdc(1600, 300, 1920, 1080)
    expect(ndcToScreen(n.x, n.y, 1920, 1080)).toEqual({ x: 1600, y: 300 })
    expect(screenToNdc(0, 0, 1920, 1080)).toEqual({ x: -1, y: 1 })
  })
  it("wraps angles to (-pi, pi]", () => {
    expect(wrapAngle(Math.PI)).toBeCloseTo(Math.PI, 12)
    expect(wrapAngle(-Math.PI)).toBeCloseTo(Math.PI, 12)
    expect(wrapAngle(3 * Math.PI + 0.5)).toBeCloseTo(-Math.PI + 0.5, 12)
    expect(wrapAngle(0.25)).toBe(0.25)
  })
})

describe("solveFrame", () => {
  it("lands the target's center on the anchor at the asked size, across random requests", () => {
    const r = rng(7)
    for (let i = 0; i < 500; i++) {
      const fov = 20 + r() * 80
      const aspect = 0.5 + r() * 3
      const pitch = pitchFor(0.3 + r() * 0.65, fov)
      const req = {
        center: [(r() - 0.5) * 200, (r() - 0.5) * 40, (r() - 0.5) * 200] as Vec3,
        radius: 0.05 + r() * 20,
        at: { x: r() * 2 - 1, y: r() * 2 - 1 },
        size: SOLVE.size.min + r() * (SOLVE.size.max - SOLVE.size.min),
        pitch,
        fov,
        aspect,
        bearing: (r() - 0.5) * 8,
      }
      const s = solveFrame(req)
      expect(s.error).toBeNull()
      finiteCamera(s.camera)
      expect(s.camera.pitch).toBe(pitch)
      const p = project(s.camera, req.center)
      expect(p.depth).toBeGreaterThan(0)
      expect(p.x).toBeCloseTo(req.at.x, 9)
      expect(p.y).toBeCloseTo(req.at.y, 9)
      // The sphere's top and bottom (along the camera's up, at the center's depth) span `size` of the height.
      // The camera's up in world space: Ry(yaw) . Rx(pitch) . (0, 1, 0).
      const up: Vec3 = [Math.sin(s.camera.yaw) * Math.sin(pitch), Math.cos(pitch), Math.cos(s.camera.yaw) * Math.sin(pitch)]
      const top = project(s.camera, [req.center[0] + up[0] * req.radius, req.center[1] + up[1] * req.radius, req.center[2] + up[2] * req.radius])
      const bot = project(s.camera, [req.center[0] - up[0] * req.radius, req.center[1] - up[1] * req.radius, req.center[2] - up[2] * req.radius])
      expect((top.y - bot.y) / 2).toBeCloseTo(req.size, 9)
      // The camera sees the target along the bearing (horizontally).
      const dx = req.center[0] - s.camera.position[0]
      const dz = req.center[2] - s.camera.position[2]
      expect(wrapAngle(Math.atan2(-dx, -dz) - req.bearing)).toBeCloseTo(0, 9)
    }
  })
  it("matches the closed form at pitch 0: yaw = bearing + atan(ndcX . tan(hfov/2))", () => {
    for (const x of [-0.9, -0.3, 0, 0.5, 0.95]) {
      const s = solveFrame({ center: [0, 0, 0], radius: 1, at: { x, y: 0 }, size: 0.3, pitch: 0, fov: 50, aspect: 16 / 9, bearing: 0.4 })
      expect(s.camera.yaw).toBeCloseTo(0.4 + Math.atan(x * halfTans(50, 16 / 9).h), 12)
    }
  })
  it("frames a subject in the right third for a terrain-like camera", () => {
    // The focus anchor of a right composition (1600, 432 of 1920 x 1080) and a horizon at 0.72.
    const at = screenToNdc(1600, 432, 1920, 1080)
    const s = solveFrame({ ...sphereOf([-3, 0, -40], [3, 8, -34]), at, size: 0.3, pitch: pitchFor(0.72, 50), fov: 50, aspect: 16 / 9 })
    const p = project(s.camera, sphereOf([-3, 0, -40], [3, 8, -34]).center)
    const px = ndcToScreen(p.x, p.y, 1920, 1080)
    expect(px.x).toBeCloseTo(1600, 6)
    expect(px.y).toBeCloseTo(432, 6)
  })
  it("never returns NaN: clamps degenerate requests and says why", () => {
    const base = { center: [0, 0, 0] as Vec3, radius: 1, at: { x: 0, y: 0 }, size: 0.3, pitch: 0, fov: 50, aspect: 1.6 }
    const cases: [string, Record<string, unknown>, RegExp][] = [
      ["zero size", { radius: 0 }, /no size/],
      ["negative size", { radius: -4 }, /no size/],
      ["NaN radius", { radius: NaN }, /no size/],
      ["NaN center", { center: [NaN, 0, 0] }, /center/],
      ["anchor outside the frame", { at: { x: 3, y: -2 } }, /outside the frame/],
      ["NaN anchor", { at: { x: NaN, y: 0 } }, /not a finite number/],
      ["size too large", { size: 0.9 }, /size \(0.9\) is outside 0.18 to 0.45, so it was clamped to 0.45/],
      ["size too small", { size: 0 }, /size \(0\) is outside/],
      ["infinite fov", { fov: Infinity }, /fov/],
      ["fov past range", { fov: 179 }, /fov \(179\)/],
      ["huge radius", { radius: 1e308 }, /radius \(1e\+308\) is over/],
      ["huge center", { center: [1e308, -1e308, 1e300] }, /farther than/],
      ["aspect zero", { aspect: 0 }, /aspect/],
      ["pitch straight up", { pitch: Math.PI / 2 }, /pitch/],
      ["NaN bearing", { bearing: NaN }, /bearing/],
    ]
    for (const [name, patch, re] of cases) {
      const s = solveFrame({ ...base, ...patch } as never)
      finiteCamera(s.camera)
      expect(s.error, name).toMatch(new RegExp(re.source, "i"))
      // One sentence: a capital first, a period last.
      expect(s.error!.endsWith("."), name).toBe(true)
      expect(s.error![0], name).toBe(s.error![0]!.toUpperCase())
    }
    // A clamped anchor still lands where it was clamped to.
    const s = solveFrame({ ...base, at: { x: 3, y: -2 } })
    const p = project(s.camera, base.center)
    expect(p.x).toBeCloseTo(1, 9)
    expect(p.y).toBeCloseTo(-1, 9)
    // Not an object at all.
    for (const junk of [null, undefined, 4, "x", {}]) finiteCamera(solveFrame(junk as never).camera)
  })
  it("reports a vertical view ray instead of a meaningless yaw", () => {
    // Pitched up 0.6 rad with a 120-degree fov, the anchor whose ray points straight up.
    const ay = Math.tan(Math.PI / 2 - 0.6) / halfTans(120, 1).v
    const s = solveFrame({ center: [1, 2, 3], radius: 1, at: { x: 0, y: ay }, size: 0.3, pitch: 0.6, fov: 120, aspect: 1, bearing: 0.7 })
    finiteCamera(s.camera)
    expect(s.error).toMatch(/straight above or below/)
    expect(s.camera.yaw).toBeCloseTo(0.7, 12)
    const p = project(s.camera, [1, 2, 3])
    expect(p.y).toBeCloseTo(ay, 6)
  })
})

describe("extreme magnitudes", () => {
  it("returns a finite camera, and says so, for every extreme input", () => {
    const r = rng(23)
    const pick = <T,>(xs: readonly T[]) => xs[Math.floor(r() * xs.length)]!
    const mags = [0, 1e-300, 1e-12, 1, 1e6, 1e9, 1e12, 1e154, 1e200, 1e300, 1e308, Number.MAX_VALUE, Infinity, NaN]
    const v = () => (r() < 0.5 ? -1 : 1) * pick(mags)
    for (let i = 0; i < 3000; i++) {
      const f = solveFrame({ center: [v(), v(), v()], radius: v(), at: { x: v(), y: v() }, size: v(), pitch: v(), fov: v(), aspect: v(), bearing: v() })
      finiteCamera(f.camera)
      const y = solveYaw({ position: [v(), v(), v()], target: [v(), v(), v()], x: v(), pitch: v(), fov: v(), aspect: v() })
      finiteCamera(y.camera)
      // A solve with no error is exact; anything clamped says so.
      if (f.error === null) expect(Number.isFinite(project(f.camera, [0, 0, 0]).depth)).toBe(true)
    }
    // The case review found: a huge but finite radius.
    const big = solveFrame({ center: [0, 0, 0], radius: 1e308, at: { x: 0.2, y: 0 }, size: 0.3, pitch: 0, fov: 50, aspect: 1.6 })
    finiteCamera(big.camera)
    expect(big.error).toMatch(/radius/)
    // At the clamp the solution still lands on the anchor.
    expect(project(big.camera, [0, 0, 0]).x).toBeCloseTo(0.2, 6)
  })
})

describe("solveYaw", () => {
  it("aims a fixed camera so the target lands at the asked x, across random requests", () => {
    const r = rng(11)
    let solved = 0
    for (let i = 0; i < 500; i++) {
      const fov = 20 + r() * 80
      const aspect = 0.5 + r() * 3
      const pitch = pitchFor(0.3 + r() * 0.65, fov)
      const position: Vec3 = [(r() - 0.5) * 10, r() * 5, (r() - 0.5) * 10]
      const target: Vec3 = [(r() - 0.5) * 200, r() * 10, (r() - 0.5) * 200]
      const x = r() * 1.6 - 0.8
      const s = solveYaw({ position, target, x, pitch, fov, aspect })
      finiteCamera(s.camera)
      expect(s.camera.position).toEqual([...position])
      if (s.error) continue
      solved++
      const p = project(s.camera, target)
      expect(p.depth).toBeGreaterThan(0)
      expect(p.x).toBeCloseTo(x, 9)
    }
    // Targets far from the camera, at a pitch near the horizon: nearly all reachable.
    expect(solved).toBeGreaterThan(450)
  })
  it("agrees with solveFrame's camera: aiming from where solveFrame stood reproduces its yaw", () => {
    const f = solveFrame({ center: [5, 2, -30], radius: 2, at: { x: 0.6, y: -0.1 }, size: 0.25, pitch: 0.12, fov: 45, aspect: 16 / 9, bearing: -0.3 })
    const a = solveYaw({ position: f.camera.position, target: [5, 2, -30], x: 0.6, pitch: 0.12, fov: 45, aspect: 16 / 9 })
    expect(a.error).toBeNull()
    expect(wrapAngle(a.camera.yaw - f.camera.yaw)).toBeCloseTo(0, 9)
  })
  it("aims an unreachable x at the true extreme, checked against a fine sweep of yaw", () => {
    const r = rng(5)
    let checked = 0
    for (let i = 0; i < 60; i++) {
      const fov = 20 + r() * 80
      const aspect = 0.6 + r() * 2.4
      const pitch = (r() < 0.5 ? 1 : -1) * (0.3 + r() * 1.1)
      const position: Vec3 = [0, 0, 0]
      // High above when looking up, low below when looking down: the cases with a reach limit.
      const target: Vec3 = [(r() - 0.5) * 4, Math.sign(pitch) * (5 + r() * 40), -(0.5 + r() * 4)]
      const x = r() < 0.5 ? 1 : -1
      const s = solveYaw({ position, target, x, pitch, fov, aspect })
      finiteCamera(s.camera)
      // The sweep: the most extreme x on the asked side with the target in front, over 2,000 yaws, then 2,000 more around the best of them.
      let best = 0
      let at = 0
      const step = (2 * Math.PI) / 2000
      const sweep = (from: number, by: number) => {
        for (let k = 0; k <= 2000; k++) {
          const yaw = from + by * k
          const p = project({ ...s.camera, yaw }, target)
          if (p.depth > 1e-9 && p.x * x > best) [best, at] = [p.x * x, yaw]
        }
      }
      sweep(-Math.PI, step)
      sweep(at - step, step / 1000)
      const got = project(s.camera, target)
      expect(got.depth).toBeGreaterThan(0)
      if (best >= 1) {
        // Reachable: met exactly.
        expect(s.error).toBeNull()
        expect(got.x).toBeCloseTo(x, 9)
      } else {
        // Unreachable: at the sweep's extreme (a sweep can only fall short of the true peak, by its step).
        expect(s.error).toMatch(/nearest x it can reach/)
        expect(got.x * x).toBeGreaterThanOrEqual(best - 1e-9)
        expect(got.x * x - best).toBeLessThan(1e-6)
        checked++
      }
    }
    expect(checked).toBeGreaterThan(10)
  })
  it("never returns NaN on degenerate input", () => {
    const base = { position: [0, 1, 0] as Vec3, target: [0, 0, -10] as Vec3, x: 0.3, pitch: 0.1, fov: 50, aspect: 1.6 }
    const cases: [string, Record<string, unknown>, RegExp][] = [
      ["straight above", { target: [0, 50, 0] }, /straight above or below/],
      ["same point", { target: [0, 1, 0] }, /straight above or below/],
      ["NaN target", { target: [NaN, 0, 0] }, /target/],
      ["NaN position", { position: [0, Infinity, 0] }, /position/],
      ["x outside", { x: 4 }, /outside the frame/],
      ["NaN pitch", { pitch: NaN }, /pitch/],
    ]
    for (const [name, patch, re] of cases) {
      const s = solveYaw({ ...base, ...patch } as never)
      finiteCamera(s.camera)
      expect(s.error, name).toMatch(new RegExp(re.source, "i"))
    }
    // A target high above a camera pitched far up, asked for the frame's edge: unreachable, clamped.
    const s = solveYaw({ position: [0, 0, 0], target: [0, 100, -1], x: 1, pitch: 1.4, fov: 30, aspect: 1 })
    finiteCamera(s.camera)
    expect(s.error).toMatch(/nearest x it can reach/)
    for (const junk of [null, undefined, {}]) finiteCamera(solveYaw(junk as never).camera)
  })
})

