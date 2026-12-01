// The scene library: wallpapers that belong to no one look, in
// lab/src/scenes/<name>.scene.json. Colored by palette roles like every
// scene, so each re-themes with whatever look applies it. The lab offers
// them next to the looks' own scenes (lab.listScenes, lab.presetScene, the
// File tab's Generate wallpaper); composing one into a look and exporting
// it is how one reaches scoot (as that look's baked WebP), and
// `node scripts/wallpapers.cjs --scenes DIR` bakes each under the default
// looks. A bad file is reported on the console and skipped.

import { usesGl, validateSpec, type SceneSpec } from "./spec.ts"

const files = import.meta.glob("../scenes/*.scene.json", { query: "?raw", import: "default", eager: true }) as Record<string, string>

export interface LibraryScene {
  name: string
  title: string
  description: string
  scene: SceneSpec
  /** Whether it has a shader, terrain3d or scene3d layer (needs WebGL2 to draw). */
  gl: boolean
}

export const SCENES: LibraryScene[] = Object.entries(files)
  .map(([path, text]): LibraryScene | null => {
    const name = path.split("/").pop()!.replace(/\.scene\.json$/, "")
    const v = validateSpec(text)
    if (!v.spec) {
      console.error(`scoot lab: scenes/${name}.scene.json: ${v.errors.join("; ")}`)
      return null
    }
    return { name, title: v.spec.name ?? name, description: v.spec.description ?? "", scene: v.spec, gl: usesGl(v.spec) }
  })
  .filter((s): s is LibraryScene => s !== null)
  .sort((a, b) => a.name.localeCompare(b.name))

export const sceneByName = (name: string) => SCENES.find((s) => s.name === name)
