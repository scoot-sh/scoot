// End-to-end: an agent makes a whole look of its own in the lab with
// agent-browser, through the page's controls only (accessibility snapshot,
// refs, click and fill: no lab.* calls, no WebMCP), and exports it.
//
//   AGENT_BROWSER=<agent-browser binary> node scripts/agent-look.mjs URL OUTDIR [NAME]
//
// URL is the served lab (pnpm dev, or pnpm build && pnpm preview). The steps,
// each a lookup in `agent-browser snapshot -i --json` by role and name:
//   1. Seeds tab: base #1b2a2f, accent #e8b04a, contrast 65, Apply to A;
//   2. Look tab: shape.radius 14 (a look part beyond the palette);
//   3. Generate tab: 4 seed variants of A's scene restyled flat, then Keep
//      variant 2 (composed into slot A);
//   4. Look tab, About: name NAME (default "my-look"), title, description;
//   5. Generate tab: Download bundle (.zip) to OUTDIR/NAME.zip.
// Also writes OUTDIR/lab-desktop.png (the stage, editor hidden, native mode)
// and OUTDIR/variants.png (the Generate tab after the sweep). Exits non-zero
// at the first step that does not land. scripts/agent-look-native.sh takes
// the zip on to scoot.

import { execFileSync } from "node:child_process"
import { existsSync, mkdirSync, statSync } from "node:fs"
import { join, resolve } from "node:path"

const [url, outArg, name = "my-look"] = process.argv.slice(2)
if (!url || !outArg) {
  console.error("usage: agent-look.mjs URL OUTDIR [NAME]")
  process.exit(2)
}
const out = resolve(outArg)
mkdirSync(out, { recursive: true })
const AB = process.env.AGENT_BROWSER ?? "agent-browser"
const session = ["--session", `agent-look-${process.pid}`]

function ab(...args) {
  return execFileSync(AB, [...session, ...args], { encoding: "utf8", stdio: ["ignore", "pipe", "pipe"], timeout: 120_000 })
}
/** The ref of the one interactive element with this role and accessible name. */
function ref(role, name) {
  const snap = JSON.parse(ab("snapshot", "-i", "--json"))
  const hits = Object.entries(snap.data.refs).filter(([, r]) => r.role === role && r.name === name)
  if (hits.length !== 1) throw new Error(`${hits.length} ${role} named "${name}" on the page`)
  return `@${hits[0][0]}`
}
const click = (role, name) => ab("click", ref(role, name))
const fill = (name, text) => ab("fill", ref("textbox", name), "--", text)
const step = (what) => console.log(`- ${what}`)
/** Wait until the page's text has `text` (status lines are role=status). */
function waitText(text, ms = 60_000) {
  ab("wait", "--text", text, "--timeout", String(ms))
}

try {
  ab("open", url)
  ab("set", "viewport", "2000", "1300")
  ab("wait", "2000")

  step("Seeds: base and accent, apply to A")
  click("tab", "Seeds")
  fill("seed.base", "#1b2a2f")
  fill("seed.accent", "#e8b04a")
  // A slider: focus it, then the arrow keys (60 to 65).
  ab("focus", ref("slider", "seed.contrast"))
  for (let i = 0; i < 5; i++) ab("press", "ArrowRight")
  click("button", "Apply to A")

  step("Look: shape.radius 14")
  click("tab", "Look")
  fill("shape.radius", "14")

  step("Generate: 4 flat variants of A's scene, keep variant 2")
  click("tab", "Generate")
  ab("select", ref("combobox", "Generate style"), "flat")
  click("button", "Generate variants")
  waitText("critique:")
  ab("screenshot", join(out, "variants.png"))
  click("button", "Keep variant 2")
  waitText("as A's wallpaper")

  step(`About: name ${name}`)
  click("tab", "Look")
  fill("name", name)
  fill("title", "My look")
  fill("description", "Made in the lab by an agent: seeded colors and a generated flat wallpaper.")

  step(`Export: ${name}.zip`)
  click("tab", "Generate")
  const zip = join(out, `${name}.zip`)
  ab("download", ref("button", "Generate download bundle"), zip)
  if (!existsSync(zip) || statSync(zip).size < 1000) throw new Error(`${zip} missing or too small`)

  step("Stage screenshot (native mode, editor hidden)")
  click("switch", "scoot-native only")
  click("button", "Hide editor")
  ab("wait", "1500")
  ab("screenshot", join(out, "lab-desktop.png"))
  console.log(`ok: ${zip}`)
} catch (e) {
  console.error(`agent-look: ${e.message}${e.stderr ? `\n${e.stderr}` : ""}`)
  try {
    ab("screenshot", join(out, "failed.png"))
  } catch {}
  process.exitCode = 1
} finally {
  try {
    ab("close")
  } catch {}
}
