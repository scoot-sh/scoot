#!/usr/bin/env node
// The built lab in a real Chromium, held to the accessibility bar: every
// WebMCP tool has a control a person can reach, and the page passes axe and
// a keyboard pass.
//
//     pnpm --dir lab build
//     CHROME=$chromium/bin/chromium node lab/scripts/a11y-check.cjs [DIST] [--report]
//
// DIST defaults to lab/dist; CHROME names a Chromium, as for
// webmcp-check.cjs. Three checks, beside each other, each in its own browser, the third in three:
//
//   1. Tool to UI. Every entry of src/tool-ui.ts that names a control (ui,
//      and each of its `more`) or a readable panel (reference with a panel)
//      resolves, after its `open` steps, to that role and exact accessible
//      name, visible; a `ui` control is also enabled and in the tab order
//      (or holds focus). Prints how many entries still wait for their
//      control or panel.
//   2. axe (axe-core, pinned in package.json) over the page, every editor
//      tab (the Reference tab with every card open and its read-outs drawn,
//      the Scene tab with a scene loaded and checked, the Bar tab with its
//      variants generated and one composed) and every surface
//      with its options: no serious or critical violation, outside the
//      exclusions in EXCLUDE (each says why). Color contrast axe leaves
//      undecided (a translucent or blurred background, text over a
//      gradient) is measured from the pixels under the glyphs and held to
//      4.5:1, 3:1 for large text (measureContrast).
//   3. Keyboard. Tab walks each editor tab (the Reference tab's cards
//      open), the editor head's slot switch, the top capsules, each
//      surface's options (SURFACE_OPTIONS),
//      the bar and the surfaces with controls (KEYBOARD_SURFACES; the launcher, which
//      holds the keys as scootlaunch does, by launcherKeys): every control Tab
//      reaches shows a focus indicator (its pixels change when it takes
//      focus, with text selection drawn transparent so it does not pass
//      for one), and every focusable
//      control there is reached. Each Select in the top bar, a surface's
//      options and the editor opens with Enter, has an item highlighted from
//      the keyboard (at once or after ArrowDown), and closes with Escape
//      back to its trigger. The greeter's power confirm opens on Enter with
//      focus on Cancel, Tab reaches its action, Escape gives focus back to
//      the button that opened it, and a Tab out closes it; with the fades
//      on, no frame between has focus on the body, and focus moved away
//      during the fade-in closes it (powerConfirmKeys).
//
// Prints one JSON line per check (three for the keyboard) and exits 1 when any fails (--report also
// lists each contrast that was measured).

"use strict"
const fs = require("fs")
const http = require("http")
const path = require("path")

const args = process.argv.slice(2)
const REPORT = args.includes("--report")
const DIST = path.resolve(args.find((a) => !a.startsWith("--")) ?? path.join(__dirname, "..", "dist"))
const LAB = path.join(__dirname, "..")
const TYPES = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".webp": "image/webp", ".png": "image/png", ".jpg": "image/jpeg", ".jpeg": "image/jpeg", ".woff2": "font/woff2", ".woff": "font/woff", ".txt": "text/plain" }

const TABS = ["Look", "Seeds", "Generate", "Scene", "Bar", "Contrast", "Apps", "Gaps", "File", "Reference"]
// The surface toggles by name, after "Surface " (wallpaper, windows and bar are on already).
const SURFACES = ["popup", "launcher", "window switcher", "notifications", "notification center", "look picker", "osd", "quit question", "lock", "greeter", "agent", "auth kit"]
// The surfaces with options in the header (src/options/), by toggle name and the group's data-surface-options.
const SURFACE_OPTIONS = [
  ["greeter", "greeter"],
  ["lock", "lock"],
  ["notifications", "notifications"],
  ["auth kit", "authkit"],
  ["look picker", "picker"],
]

// axe findings the gate does not hold the lab to, by rule and the element
// they sit in. Each is a color the lab shows on purpose, not lab chrome.
const EXCLUDE = [
  // The desktop mock draws scoot's surfaces in the look's own colors over
  // its wallpaper (frosted, blurred, a canvas): axe cannot see the pixels
  // behind the text, and the look's contrast is the Contrast tab's and
  // lab.critique()'s to measure, against the real pixels.
  { rule: "color-contrast", within: ".stage-box", why: "the desktop mock: the look's colors over its wallpaper" },
  // The Seeds preview shows the seeded look's own dim on its own surface,
  // with the ratio printed beside it.
  { rule: "color-contrast", within: ".preview", why: "the Seeds preview: the seeded look's own colors" },
  // Each Contrast row's sample draws the pair the row measures, failing
  // pairs included: that is the point of the row.
  { rule: "color-contrast", within: ".sample", why: "a Contrast row's sample: the pair under test" },
]

function chromium() {
  if (process.env.CHROME) {
    fs.accessSync(process.env.CHROME, fs.constants.X_OK)
    return { launcher: require("playwright-core").chromium, executablePath: process.env.CHROME }
  }
  try {
    return { launcher: require("playwright").chromium, executablePath: undefined }
  } catch {
    return { launcher: require("playwright-core").chromium, executablePath: undefined }
  }
}

function serve(root) {
  const server = http.createServer((req, res) => {
    const rel = decodeURIComponent(new URL(req.url, "http://x").pathname)
    let file = path.join(root, rel.endsWith("/") ? `${rel}index.html` : rel)
    if (!file.startsWith(root + path.sep) && file !== root) file = ""
    fs.readFile(file, (err, body) => {
      if (err) {
        res.statusCode = 404
        return res.end()
      }
      res.setHeader("content-type", TYPES[path.extname(file)] ?? "application/octet-stream")
      res.end(body)
    })
  })
  return new Promise((resolve) => server.listen(0, "127.0.0.1", () => resolve(server)))
}

