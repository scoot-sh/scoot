// The scene library: wallpapers that belong to no one look. The lab ships
// none: the scenes it once offered here were agent-made art, and scoot's
// wallpapers are human-made only. The Generate tab, lab.listScenes and
// lab.presetScene still read this list beside the looks' own scenes, so it
// stays, empty, until the scene engine goes
// (https://linear.app/yackey-labs/issue/YAC-1248). The engine's tests keep
// their scenes as fixtures (tests/library-scenes.ts).

import type { SceneSpec } from "./spec.ts"

export interface LibraryScene {
  name: string
  title: string
  description: string
  scene: SceneSpec
  /** Whether it has a shader, terrain3d or scene3d layer (needs WebGL2 to draw). */
  gl: boolean
}

export const SCENES: LibraryScene[] = []

export const sceneByName = (name: string) => SCENES.find((s) => s.name === name)
