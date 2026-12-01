// Programmatic glTF fixtures for tests/assets.test.ts: an icosphere with
// the things the intake must strip (material, textures, normals, UVs) and
// an optional PNG occlusion map, built in-test so no binary is committed.

import { crc32, deflateSync } from "node:zlib"
import { Document, NodeIO } from "@gltf-transform/core"

/** An 8-bit RGB PNG whose red channel is `red(x, y)`. */
export function png(width: number, height: number, red: (x: number, y: number) => number): Uint8Array {
  const raw = Buffer.alloc((width * 3 + 1) * height)
  for (let y = 0; y < height; y++)
    for (let x = 0; x < width; x++) {
      const o = y * (width * 3 + 1) + 1 + x * 3
      raw[o] = red(x, y)
      raw[o + 1] = 128
      raw[o + 2] = 64
    }
  const chunk = (kind: string, body: Buffer) => {
    const len = Buffer.alloc(4)
    len.writeUInt32BE(body.length)
    const kb = Buffer.from(kind, "latin1")
    const crc = Buffer.alloc(4)
    crc.writeUInt32BE(crc32(Buffer.concat([kb, body])))
    return Buffer.concat([len, kb, body, crc])
  }
  const ihdr = Buffer.alloc(13)
  ihdr.writeUInt32BE(width, 0)
  ihdr.writeUInt32BE(height, 4)
  ihdr[8] = 8
  ihdr[9] = 2
  return new Uint8Array(Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk("IHDR", ihdr), chunk("IDAT", deflateSync(raw)), chunk("IEND", Buffer.alloc(0))]))
}

/** An icosphere: 20 * 4^subdiv triangles, unwelded across faces when `split`. */
function icosphere(subdiv: number) {
  const t = (1 + Math.sqrt(5)) / 2
  let v: number[][] = [[-1, t, 0], [1, t, 0], [-1, -t, 0], [1, -t, 0], [0, -1, t], [0, 1, t], [0, -1, -t], [0, 1, -t], [t, 0, -1], [t, 0, 1], [-t, 0, -1], [-t, 0, 1]]
  let f = [[0, 11, 5], [0, 5, 1], [0, 1, 7], [0, 7, 10], [0, 10, 11], [1, 5, 9], [5, 11, 4], [11, 10, 2], [10, 7, 6], [7, 1, 8], [3, 9, 4], [3, 4, 2], [3, 2, 6], [3, 6, 8], [3, 8, 9], [4, 9, 5], [2, 4, 11], [6, 2, 10], [8, 6, 7], [9, 8, 1]]
  const unit = (p: number[]) => {
    const l = Math.hypot(p[0]!, p[1]!, p[2]!)
    return [p[0]! / l, p[1]! / l, p[2]! / l]
  }
  v = v.map(unit)
  for (let s = 0; s < subdiv; s++) {
    const mid = new Map<string, number>()
    const m = (a: number, b: number) => {
      const k = a < b ? `${a},${b}` : `${b},${a}`
      let i = mid.get(k)
      if (i === undefined) {
        const pa = v[a]!, pb = v[b]!
        i = v.push(unit([(pa[0]! + pb[0]!) / 2, (pa[1]! + pb[1]!) / 2, (pa[2]! + pb[2]!) / 2])) - 1
        mid.set(k, i)
      }
      return i
    }
    const next: number[][] = []
    for (const [a, b, c] of f as [number, number, number][]) {
      const ab = m(a, b), bc = m(b, c), ca = m(c, a)
      next.push([a, ab, ca], [b, bc, ab], [c, ca, bc], [ab, bc, ca])
    }
    f = next
  }
  // Unwelded, like an exported mesh with per-face normals and UVs.
  const pos: number[] = []
  const nor: number[] = []
  const uv: number[] = []
  for (const tri of f) for (const i of tri) {
    const p = v[i]!
    pos.push(p[0]! * (1 + 0.15 * Math.sin(p[0]! * 7)), p[1]!, p[2]!)
    nor.push(p[0]!, p[1]!, p[2]!)
    uv.push(0.5 + Math.atan2(p[2]!, p[0]!) / (2 * Math.PI), 0.5 - Math.asin(p[1]!) / Math.PI)
  }
  return { pos, nor, uv, tris: f.length }
}

export type FixtureOptions = { subdiv?: number; ao?: boolean; mirrored?: boolean; name?: string }

/** A glb: a deformed icosphere under a scaled, rotated parent node. */
export async function fixtureGlb({ subdiv = 4, ao = false, mirrored = false, name = "rock" }: FixtureOptions = {}): Promise<Uint8Array> {
  const s = icosphere(subdiv)
  const d = new Document()
  const buf = d.createBuffer()
  const mat = d.createMaterial("stone").setBaseColorFactor([0.5, 0.4, 0.3, 1])
  mat.setBaseColorTexture(d.createTexture("diffuse").setMimeType("image/png").setImage(png(4, 4, () => 200)))
  if (ao) mat.setOcclusionTexture(d.createTexture("ao").setMimeType("image/png").setImage(png(16, 16, (x) => (x < 8 ? 40 : 255)))).setOcclusionStrength(1)
  const prim = d
    .createPrimitive()
    .setMaterial(mat)
    .setAttribute("POSITION", d.createAccessor().setType("VEC3").setArray(new Float32Array(s.pos)).setBuffer(buf))
    .setAttribute("NORMAL", d.createAccessor().setType("VEC3").setArray(new Float32Array(s.nor)).setBuffer(buf))
    .setAttribute("TEXCOORD_0", d.createAccessor().setType("VEC2").setArray(new Float32Array(s.uv)).setBuffer(buf))
  const child = d.createNode(name).setMesh(d.createMesh("rock").addPrimitive(prim)).setTranslation([3, 2, 1])
  const parent = d
    .createNode("root")
    .setScale(mirrored ? [-2, 2, 2] : [2, 2, 2])
    .setRotation([0, Math.SQRT1_2, 0, Math.SQRT1_2])
    .addChild(child)
  d.getRoot().setDefaultScene(d.createScene().addChild(parent))
  return new NodeIO().writeBinary(d)
}