/** src/tool-ui.ts, through TypeScript's transpiler: it imports nothing at run time. */
function loadManifest() {
  const ts = require("typescript")
  const src = fs.readFileSync(path.join(LAB, "src", "tool-ui.ts"), "utf8")
  const js = ts.transpileModule(src, { compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 } }).outputText
  const mod = { exports: {} }
  new Function("module", "exports", "require", js)(mod, mod.exports, () => {
    throw new Error("src/tool-ui.ts must import nothing at run time")
  })
  return mod.exports
}

async function open(page, url) {
  await page.goto(url)
  await page.waitForFunction(() => window.lab && document.querySelector('[role="tablist"]'), null, { timeout: 60_000 })
  // Fonts and the first wallpaper raster settle before anything is measured.
  await page.evaluate(() => document.fonts.ready)
  await page.waitForTimeout(400)
  await page.mouse.move(1, 1)
}

async function tab(page, name) {
  await page.getByRole("tab", { name, exact: true }).click()
  await page.getByRole("tabpanel", { name, exact: true }).waitFor({ timeout: 5_000 })
  await page.mouse.move(1, 1)
}

/** Open every card on the editor tab shown (src/editor/reference/Disclosure.vue). */
async function expandAll(page) {
  const closed = page.locator("aside [role='tabpanel'] [data-disclosure][aria-expanded='false']")
  for (let n = await closed.count(); n > 0; n = await closed.count()) await closed.first().click()
  await page.waitForTimeout(200)
}

/** Press a button and wait for a status line to say it finished (its text matching `done`). */
async function pressAndWait(page, button, status, done) {
  await page.getByRole("button", { name: button, exact: true }).click()
  await page.waitForFunction(
    ({ status, done }) => new RegExp(done).test(document.querySelector(`[role='status'][aria-label='${status}']`)?.textContent ?? ""),
    { status, done: done.source },
    { timeout: 60_000 },
  )
  await page.mouse.move(1, 1)
}

/**
 * The tabs whose content shows only after a step: every Reference card
 * opened and its read-outs drawn (preview, critique, ID map), a scene
 * composed into slot A, loaded and checked in the Scene tab, and bar variants generated, one
 * used and composed into slot A in the Bar tab (so its export shows), so
 * axe and the keyboard see them.
 */
async function fill(page, t) {
  if (t === "Reference") {
    await expandAll(page)
    await pressAndWait(page, "Draw preview", "Preview result", /^(Drew|Not drawn)/)
    await pressAndWait(page, "Run critique", "Critique result", /^(Slot|Not run)/)
    await pressAndWait(page, "Draw ID map", "ID map result", /^(Drew|Not drawn)/)
  } else if (t === "Scene") {
    // The lab ships no scene library and the shipped looks wear photos, so
    // slot A first gets a small scene of its own for Load to offer.
    const r = await page.evaluate(() => window.lab.composeWallpaper({ version: 1, seed: 3, layers: [{ type: "sky" }, { type: "sun" }, { type: "ridges" }] }, "a"))
    if (!r.ok) throw new Error(`lab.composeWallpaper: ${r.error ?? JSON.stringify(r.errors)}`)
    await pressAndWait(page, "Load scene", "Scene result", /^(Loaded|Not loaded)/)
    await pressAndWait(page, "Validate scene", "Scene result", /^(Valid|Refused|Not checked)/)
  } else if (t === "Bar") {
    await pressAndWait(page, "Generate bar variants", "Bar variants result", /variant|Not generated/)
    await pressAndWait(page, "Use variant 1", "Bar result", /^Variant 1/)
    await pressAndWait(page, "Compose into A", "Bar result", /^(Composed|Not composed)/)
  }
}

async function surface(page, name, on) {
  const toggle = page.getByRole("button", { name: `Surface ${name}`, exact: true })
  if ((await toggle.getAttribute("aria-pressed")) !== String(on)) await toggle.click()
  await page.waitForTimeout(300)
  await page.mouse.move(1, 1)
}

// 1. Tool to UI ---------------------------------------------------------

async function reveal(page, steps) {
  for (const s of steps ?? []) {
    if ("tab" in s) await tab(page, s.tab)
    else if ("surface" in s) await surface(page, s.surface, true)
    else if ("expand" in s) {
      const b = page.getByRole("button", { name: s.expand, exact: true })
      if ((await b.getAttribute("aria-expanded")) === "false") await b.click()
      await page.waitForTimeout(100)
    }
    else {
      const r = await page.evaluate(({ fn, a }) => window.lab[fn](...a), { fn: s.lab, a: s.args ?? [] })
      if (r && r.ok === false) throw new Error(`lab.${s.lab}: ${r.error ?? JSON.stringify(r.errors)}`)
      await page.waitForTimeout(200)
    }
  }
}

async function toolUi(page, url, manifest) {
  const failures = []
  const partial = []
  const pending = []
  let checked = 0
  let more = 0
  let dirty = true
  for (const [tool, entry] of Object.entries(manifest.TOOL_UI)) {
    if (manifest.pending(entry)) {
      pending.push(`${tool}: ${entry.missing ?? `reference panel (${entry.reference})`}`)
      continue
    }
    const control = entry.ui ?? entry.panel
    if (!control) continue
    // A step that is not a tab change leaves the page changed: the next entry starts fresh.
    if (dirty) {
      await page.evaluate(() => localStorage.clear()).catch(() => {})
      await open(page, url)
    }
    dirty = (entry.open ?? []).some((s) => !("tab" in s))
    try {
      await reveal(page, entry.open)
      const ok = await checkControl(page, tool, control, !!entry.ui, failures)
      for (const m of entry.ui ? (entry.more ?? []) : []) {
        await reveal(page, m.open)
        if (m.open?.some((st) => !("tab" in st))) dirty = true
        if (await checkControl(page, tool, m.ui, true, failures)) more++
      }
      if (ok) checked++
      if (entry.partial) partial.push(`${tool}: ${entry.partial}`)
    } catch (e) {
      failures.push(`${tool}: ${e.message}`)
      dirty = true
    }
  }
  return { check: "tool-ui", ok: failures.length === 0, tools: Object.keys(manifest.TOOL_UI).length, checked, more, missing: pending.length, pending, partial, failures }
}

