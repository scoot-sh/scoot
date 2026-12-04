#!/usr/bin/env node
// The built lab in a real Chromium, held to the accessibility bar: every
// WebMCP tool has a control a person can reach, and the page passes axe and
// a keyboard pass.
//
//     pnpm --dir lab build
//     CHROME=$chromium/bin/chromium node lab/scripts/a11y-check.cjs [DIST] [--report]
//
// DIST defaults to lab/dist; CHROME names a Chromium, as for
// webmcp-check.cjs. Three checks, each in a fresh browser context:
//
//   1. Tool to UI. Every entry of src/tool-ui.ts that names a control (ui)
//      or a readable panel (reference with a panel) resolves, after its
//      `open` steps, to that role and exact accessible name, visible; a `ui`
//      control is also enabled and in the tab order (or holds focus).
//      Prints how many entries still wait for their control or panel.
//   2. axe (axe-core, pinned in package.json) over the page, every editor
//      tab and every surface: no serious or critical violation, outside the
//      exclusions in EXCLUDE (each says why).
//   3. Keyboard. Tab walks each editor tab, the top capsules and the bar:
//      every control Tab reaches shows a focus indicator (its pixels change
//      when it takes focus), and every focusable control there is reached.
//
// Prints one JSON line per check and exits 1 when any fails (--report runs
// all three before exiting; by default the first failing check stops it).

"use strict"
const fs = require("fs")
const http = require("http")
const path = require("path")

const args = process.argv.slice(2)
const REPORT = args.includes("--report")
const DIST = path.resolve(args.find((a) => !a.startsWith("--")) ?? path.join(__dirname, "..", "dist"))
const LAB = path.join(__dirname, "..")
const TYPES = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".webp": "image/webp", ".png": "image/png", ".jpg": "image/jpeg", ".jpeg": "image/jpeg", ".woff2": "font/woff2", ".woff": "font/woff", ".txt": "text/plain" }

const TABS = ["Look", "Seeds", "Generate", "Contrast", "Apps", "Gaps", "File"]
// The surface toggles by name, after "Surface " (wallpaper, windows and bar are on already).
const SURFACES = ["popup", "launcher", "window switcher", "notifications", "notification center", "look picker", "osd", "lock", "greeter", "agent", "auth kit"]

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
      const all = page.getByRole(control.role, { name: control.name, exact: true })
      await all.first().waitFor({ state: "attached", timeout: 3_000 }).catch(() => {})
      const el = (await all.count()) ? all.first() : null
      const state = el
        ? await el.evaluate((node) => {
            const r = node.getBoundingClientRect()
            const cs = getComputedStyle(node)
            return {
              visible: r.width > 0 && r.height > 0 && cs.visibility !== "hidden" && !node.closest("[inert], [aria-hidden='true']"),
              disabled: node.matches(":disabled, [aria-disabled='true']"),
              tabbable: node.tabIndex >= 0,
              focused: document.activeElement === node,
              text: (node.textContent ?? "").trim().length,
            }
          })
        : null
      const what = `${control.role} "${control.name}"`
      if (!state) failures.push(`${tool}: no ${what}`)
      else if (!state.visible) failures.push(`${tool}: ${what} is not visible`)
      else if (entry.ui && state.disabled) failures.push(`${tool}: ${what} is disabled`)
      else if (entry.ui && !state.tabbable && !state.focused) failures.push(`${tool}: ${what} is not in the tab order`)
      else if (entry.panel && !state.text) failures.push(`${tool}: ${what} is empty`)
      else checked++
      if (entry.partial) partial.push(`${tool}: ${entry.partial}`)
    } catch (e) {
      failures.push(`${tool}: ${e.message}`)
      dirty = true
    }
  }
  return { check: "tool-ui", ok: failures.length === 0, tools: Object.keys(manifest.TOOL_UI).length, checked, missing: pending.length, pending, partial, failures }
}

// 2. axe ----------------------------------------------------------------

const AXE = fs.readFileSync(require.resolve("axe-core/axe.min.js"), "utf8")

async function axe(page, label, include) {
  await page.addScriptTag({ content: AXE })
  return page.evaluate(
    async ({ label, include, exclude }) => {
      const res = await window.axe.run(include ? { include: [include] } : document, { resultTypes: ["violations"] })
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
      return { label, violations: res.violations.length, blocking, excluded: excluded.length }
    },
    { label, include, exclude: EXCLUDE },
  )
}

