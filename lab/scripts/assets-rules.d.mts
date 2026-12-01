// Types for assets-rules.mjs (imported by tests/assets.test.ts).
export type AssetEntry = {
  id: string
  source: string
  url: string
  author: string
  license: string
  evidence: string
  sha256: string
  retrieved: string
  tris: number
  bytes: number
  transforms: string[]
}
export type SourceRule = { licenses: readonly string[]; evidence: string; hosts: readonly string[]; author: string }
export const ALLOWED_LICENSES: readonly string[]
export const ASSET_BYTES_MAX: number
export const TOTAL_BYTES_MAX: number
export const TRIS_MAX: number
export const TRIS_DEFAULT: number
export const ID_RE: RegExp
export const ID_MAX: number
export const MANIFEST_FILE: string
export const SCHEMA_FILE: string
export const SOURCES: Readonly<Record<string, SourceRule>>
export const ENTRY_KEYS: readonly string[]
export const ALLOWED_EXTENSIONS: readonly string[]
export function entryErrors(e: unknown): string[]
export function manifestErrors(m: unknown): string[]
export function glbJson(bytes: Uint8Array | ArrayBuffer): Record<string, unknown>
export function inspectGlb(bytes: Uint8Array | ArrayBuffer): { tris: number; errors: string[] }
export function assetRefs(value: unknown, out?: string[]): string[]