/** One control: there, visible, and (a `ui` control) enabled and in the tab order; a panel not empty. Records a failure and returns false otherwise. */
async function checkControl(page, tool, control, isUi, failures) {
  const all = page.getByRole(control.role, { name: control.name, exact: true })
  await all.first().waitFor({ state: "attached", timeout: 3_000 }).catch(() => {})
  const n = await all.count()
  const el = n ? all.first() : null
  const state = el
    ? await el.evaluate((node) => {
        const r = node.getBoundingClientRect()
        const cs = getComputedStyle(node)
        return {
          visible: r.width > 0 && r.height > 0 && cs.visibility !== "hidden" && !node.closest("[inert], [aria-hidden='true']"),
          disabled: node.matches(":disabled, [aria-disabled='true']"),
          // A roving group's member (a radio, a tab) is reached through the one member in the tab order.
          tabbable:
            node.tabIndex >= 0 ||
            (["radio", "tab", "option"].includes(node.getAttribute("role") ?? "") &&
              [...(node.closest("[role='radiogroup'], [role='tablist'], [role='listbox']") ?? node.parentElement).querySelectorAll(`[role='${node.getAttribute("role")}']`)].some((m) => m.tabIndex >= 0)),
          focused: document.activeElement === node,
          text: (node.textContent ?? "").trim().length,
        }
      })
    : null
  const what = `${control.role} "${control.name}"`
  const before = failures.length
  if (!state) failures.push(`${tool}: no ${what}`)
  else if (n > 1) failures.push(`${tool}: ${n} controls are named ${what}`)
  else if (!state.visible) failures.push(`${tool}: ${what} is not visible`)
  else if (isUi && state.disabled) failures.push(`${tool}: ${what} is disabled`)
  else if (isUi && !state.tabbable && !state.focused) failures.push(`${tool}: ${what} is not in the tab order`)
  else if (!isUi && !state.text) failures.push(`${tool}: ${what} is empty`)
  return failures.length === before
}

// 2. axe ----------------------------------------------------------------

const AXE = fs.readFileSync(require.resolve("axe-core/axe.min.js"), "utf8")

async function axe(page, label, include) {
  await page.addScriptTag({ content: AXE })
  return page.evaluate(
    async ({ label, include, exclude }) => {
      const res = await window.axe.run(include ? { include: [include] } : document, { resultTypes: ["violations", "incomplete"] })
      const blocking = []
      const excluded = []
      for (const v of res.violations) {
        if (v.impact !== "serious" && v.impact !== "critical") continue
        for (const node of v.nodes) {
          const el = document.querySelector(node.target.join(" "))
          const why = exclude.find((x) => x.rule === v.id && el?.closest(x.within))
          ;(why ? excluded : blocking).push({ rule: v.id, impact: v.impact, target: node.target.join(" "), why: why?.why, summary: (node.failureSummary ?? "").split("\n").slice(1, 3).join(" ").trim() })
        }
      }
      // Contrast axe could not decide (a translucent or blurred background,
      // a gradient, text over an image): measured from pixels below, unless
      // an exclusion covers it.
      const undecided = []
      for (const v of res.incomplete) {
        if (v.id !== "color-contrast") continue
        for (const node of v.nodes) {
          const target = node.target.join(" ")
          const el = document.querySelector(target)
          if (el && !exclude.some((x) => x.rule === v.id && el.closest(x.within))) undecided.push({ target, why: node.any[0]?.data?.messageKey ?? "" })
        }
      }
      return { label, violations: res.violations.length, blocking, excluded: excluded.length, undecided }
    },
    { label, include, exclude: EXCLUDE },
  )
}

async function axePass(page, url) {
  const runs = []
  await open(page, url)
  // Each undecided element once: the top bar is in every surface's run.
  const done = new Set()
  const measure = async (run) => {
    run.measured = []
    for (const u of run.undecided) {
      if (done.has(u.target)) continue
      done.add(u.target)
      run.measured.push({ ...(await confirmedContrast(page, u.target)), why: u.why })
    }
    return run
  }
  runs.push(await measure(await axe(page, "page")))
  for (const t of TABS) {
    await tab(page, t)
    await fill(page, t)
    runs.push(await measure(await axe(page, `tab ${t}`, "aside")))
  }
  for (const s of SURFACES) {
    await surface(page, s, true)
    runs.push(await measure(await axe(page, `surface ${s}`, "main")))
    await surface(page, s, false)
  }
  const blocking = runs.flatMap((r) => r.blocking.map((b) => ({ at: r.label, ...b })))
  // Undecided contrast: a measured ratio under the bar blocks; one that
  // could not be measured (nothing on screen) is listed.
  const low = runs.flatMap((r) => r.measured.filter((m) => m.ok === false).map((m) => ({ at: r.label, rule: "color-contrast (measured)", ...m })))
  const unmeasured = runs.flatMap((r) => r.measured.filter((m) => m.unmeasured).map((m) => ({ at: r.label, ...m })))
  blocking.push(...low)
  return {
    check: "axe",
    ok: blocking.length === 0,
    runs: runs.map((r) => ({ at: r.label, violations: r.violations, blocking: r.blocking.length, excluded: r.excluded, measured: r.measured.filter((m) => !m.unmeasured).length })),
    blocking,
    unmeasured,
    // Low once and not again: told, so that one that comes often is seen.
    unsteady: runs.flatMap((r) => r.measured.filter((m) => m.ok && m.readings).map((m) => ({ at: r.label, ...m }))),
    measured: REPORT ? runs.flatMap((r) => r.measured.map((m) => ({ at: r.label, ...m }))) : undefined,
  }
}

