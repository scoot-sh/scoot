// The engine's test scenes: the wallpaper scenes the lab once shipped as
// its library, kept only as fixtures for the scene engine's tests (the lab
// ships no library scene now; the engine and these go together, see
// https://linear.app/yackey-labs/issue/YAC-1248). Same shape as
// src/wallpaper/library.ts's entries.

import { usesGl, validateSpec } from "../src/wallpaper/spec"
import type { LibraryScene } from "../src/wallpaper/library"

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