async function axePass(page, url) {
  const runs = []
  await open(page, url)
  runs.push(await axe(page, "page"))
  for (const t of TABS) {
    await tab(page, t)
    runs.push(await axe(page, `tab ${t}`, "aside"))
  }
  for (const s of SURFACES) {
    await surface(page, s, true)
    runs.push(await axe(page, `surface ${s}`, "main"))
    await surface(page, s, false)
  }
  const blocking = runs.flatMap((r) => r.blocking.map((b) => ({ at: r.label, ...b })))
  return { check: "axe", ok: blocking.length === 0, runs: runs.map((r) => ({ at: r.label, violations: r.violations, blocking: r.blocking.length, excluded: r.excluded })), blocking }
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
      if (el.matches("input[type='color']")) continue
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
      const r = el.getBoundingClientRect()
      return { key: el.getAttribute("data-a11y-key"), name: el.getAttribute("aria-label") || el.textContent.trim().slice(0, 40) || el.tagName, box: { x: Math.max(0, r.x - 4), y: Math.max(0, r.y - 4), width: r.width + 8, height: r.height + 8 } }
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
    await page.keyboard.press("Shift+Tab")
    const before = await shot(page, cur.box)
    const back = await page.evaluate(() => {
      const el = document.querySelector("[data-a11y-cur]")
      el?.focus({ preventScroll: true })
      return !!el && document.activeElement === el
    })
    if (!back) throw new Error(`a11y-check: focus did not return to ${cur.name}`)
    if (focused.equals(before)) unseen.push(cur.name)
  }
  const unreached = targets.filter((t) => !t.tabbable || !reached.has(t.id)).map((t) => (t.tabbable ? t.key : `${t.key} (tabindex -1)`))
  return { at: label, controls: targets.length, reached: reached.size, unreached, noIndicator: unseen }
}

async function keyboardPass(page, url) {
  const panels = []
  await open(page, url)
  for (const t of TABS) {
    await tab(page, t)
    panels.push(await walk(page, `tab ${t}`, "aside [role='tabpanel']", () => page.getByRole("tab", { name: t, exact: true }).focus()))
  }
  panels.push(await walk(page, "top capsules", "main header.top", () => page.evaluate(() => document.activeElement?.blur())))
  panels.push(
    await walk(page, "bar", "[data-side='a'] [data-surface='bar']", () =>
      page.evaluate(() => {
        // From the last control before the bar in document order.
        const bar = document.querySelector("[data-side='a'] [data-surface='bar']")
        const before = [...document.querySelectorAll("button, input, [tabindex]:not([tabindex='-1'])")].filter((el) => bar && bar.compareDocumentPosition(el) & Node.DOCUMENT_POSITION_PRECEDING).pop()
        before?.focus()
      }),
    ),
  )
  const bad = panels.filter((p) => p.unreached.length || p.noIndicator.length)
  return { check: "keyboard", ok: bad.length === 0, panels }
}

async function main() {
  if (!fs.existsSync(path.join(DIST, "index.html"))) throw new Error(`a11y-check: no built lab at ${DIST} (pnpm --dir lab build)`)
  const manifest = loadManifest()
  const server = await serve(DIST)
  const url = `http://127.0.0.1:${server.address().port}/`
  const { launcher, executablePath } = chromium()
  const browser = await launcher.launch({ executablePath })
  let failed = false
  try {
    for (const run of [(page) => toolUi(page, url, manifest), (page) => axePass(page, url), (page) => keyboardPass(page, url)]) {
      // A fresh context each: no draft or surface from one check in the next.
      // Reduced motion: focus rings and fills land at once, so a screenshot
      // never catches a transition halfway.
      const context = await browser.newContext({ viewport: { width: 1920, height: 1200 }, reducedMotion: "reduce" })
      const page = await context.newPage()
      const errors = []
      page.on("pageerror", (e) => errors.push(e.message))
      const r = await run(page)
      await context.close()
      if (errors.length) Object.assign(r, { ok: false, pageErrors: errors })
      console.log(JSON.stringify(r))
      if (!r.ok) {
        failed = true
        if (!REPORT) break
      }
    }
  } finally {
    await browser.close()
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