/**
 * One pixel decides, and the page may still paint: a low ratio has to be there each of three times, half a second
 * apart. A color that is too weak is; `readings` keeps what was read when it was not.
 */
async function confirmedContrast(page, target) {
  const readings = []
  for (;;) {
    const m = await measureContrast(page, target)
    readings.push(m.ratio)
    if (m.ok !== false || readings.length === 3) return readings.length > 1 ? { ...m, readings } : m
    await page.waitForTimeout(500)
  }
}

/**
 * The contrast axe left undecided, from the pixels. The element is shot
 * as drawn and with its glyphs' fill made transparent (not its color: a
 * switch thumb or a border painted in currentColor stays): the pixels that
 * change are its glyphs, and the second shot is the background under each.
 * The text color, with its alpha and every ancestor's opacity, composited
 * over that background is the ink. The worst glyph pixel is the ratio,
 * held to 4.5:1 (3:1 for large text). Pixels beside the text (a switch, a
 * swatch) do not count.
 */
async function measureContrast(page, target) {
  const at = await page.evaluate((target) => {
    const el = document.querySelector(target)
    if (!el) return null
    el.scrollIntoView({ block: "center", inline: "nearest" })
    const cs = getComputedStyle(el)
    const r = el.getBoundingClientRect()
    const px = (v) => parseFloat(v) || 0
    const box = {
      l: r.left + px(cs.borderLeftWidth) + px(cs.paddingLeft),
      t: r.top + px(cs.borderTopWidth) + px(cs.paddingTop),
      r: r.right - px(cs.borderRightWidth) - px(cs.paddingRight),
      b: r.bottom - px(cs.borderBottomWidth) - px(cs.paddingBottom),
    }
    const l = Math.max(0, Math.round(box.l))
    const t = Math.max(0, Math.round(box.t))
    const w = Math.min(innerWidth, Math.round(box.r)) - l
    const h = Math.min(innerHeight, Math.round(box.b)) - t
    if (w < 1 || h < 1 || cs.visibility === "hidden") return { empty: true }
    // The text color as sRGB bytes, whatever space the CSS wrote it in.
    const g = new OffscreenCanvas(1, 1).getContext("2d")
    g.fillStyle = cs.color
    g.fillRect(0, 0, 1, 1)
    const [cr, cg, cb, ca] = g.getImageData(0, 0, 1, 1).data
    let alpha = ca / 255
    for (let a = el; a; a = a.parentElement) alpha *= parseFloat(getComputedStyle(a).opacity)
    const size = px(cs.fontSize)
    const large = size >= 24 || (size >= 18.66 && Number(cs.fontWeight) >= 700)
    el.setAttribute("data-a11y-ink", "")
    return { clip: { x: l, y: t, width: w, height: h }, ink: [cr, cg, cb], alpha, large }
  }, target)
  if (!at || at.empty) return { target, unmeasured: at ? "nothing shown" : "gone" }
  const drawn = await shot(page, at.clip)
  const style = await page.addStyleTag({ content: "[data-a11y-ink], [data-a11y-ink] * { -webkit-text-fill-color: transparent !important; text-shadow: none !important; }" })
  const bg = await shot(page, at.clip)
  await style.evaluate((s) => s.remove())
  const ratio = await page.evaluate(
    async ({ b64, drawn64, ink, alpha }) => {
      document.querySelector("[data-a11y-ink]")?.removeAttribute("data-a11y-ink")
      const pixels = async (b64) => {
        const bmp = await createImageBitmap(await (await fetch(`data:image/png;base64,${b64}`)).blob())
        const c = new OffscreenCanvas(bmp.width, bmp.height)
        const g = c.getContext("2d")
        g.drawImage(bmp, 0, 0)
        return g.getImageData(0, 0, bmp.width, bmp.height).data
      }
      const [d, t] = await Promise.all([pixels(b64), pixels(drawn64)])
      const lin = (v) => ((v /= 255) <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4)
      const lum = (r, g, b) => 0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b)
      let worst = Infinity
      for (let i = 0; i < d.length; i += 4) {
        // A glyph pixel moved from the background toward the ink: some
        // coverage of this element's own text, not noise at a thumb's edge
        // or a child's text in another color (measured on its own).
        const fg = ink.map((v, k) => v * alpha + d[i + k] * (1 - alpha))
        const v = [t[i] - d[i], t[i + 1] - d[i + 1], t[i + 2] - d[i + 2]]
        const w = [fg[0] - d[i], fg[1] - d[i + 1], fg[2] - d[i + 2]]
        if (Math.max(...v.map(Math.abs)) < 16) continue
        const ww = w[0] * w[0] + w[1] * w[1] + w[2] * w[2]
        if (!ww) continue
        const cover = (v[0] * w[0] + v[1] * w[1] + v[2] * w[2]) / ww
        if (cover < 0.2 || cover > 1.3 || Math.max(...v.map((x, k) => Math.abs(x - cover * w[k]))) >= 24) continue
        const bl = lum(d[i], d[i + 1], d[i + 2])
        const fl = lum(...fg)
        worst = Math.min(worst, (Math.max(bl, fl) + 0.05) / (Math.min(bl, fl) + 0.05))
      }
      return worst === Infinity ? null : worst
    },
    { b64: bg.toString("base64"), drawn64: drawn.toString("base64"), ink: at.ink, alpha: at.alpha },
  )
  // No glyph of its color on screen: text that vanishes into its
  // background fails like a low ratio.
  if (ratio === null) return { target, ratio: 1, needs: at.large ? 3 : 4.5, ok: false, note: "no glyph of its color found" }
  const needs = at.large ? 3 : 4.5
  return { target, ratio: Math.round(ratio * 100) / 100, needs, ok: ratio >= needs }
}

// 3. Keyboard -----------------------------------------------------------

