// End-to-end: an agent makes a whole look of its own in the lab with
// agent-browser, through the page's controls only (accessibility snapshot,
// refs, click and fill: no lab.* calls, no WebMCP), and exports it.
//
//   AGENT_BROWSER=<agent-browser binary> node scripts/agent-look.mjs URL OUTDIR [NAME] [direct]
//
// URL is the served lab (pnpm dev, or pnpm build && pnpm preview). The steps,
// each a lookup in `agent-browser snapshot -i --json` by role and name:
//   1. Seeds tab: base #1b2a2f, accent #e8b04a, contrast 65, Apply to A,
//      then the "Seeds result" status says "Applied to A" (the look's
//      wallpaper scene is redrawn in the new colors);
//   2. Look tab: shape.radius 14 (a look part beyond the palette);
//   3. Generate tab: 4 seed variants of A's scene restyled flat, then Keep
//      variant 2 (composed into slot A) -- skipped with `direct`;
//   4. Look tab, About: name NAME (default "my-look"), title, description;
//   5. Download bundle to OUTDIR/NAME.zip: the Generate tab's button, or with
//      `direct` the File tab's "Download bundle (.zip)".
// With `direct` it then checks the zip's wallpaper is not the base look's
// shipped file (BASE_LOOK, default afterglow, the lab's first look): another
// name, other bytes, and a scene with no pins.
// Also writes OUTDIR/lab-desktop.png (the stage, editor hidden, native mode)
// and OUTDIR/variants.png (the Generate tab after the sweep). Exits non-zero
// at the first step that does not land. scripts/agent-look-native.sh takes
// the zip on to scoot.

import { execFileSync } from "node:child_process"
import { existsSync, mkdirSync, readFileSync, statSync } from "node:fs"
import { dirname, join, resolve } from "node:path"
import { fileURLToPath } from "node:url"

const [url, outArg, name = "my-look", mode = "generate"] = process.argv.slice(2)
if (!url || !outArg || !["generate", "direct"].includes(mode) || !/^[a-z0-9-]+$/.test(name)) {
  console.error("usage: agent-look.mjs URL OUTDIR [NAME] [direct]")
  process.exit(2)
}
const direct = mode === "direct"
const baseLook = process.env.BASE_LOOK ?? "afterglow"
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

/**
 * The zip's wallpaper is the scene redrawn in the seeded palette, not the
 * base look's shipped file: another name, other bytes, and no pinned roles
 * in its scene JSON. Read with python's zipfile (no zip library here).
 */
function notTheBase(zip) {
  const read = `import json,sys,zipfile
z=zipfile.ZipFile(sys.argv[1]); d="scoot-looks/"+sys.argv[2]+"/"
toml=z.read(d+"look.toml").decode()
img=next(l.split('"')[1] for l in toml.splitlines() if l.strip().startswith("image"))
scene=json.loads(z.read(d+"wallpaper.scene.json"))
sys.stdout.write(json.dumps({"image":img,"bytes":z.read(d+img).hex(),"pin":scene.get("pin",{})}))`
  const got = JSON.parse(execFileSync("python3", ["-I", "-c", read, zip, name], { encoding: "utf8", maxBuffer: 64 << 20 }))
  const shipped = join(dirname(fileURLToPath(import.meta.url)), "..", "..", "looks", baseLook, "wallpaper.webp")
  const theirs = readFileSync(shipped).toString("hex")
  if (got.image === "wallpaper.webp") throw new Error(`the zip names ${baseLook}'s shipped wallpaper.webp`)
  if (got.bytes === theirs) throw new Error(`the zip's ${got.image} is ${baseLook}'s shipped wallpaper.webp, byte for byte`)
  if (Object.keys(got.pin).length) throw new Error(`the zip's scene still pins ${Object.keys(got.pin).join(", ")}`)
  console.log(`  ${got.image}: ${got.bytes.length / 2} bytes, not ${baseLook}'s ${theirs.length / 2}-byte wallpaper.webp; scene pins none`)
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
  waitText("Applied to A")

  step("Look: shape.radius 14")
  click("tab", "Look")
  fill("shape.radius", "14")

  if (!direct) {
    step("Generate: 4 flat variants of A's scene, keep variant 2")
    click("tab", "Generate")
    ab("select", ref("combobox", "Generate style"), "flat")
    click("button", "Generate variants")
    waitText("critique:")
    ab("screenshot", join(out, "variants.png"))
    click("button", "Keep variant 2")
    waitText("as A's wallpaper")
  }

  step(`About: name ${name}`)
  click("tab", "Look")
  fill("name", name)
  fill("title", "My look")
  fill("description", "Made in the lab by an agent: seeded colors and a generated flat wallpaper.")

  const zip = join(out, `${name}.zip`)
  if (direct) {
    step(`Export from the File tab, no Generate: ${name}.zip`)
    click("tab", "File")
    ab("download", ref("button", "Download bundle (.zip)"), zip)
  } else {
    step(`Export: ${name}.zip`)
    click("tab", "Generate")
    ab("download", ref("button", "Download bundle (.zip) of slot A"), zip)
  }
  if (!existsSync(zip) || statSync(zip).size < 1000) throw new Error(`${zip} missing or too small`)
  if (direct) notTheBase(zip)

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
