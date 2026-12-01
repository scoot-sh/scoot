// The one way into lab/assets/: look an asset up by id and load its bytes,
// checked against the manifest's sha256 and size. A scene names an asset
// as "asset:<id>"; the prop registry (not built yet) resolves it here and
// parses the glb itself. An unknown id or a mismatched file is a refusal
// the caller can show, never a throw. lab/README.md, "Assets", has the
// intake and the rules; lab/scripts/check-assets.mjs enforces them in CI.

import manifest from "../../assets/manifest.json"

/** One manifest entry (lab/assets/manifest.schema.json). */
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

export type AssetLoad = { ok: true; entry: AssetEntry; bytes: Uint8Array } | { ok: false; error: string }
export type AssetRef = { ok: true; entry: AssetEntry; load: () => Promise<AssetLoad> } | { ok: false; error: string }

/** Reads an asset's file. The default reads the bundled lab/assets/<id>.glb. */
export type AssetReader = (entry: AssetEntry) => Promise<ArrayBuffer | Uint8Array>

/** The id in an "asset:<id>" reference, or null when `ref` is not one. */
export function assetRefId(ref: string): string | null {
  return ref.startsWith("asset:") ? ref.slice("asset:".length) : null
}

const urls = import.meta.glob<string>("../../assets/*.glb", { query: "?url", import: "default" })

const bundled: AssetReader = async (entry) => {
  const url = urls[`../../assets/${entry.id}.glb`]
  if (!url) throw new Error("not bundled")
  const res = await fetch(await url())
  if (!res.ok) throw new Error(`HTTP ${res.status}`)
  return res.arrayBuffer()
}

async function sha256(bytes: Uint8Array): Promise<string> {
  const d = new Uint8Array(await crypto.subtle.digest("SHA-256", bytes as Uint8Array<ArrayBuffer>))
  let hex = ""
  for (const b of d) hex += b.toString(16).padStart(2, "0")
  return hex
}

/** An asset index over `entries`; `read` fetches a file (tests pass their own). */
export function assetIndex(entries: readonly AssetEntry[], read: AssetReader = bundled) {
  const byId = new Map(entries.map((e) => [e.id, e]))
  return function assetById(id: string): AssetRef {
    const entry = byId.get(id)
    if (!entry) return { ok: false, error: `asset:${id} is not in lab/assets/manifest.json` }
    const load = async (): Promise<AssetLoad> => {
      let bytes: Uint8Array
      try {
        const got = await read(entry)
        bytes = got instanceof Uint8Array ? got : new Uint8Array(got)
      } catch (err) {
        return { ok: false, error: `asset:${id}: cannot read ${id}.glb (${err instanceof Error ? err.message : String(err)})` }
      }
      if (bytes.byteLength !== entry.bytes) return { ok: false, error: `asset:${id}: ${bytes.byteLength} bytes, the manifest says ${entry.bytes}` }
      const sum = await sha256(bytes)
      if (sum !== entry.sha256) return { ok: false, error: `asset:${id}: sha256 ${sum} does not match the manifest` }
      return { ok: true, entry, bytes }
    }
    return { ok: true, entry, load }
  }
}

/** Every asset the manifest lists. */
export const ASSETS: readonly AssetEntry[] = (manifest as { assets: AssetEntry[] }).assets

/** Look up a bundled asset by id: its manifest entry and a checked loader. */
export const assetById = assetIndex(ASSETS)