/** What Tab must reach in a region: focusable, shown, not disabled; a roving group (tabs, radios) counts its tabbable member. */
async function reachable(page, root) {
  return page.evaluate((root) => {
    const region = document.querySelector(root)
    const sel = "a[href], button, input, select, textarea, [tabindex], [contenteditable=''], [contenteditable='true']"
    const ROVING = new Set(["tab", "radio", "option", "menuitem", "menuitemradio", "menuitemcheckbox", "treeitem", "gridcell"])
    const out = []
    for (const el of region ? region.querySelectorAll(sel) : []) {
      el.removeAttribute("data-a11y-key")
      const r = el.getBoundingClientRect()
      const cs = getComputedStyle(el)
      if (!r.width || !r.height || cs.visibility === "hidden" || cs.display === "none") continue
      if (el.matches(":disabled, [aria-disabled='true']") || el.closest("[inert], [aria-hidden='true']")) continue
      // Kept out of the tab order on purpose: each color swatch's picker
      // (the hex field beside it sets the same value), and a number
      // field's − and + (ui-sdk; ArrowUp and ArrowDown in the field step it).
      if (el.matches(".l-swatch input[type='color']")) continue
      const controls = el.getAttribute("aria-controls")
      if (el.tabIndex < 0 && controls && el.closest("[role='group']")?.querySelector(`[id='${CSS.escape(controls)}']`)?.tabIndex >= 0) continue
      const key = el.getAttribute("aria-label") || el.textContent.trim().slice(0, 40) || el.tagName
      if (el.tabIndex < 0) {
        if (!ROVING.has(el.getAttribute("role") ?? "")) out.push({ key, tabbable: false })
        continue
      }
      el.setAttribute("data-a11y-key", String(out.length))
      out.push({ key, tabbable: true, id: out.length })
    }
    return out
  }, root)
}

async function shot(page, box) {
  return page.screenshot({ clip: box, animations: "disabled", caret: "hide" })
}

// Whether two shots of the same box differ by more than raster noise: a
// few pixels a level or two apart come and go between identical frames
// (text and backdrop filters), so a change is at least 3 pixels with a
// channel 16 levels apart. Decoded in the page: nothing to install.
async function differs(page, a, b) {
  return page.evaluate(
    async ([a, b]) => {
      const pixels = async (b64) => {
        const bmp = await createImageBitmap(await (await fetch(`data:image/png;base64,${b64}`)).blob())
        const c = new OffscreenCanvas(bmp.width, bmp.height)
        const g = c.getContext("2d")
        g.drawImage(bmp, 0, 0)
        return g.getImageData(0, 0, bmp.width, bmp.height).data
      }
      const [p, q] = await Promise.all([pixels(a), pixels(b)])
      if (p.length !== q.length) return true
      let n = 0
      for (let i = 0; i < p.length; i += 4) {
        if (Math.max(Math.abs(p[i] - q[i]), Math.abs(p[i + 1] - q[i + 1]), Math.abs(p[i + 2] - q[i + 2])) >= 16 && ++n >= 3) return true
      }
      return false
    },
    [a.toString("base64"), b.toString("base64")],
  )
}

async function walk(page, label, root, start) {
  const targets = await reachable(page, root)
  await start()
  const reached = new Set()
  const unseen = []
  const seen = new Set()
  for (let i = 0; i < 600; i++) {
    await page.keyboard.press("Tab")
    const cur = await page.evaluate((root) => {
      document.querySelector("[data-a11y-cur]")?.removeAttribute("data-a11y-cur")
      const el = document.activeElement
      if (!el || !el.closest(root)) return null
      el.setAttribute("data-a11y-cur", "")
      // The clip: the control, grown by how far its own focus ring reaches
      // outside it (outline, outer box-shadows), and by a small wrapper's
      // ring where the focus style sits there instead (a swatch cell, a
      // slider thumb). Never a wrapper that holds another control: a
      // neighbour reacting to focus-within (a field row's reset ×) is not
      // this control's indicator.
      const reach = (node) => {
        const cs = getComputedStyle(node)
        let r = cs.outlineStyle !== "none" ? parseFloat(cs.outlineWidth) + Math.max(0, parseFloat(cs.outlineOffset)) : 0
        for (const sh of cs.boxShadow === "none" ? [] : cs.boxShadow.split(/,(?![^(]*\))/)) {
          if (/inset/.test(sh)) continue
          const [x = 0, y = 0, blur = 0, spread = 0] = (sh.match(/-?[\d.]+px/g) ?? []).map(parseFloat)
          r = Math.max(r, Math.max(Math.abs(x), Math.abs(y)) + blur + spread)
        }
        return Math.min(r, 12)
      }
      const own = el.getBoundingClientRect()
      let box = { l: own.left, t: own.top, r: own.right, b: own.bottom }
      const grow = (rect, by) => {
        box = { l: Math.min(box.l, rect.left - by), t: Math.min(box.t, rect.top - by), r: Math.max(box.r, rect.right + by), b: Math.max(box.b, rect.bottom + by) }
      }
      grow(own, reach(el))
      const area = Math.max(1, own.width * own.height)
      for (let a = el.parentElement, k = 0; a && k < 3; a = a.parentElement, k++) {
        const ar = a.getBoundingClientRect()
        if (ar.width * ar.height > 4 * area) break
        if ([...a.querySelectorAll("a[href], button, input, select, textarea, [tabindex]")].some((o) => o !== el && o.tabIndex >= 0)) break
        grow(ar, reach(a))
      }
      const x = Math.max(0, Math.floor(box.l) - 1)
      const y = Math.max(0, Math.floor(box.t) - 1)
      return { key: el.getAttribute("data-a11y-key"), name: el.getAttribute("aria-label") || el.textContent.trim().slice(0, 40) || el.tagName, box: { x, y, width: Math.ceil(box.r) + 1 - x, height: Math.ceil(box.b) + 1 - y } }
    }, root)
    if (!cur) {
      // Focus left the region: done once something in it was reached.
      if (seen.size) break
      continue
    }
    const id = cur.key ?? cur.name
    if (seen.has(id)) break
    seen.add(id)
    if (cur.key !== null) reached.add(Number(cur.key))
    if (cur.box.width < 2 || cur.box.height < 2) continue
    // The indicator: the control's pixels with focus, against the same
    // pixels once focus has stepped back to the control before it.
    // Back to it from script, not Tab: Shift+Tab from the page's first
    // control leaves the page, and Tab back would not return to it.
    const focused = await shot(page, cur.box)
    // Shift+Tab can scroll a panel to the previous control: put every
    // scroller back, or a shifted panel passes for an indicator.
    await page.evaluate(() => {
      for (let a = document.querySelector("[data-a11y-cur]")?.parentElement; a; a = a.parentElement) a.dataset.a11yScroll = `${a.scrollLeft},${a.scrollTop}`
    })
    await page.keyboard.press("Shift+Tab")
    await page.evaluate(() => {
      for (const a of document.querySelectorAll("[data-a11y-scroll]")) {
        const [l, t] = a.dataset.a11yScroll.split(",").map(Number)
        a.scrollLeft = l
        a.scrollTop = t
        delete a.dataset.a11yScroll
      }
    })
    const before = await shot(page, cur.box)
    const back = await page.evaluate(() => {
      const el = document.querySelector("[data-a11y-cur]")
      el?.focus({ preventScroll: true })
      return !!el && document.activeElement === el
    })
    if (!back) throw new Error(`a11y-check: focus did not return to ${cur.name}`)
    if (!(await differs(page, focused, before))) unseen.push(cur.name)
  }
  const unreached = targets.filter((t) => !t.tabbable || !reached.has(t.id)).map((t) => (t.tabbable ? t.key : `${t.key} (tabindex -1)`))
  return { at: label, controls: targets.length, reached: reached.size, unreached, noIndicator: unseen }
}

