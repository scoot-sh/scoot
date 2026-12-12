// A Vite plugin that writes THIRD-PARTY-LICENSES.txt beside the bundle: the
// name, version, license and license text of every npm package with a module
// in the build (three, vue, ui-sdk, smol-toml, the fontsource fonts, ...).
// The minifier drops the packages' own license comments, so without this a
// deployed bundle (the docs site's /lab/) would carry their code and fonts
// without the notices their licenses ask for. Read from the module graph, so
// it lists what was bundled, not what package.json declares. It also
// credits the photographs the music player crops for its album art
// (src/scene/clients/covers/credits.json).

import { readdirSync, readFileSync } from "node:fs"
import { join } from "node:path"
import type { Plugin } from "vite"
import { COVERS_DIR, coverCredits, coverNotice } from "./scripts/check-bundle.mjs"

export const LICENSES_FILE = "THIRD-PARTY-LICENSES.txt"

/** The package directory a module id lives in, or null for the lab's own modules. */
export function packageDir(id: string): string | null {
  const path = id.split("?")[0]!.replaceAll("\\", "/")
  const at = path.lastIndexOf("/node_modules/")
  if (path.startsWith("\0") || at < 0) return null
  const rest = path.slice(at + "/node_modules/".length).split("/")
  const segments = rest[0]?.startsWith("@") ? 2 : 1
  if (rest.length <= segments) return null
  return path.slice(0, at + "/node_modules/".length) + rest.slice(0, segments).join("/")
}

const LICENSE_NAME = /^(licen[cs]e|copying|notice)(\.(md|txt))?$/i

/** One package's entry: a header line, then its license and NOTICE files, or a note that it ships none. */
function entry(dir: string): { name: string; text: string } {
  const pkg = JSON.parse(readFileSync(join(dir, "package.json"), "utf8")) as { name?: string; version?: string; license?: unknown }
  const name = pkg.name ?? dir
  const license = typeof pkg.license === "string" ? pkg.license : "see below"
  const files = readdirSync(dir)
    .filter((f) => LICENSE_NAME.test(f))
    .sort()
  const body = files.length ? files.map((f) => readFileSync(join(dir, f), "utf8").trim()).join("\n\n") : `(no license file in the package; package.json says ${license})`
  return { name, text: `${name}@${pkg.version ?? "?"} (${license})\n\n${body}` }
}

export function thirdPartyLicenses(): Plugin {
  return {
    name: "scoot-lab-third-party-licenses",
    apply: "build",
    generateBundle() {
      const dirs = new Set<string>()
      for (const id of this.getModuleIds()) {
        const dir = packageDir(id)
        if (dir) dirs.add(dir)
      }
      const entries = [...dirs].map(entry).sort((a, b) => (a.name < b.name ? -1 : a.name > b.name ? 1 : 0))
      const rule = `\n\n${"-".repeat(76)}\n\n`
      // The credits must check out before they are written into the notices.
      const credited = coverCredits(COVERS_DIR)
      if (credited.errors.length) this.error(`cover credits do not check out:\n${credited.errors.join("\n")}`)
      const covers = coverNotice(JSON.parse(readFileSync(join(COVERS_DIR, "credits.json"), "utf8")))
      const source = `The scoot design lab bundles the following third-party packages.${rule}${entries.map((e) => e.text).join(rule)}${rule}${covers}\n`
      this.emitFile({ type: "asset", fileName: LICENSES_FILE, source })
    },
  }
}
