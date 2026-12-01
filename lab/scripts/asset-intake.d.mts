// Types for asset-intake.mjs (imported by tests/assets.test.ts).
import type { Document } from "@gltf-transform/core"
import type { AssetEntry } from "./assets-rules.mjs"
export type ProcessOptions = { tris?: number; ao?: boolean; node?: string | null }
export function readFile(path: string): Promise<Document>
export function processDocument(doc: Document, opts?: ProcessOptions): Promise<{ glb: Uint8Array; tris: number; transforms: string[] }>
export function fetchPolyHaven(slug: string): Promise<{ doc: Document; author: string; url: string }>
export function intake(opts: {
  id: string
  source: string
  file?: string | null
  fetch?: string | null
  url?: string
  author?: string
  license?: string
  tris?: number
  ao?: boolean
  node?: string | null
  retrieved?: string
  replace?: boolean
  assetsDir?: string
}): Promise<AssetEntry>