// Surfaces with controls, by toggle name and root. Two hold the keys
// while open, as natively, so focus never leaves them for an indicator to
// mark: the look picker (Tab moves its wallpaper; its listbox is checked
// by the tool-to-UI pass) and the launcher (launcherKeys). The window
// switcher, OSD and agent chip have nothing to press.
const KEYBOARD_SURFACES = [
  ["popup", "[data-side='a'] [data-surface='popups']"],
  ["notifications", "[data-side='a'] [data-surface='notifications']"],
  ["notification center", "[data-side='a'] [data-surface='notify-center']"],
  ["lock", "[data-side='a'] [data-surface='lock']"],
  ["greeter", "[data-side='a'] [data-surface='greeter']"],
  // The auth kit's sheet draws each component in fixed states (fields drawn
  // focused, buttons forced to hover or pressed): pictures of states, not
  // controls. Its live focus chain is what a key reaches.
  ["auth kit", "[data-side='a'] [data-surface='authkit'] .chain"],
]

/**
 * The launcher, as scootlaunch: opened from its toggle with Enter, focus is
 * in the search field, inside its entry ring (`.field:focus-within`; the
 * default look's filled field draws it transparent, gap:surface-levels);
 * Tab and Shift+Tab move the selection and leave focus there; Escape
 * closes it and focus is back on the toggle.
 */
async function launcherKeys(page) {
  const root = "[data-side='a'] [data-surface='launcher']"
  const failures = []
  const toggle = page.getByRole("button", { name: "Surface launcher", exact: true })
  await toggle.focus()
  await page.keyboard.press("Enter")
  await page.waitForTimeout(300)
  const at = () =>
    page.evaluate((root) => {
      const el = document.activeElement
      const field = el?.closest(".field")
      return {
        name: el?.closest(root) ? el.getAttribute("aria-label") : null,
        ring: field ? getComputedStyle(field).boxShadow !== "none" : false,
        selected: document.querySelector(`${root} [data-highlighted]`)?.textContent.trim() ?? null,
        open: !!document.querySelector(root),
      }
    }, root)
  const first = await at()
  if (first.name !== "Search applications") failures.push(`launcher: focus is not in its field on open (${first.name})`)
  else if (!first.ring) failures.push("launcher: the field draws no entry ring while it has focus")
  await page.keyboard.press("Tab")
  const next = await at()
  if (next.name !== "Search applications") failures.push("launcher: Tab moves focus out of the field")
  else if (next.selected === first.selected) failures.push("launcher: Tab does not move the selection")
  await page.keyboard.press("Shift+Tab")
  const back = await at()
  if (back.name !== "Search applications" || back.selected !== first.selected) failures.push("launcher: Shift+Tab does not move the selection back")
  await page.keyboard.press("Escape")
  await page.waitForTimeout(300)
  const closed = await at()
  if (closed.open) failures.push("launcher: Escape does not close it")
  else if (!(await toggle.evaluate((el) => document.activeElement === el))) failures.push("launcher: focus does not return to its toggle")
  return { at: "surface launcher (holds the keys)", controls: 1, reached: failures.length ? 0 : 1, unreached: failures, noIndicator: [] }
}

/**
 * The greeter's power confirm, as scootui's PowerActions: Enter on Shut
 * down opens the confirm with focus on Cancel; Tab moves to the action;
 * Escape closes it with focus back on Shut down; a Tab out of it closes it.
 * With the page's transitions on (the pass turns them off), every frame and
 * the first task after every DOM change, from the Enter to well after the
 * Escape, is sampled: focus is never on the body, so no frame shows the
 * confirm, or the row coming back, with focus lost, and no key lands there. Focus moved elsewhere while the confirm
 * fades in closes it and stays where it was moved.
 */
