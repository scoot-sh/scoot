// The engine's test scenes: the wallpaper scenes the lab once shipped as
// its library, kept only as fixtures for the scene engine's tests. The lab
// ships no scene library; the engine stays for a person's own scenes (the
// Scene and Generate tabs, and the export), and these go when it goes.

import { usesGl, validateSpec } from "../src/wallpaper/spec"
import type { SceneSpec } from "../src/wallpaper/spec"

export interface LibraryScene {
  name: string
  title: string
  description: string
  scene: SceneSpec
  /** Whether it has a shader, terrain3d or scene3d layer (needs WebGL2 to draw). */
  gl: boolean
}

const files = import.meta.glob("./fixtures/scenes/library/*.scene.json", { query: "?raw", import: "default", eager: true }) as Record<string, string>

export const SCENES: LibraryScene[] = Object.entries(files)
  .map(([path, text]): LibraryScene => {
    const name = path.split("/").pop()!.replace(/\.scene\.json$/, "")
    const v = validateSpec(text)
    if (!v.spec) throw new Error(`fixtures/scenes/library/${name}.scene.json: ${v.errors.join("; ")}`)
    return { name, title: v.spec.name ?? name, description: v.spec.description ?? "", scene: v.spec, gl: usesGl(v.spec) }
  })
  .sort((a, b) => a.name.localeCompare(b.name))

export const sceneByName = (name: string) => SCENES.find((s) => s.name === name)

/** The fixtures' directory, for tests that read the files themselves. */
export const LIBRARY_DIR = new URL("./fixtures/scenes/library/", import.meta.url).pathname
