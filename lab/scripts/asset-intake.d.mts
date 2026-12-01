// Types for asset-intake.mjs (imported by tests/assets.test.ts).
import type { Document } from "@gltf-transform/core"
import type { AssetEntry } from "./assets-rules.mjs"
export type ProcessOptions = { tris?: number; ao?: boolean; node?: string | null; sourceTrisMax?: number }
export const SOURCE_TRIS_MAX: number
export const EDGE_SHARE_MAX: number
export type Budget = { max: number; take(n: number, what: string): void }
export type Endpoints = { api: string; downloadHosts: readonly string[]; protocols: readonly string[] }
export const SOURCE_BYTES_MAX: number
export const POLYHAVEN: Endpoints
export function budget(max?: number): Budget
export function checkLayout(json: Record<string, unknown>, resources: Record<string, Uint8Array>): void
export function readFile(path: string, opts?: { ao?: boolean; bytes?: Budget }): Promise<Document>
export function processDocument(doc: Document, opts?: ProcessOptions): Promise<{ glb: Uint8Array; tris: number; transforms: string[] }>
export function fetchPolyHaven(slug: string, opts?: { endpoints?: Endpoints; bytes?: Budget }): Promise<{ doc: Document; author: string; url: string }>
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
  /** Tests only: where a --fetch goes (the CLI cannot set it). */
  endpoints?: Endpoints
}): Promise<AssetEntry>