async function powerConfirmKeys(page) {
  const root = "[data-side='a'] [data-surface='greeter']"
  const failures = []
  await surface(page, "greeter", true)
  // The real fades: the pass's transitions-off sheet is set aside here.
  const transitions = (on) =>
    page.evaluate((on) => {
      for (const st of document.querySelectorAll("style")) if (st.textContent.includes("transition: none !important")) st.disabled = on
    }, on)
  await transitions(true)
  const at = () =>
    page.evaluate((root) => {
      const el = document.activeElement
      const confirm = document.querySelector(`${root} [role='alertdialog']`)
      return {
        inConfirm: !!confirm && confirm.contains(el),
        name: el?.closest(root) ? (el.getAttribute("aria-label") ?? el.textContent.trim()) : null,
        open: !!confirm,
      }
    }, root)
  const record = () =>
    page.evaluate((root) => {
      const seen = []
      const sample = (why) => {
        const el = document.activeElement
        seen.push({ t: Math.round(performance.now()), why, confirm: !!document.querySelector(`${root} [role='alertdialog']`), body: !el || el === document.body })
      }
      // After each DOM change, at the next task: the first point a key or
      // a click can be dispatched. (Within the patch's own microtasks the
      // confirm is briefly in the DOM before Vue's post-flush enter hook
      // focuses Cancel; no frame and no event sees that.)
      const mo = new MutationObserver(() => setTimeout(() => sample("task"), 0))
      mo.observe(document.querySelector(root), { childList: true, subtree: true })
      let on = true
      const frame = () => {
        if (!on) return
        sample("frame")
        requestAnimationFrame(frame)
      }
      requestAnimationFrame(frame)
      window.__powerFocusStop = () => {
        on = false
        mo.disconnect()
        return seen
      }
    }, root)
  const opener = page.locator(`${root} button[aria-label='Shut down']`)
  const arm = async () => {
    await opener.focus()
    await page.keyboard.press("Enter")
    await page.waitForTimeout(400)
  }
  await opener.focus()
  await record()
  await page.keyboard.press("Enter")
  await page.waitForTimeout(400)
  const armed = await at()
  if (!armed.open) failures.push("power: Enter on Shut down opens no confirm")
  else if (!armed.inConfirm || armed.name !== "Cancel") failures.push(`power: focus is not on Cancel when the confirm opens (${armed.name})`)
  await page.keyboard.press("Tab")
  const next = await at()
  if (!next.inConfirm || next.name !== "Shut down") failures.push(`power: Tab from Cancel does not reach the action (${next.name})`)
  await page.keyboard.press("Escape")
  await page.waitForTimeout(400)
  const closed = await at()
  if (closed.open) failures.push("power: Escape does not close the confirm")
  else if (closed.name !== "Shut down") failures.push(`power: focus does not return to Shut down (${closed.name})`)
  const seen = await page.evaluate(() => window.__powerFocusStop())
  const lost = seen.filter((s) => s.body)
  if (lost.length) failures.push(`power: focus is on the body while the confirm opens or closes (${JSON.stringify(lost.slice(0, 3))} of ${seen.length} samples)`)
  // Focus moved away during the fade-in: the confirm closes, focus stays.
  await page.evaluate((root) => {
    const r = document.querySelector(root)
    const other = [...(r?.querySelectorAll("button, input, [tabindex]:not([tabindex='-1'])") ?? [])].find(
      (el) => !el.closest("[data-greet-power]") && !el.disabled && el.getBoundingClientRect().width > 0,
    )
    other?.setAttribute("data-a11y-elsewhere", "")
  }, root)
  const elsewhere = page.locator(`${root} [data-a11y-elsewhere]`)
  if ((await elsewhere.count()) === 0) failures.push("power: no control outside the power row to move focus to")
  else {
    await opener.focus()
    await page.keyboard.press("Enter")
    await page.waitForTimeout(20)
    await elsewhere.focus()
    await page.waitForTimeout(400)
    const moved = await at()
    const kept = await elsewhere.evaluate((el) => document.activeElement === el)
    if (moved.open) failures.push("power: focus moved away during the fade-in leaves the confirm open")
    if (!kept) failures.push(`power: focus moved away during the fade-in is pulled back (${moved.name})`)
  }
  await transitions(false)
  await arm()
  await page.keyboard.press("Shift+Tab")
  await page.waitForTimeout(400)
  if ((await at()).open) failures.push("power: a Tab out of the confirm leaves it open")
  await surface(page, "greeter", false)
  return { at: "greeter power confirm", controls: 1, reached: failures.length ? 0 : 1, unreached: failures, noIndicator: [] }
}

/** Every Select: Enter opens its menu with an item highlighted, ArrowDown moves the highlight, Escape closes it and focus is back on the trigger. */
async function selectMenus(page) {
  const failures = []
  let checked = 0
  for (const t of [null, ...TABS, ...SURFACE_OPTIONS.map(([name, key]) => ({ name, key }))]) {
    if (typeof t === "string") await tab(page, t)
    else if (t) await surface(page, t.name, true)
    const root = typeof t === "string" ? "aside [role='tabpanel']" : t ? `[data-surface-options='${t.key}']` : "main header.top"
    const n = await page.locator(`${root} [role='combobox'][aria-haspopup='listbox'], ${root} button[aria-haspopup='listbox']`).count()
    for (let i = 0; i < n; i++) {
      const trigger = page.locator(`${root} [role='combobox'][aria-haspopup='listbox'], ${root} button[aria-haspopup='listbox']`).nth(i)
      if (!(await trigger.isVisible()) || (await trigger.isDisabled())) continue
      const name = (await trigger.getAttribute("aria-label")) ?? (await trigger.textContent())?.trim()
      await trigger.focus()
      await page.keyboard.press("Enter")
      await page.waitForTimeout(150)
      const opened = await page.evaluate(() => {
        const list = [...document.querySelectorAll("[role='listbox']")].find((l) => l.getBoundingClientRect().height > 0 && !l.closest("[data-surface]"))
        const hi = list?.querySelector("[role='option'][data-highlighted]")
        return { open: !!list, highlighted: hi?.textContent?.trim() ?? null }
      })
      await page.keyboard.press("ArrowDown")
      const moved = await page.evaluate(() => document.querySelector("[role='option'][data-highlighted]")?.textContent?.trim() ?? null)
      await page.keyboard.press("Escape")
      await page.waitForTimeout(150)
      const back = await trigger.evaluate((el) => document.activeElement === el)
      checked++
      if (!opened.open) failures.push(`${name}: Enter opens no menu`)
      else if (!opened.highlighted && !moved) failures.push(`${name}: no item is highlighted from the keyboard`)
      else if (!back) failures.push(`${name}: Escape does not return focus to the trigger`)
    }
    if (t && typeof t !== "string") await surface(page, t.name, false)
  }
  return { at: "select menus", controls: checked, reached: checked - failures.length, unreached: failures, noIndicator: [] }
}

// The keyboard check waits more than it works, so its parts run beside each other: some
// editor tabs each, and what is no tab.
const KEYBOARD_PARTS = [TABS.slice(0, 6), TABS.slice(6), null]

async function keyboardPass(page, url, tabs) {
  const panels = []
  await open(page, url)
  // Tabbing into a text field selects its text: the highlight must not
  // pass for a focus ring. Transitions off, so both shots are of a
  // settled state.
  await page.addStyleTag({ content: "::selection { background: transparent !important; color: inherit !important; } *, *::before, *::after { transition: none !important; }" })
  // A region walked from the last control before it in document order.
  const before = (root) =>
    page.evaluate((root) => {
      const r = document.querySelector(root)
      const all = [...document.querySelectorAll("button, input, textarea, [tabindex]:not([tabindex='-1'])")]
      all.filter((el) => r && r.compareDocumentPosition(el) & Node.DOCUMENT_POSITION_PRECEDING && !r.contains(el)).pop()?.focus()
    }, root)
  // Every tab before those is opened and filled in too: what that leaves behind has controls of its own.
  for (const t of tabs ? TABS.slice(0, TABS.indexOf(tabs.at(-1)) + 1) : TABS) {
    await tab(page, t)
    await fill(page, t)
    if (tabs?.includes(t)) panels.push(await walk(page, `tab ${t}`, "aside [role='tabpanel']", () => page.getByRole("tab", { name: t, exact: true }).focus()))
  }
  if (!tabs) await keyboardBesideTabs(page, panels, before)
  const bad = panels.filter((p) => p.unreached.length || p.noIndicator.length)
  return { check: `keyboard, ${tabs ? `tabs ${tabs[0]} to ${tabs.at(-1)}` : "beside the tabs"}`, ok: bad.length === 0, panels }
}

async function keyboardBesideTabs(page, panels, before) {
  // The editor head's slot switch (a radio group: Tab reaches the checked one).
  panels.push(await walk(page, "editor slot switch", "aside [role='radiogroup'][aria-label='Edit slot']", () => before("aside [role='radiogroup'][aria-label='Edit slot']")))
  panels.push(await walk(page, "top capsules", "main header.top", () => page.evaluate(() => document.activeElement?.blur())))
  // Each surface's options, walked from the control before them (the look
  // picker's too: Tab in the header moves focus while it holds the other keys).
  for (const [name, key] of SURFACE_OPTIONS) {
    const root = `[data-surface-options='${key}']`
    await surface(page, name, true)
    panels.push(await walk(page, `${name} options`, root, () => before(root)))
    await surface(page, name, false)
  }
  // The desktop's own controls: the bar, and each surface with something
  // to press, walked from the last control before it in document order.
  panels.push(await walk(page, "bar", "[data-side='a'] [data-surface='bar']", () => before("[data-side='a'] [data-surface='bar']")))
  for (const [name, root] of KEYBOARD_SURFACES) {
    await surface(page, name, true)
    panels.push(await walk(page, `surface ${name}`, root, () => before(root)))
    await surface(page, name, false)
  }
  panels.push(await launcherKeys(page))
  panels.push(await powerConfirmKeys(page))
  panels.push(await selectMenus(page))
}

async function main() {
  if (!fs.existsSync(path.join(DIST, "index.html"))) throw new Error(`a11y-check: no built lab at ${DIST} (pnpm --dir lab build)`)
  const manifest = loadManifest()
  const server = await serve(DIST)
  const url = `http://127.0.0.1:${server.address().port}/`
  const { launcher, executablePath } = chromium()
  // Beside each other, each in a browser of its own: no draft, surface or focus
  // from one check in the next. All are told, also when one fails.
  const checks = [(page) => toolUi(page, url, manifest), (page) => axePass(page, url), ...KEYBOARD_PARTS.map((tabs) => (page) => keyboardPass(page, url, tabs))]
  const run = async (check) => {
    const browser = await launcher.launch({ executablePath })
    try {
      // Reduced motion: focus rings and fills land at once, so a screenshot
      // never catches a transition halfway.
      const context = await browser.newContext({ viewport: { width: 1920, height: 1200 }, reducedMotion: "reduce" })
      const page = await context.newPage()
      const errors = []
      page.on("pageerror", (e) => errors.push(e.message))
      const r = await check(page)
      if (errors.length) Object.assign(r, { ok: false, pageErrors: errors })
      return r
    } finally {
      await browser.close()
    }
  }
  let failed = false
  try {
    for (const r of await Promise.allSettled(checks.map(run))) {
      if (r.status === "fulfilled") console.log(JSON.stringify(r.value))
      else console.error(r.reason?.message ?? r.reason)
      if (r.status === "rejected" || !r.value.ok) failed = true
    }
  } finally {
    server.close()
  }
  if (failed) {
    console.error("a11y-check: FAIL")
    process.exit(1)
  }
  console.log("a11y-check: ok")
}

main().catch((e) => {
  console.error(e.message ?? e)
  process.exit(1)
})
