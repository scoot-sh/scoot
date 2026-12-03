#!/usr/bin/env node
// The built lab in a real Chromium, through WebMCP itself: does the browser
// take the lab's tools, and do they answer when the browser calls them?
//
//     pnpm --dir lab build
//     CHROME=$chromium/bin/chromium node lab/scripts/webmcp-check.cjs [DIST]
//
// DIST defaults to lab/dist. CHROME names a Chromium (CI: the flake's
// nixpkgs#chromium); unset, a `playwright` with its own browser is used. It
// serves DIST on 127.0.0.1 (a secure context, as WebMCP requires) and runs
// two browsers:
//
//   WebMCP on (--enable-features=WebMCP, the switch the origin trial and
//   chrome://flags/#enable-webmcp-testing turn on): getTools() lists
//   ui-sdk's snapshot/query/act and the lab_* tools, executeTool() runs
//   lab_snapshot (webmcp "on"), lab_list_looks, then lab_apply_look, and a
//   second lab_snapshot shows the applied look in slot a.
//   WebMCP off (no switch): lab.snapshot().webmcp is "absent" and the page
//   warns exactly once.
//
// Prints one JSON line per browser and exits 1 on the first failed check.
// Chromium's executeTool returns the tool's result JSON-serialized.

"use strict"
const fs = require("fs")
const http = require("http")
const path = require("path")

const DIST = path.resolve(process.argv[2] ?? path.join(__dirname, "..", "dist"))
const TYPES = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".webp": "image/webp", ".png": "image/png", ".jpg": "image/jpeg", ".jpeg": "image/jpeg", ".woff2": "font/woff2", ".woff": "font/woff", ".txt": "text/plain" }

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

function check(cond, what, detail) {
  if (!cond) throw new Error(`webmcp-check: FAIL: ${what}${detail === undefined ? "" : `: ${JSON.stringify(detail).slice(0, 400)}`}`)
}

/** Open the lab and wait until the WebMCP registration has settled. */
async function open(browser, url) {
  const page = await browser.newPage()
  const warnings = []
  const errors = []
  page.on("console", (m) => m.type() === "warning" && /WebMCP/.test(m.text()) && warnings.push(m.text()))
  page.on("pageerror", (e) => errors.push(e.message))
  await page.goto(url)
  await page.waitForFunction(() => window.lab && window.lab.snapshot().webmcp !== "pending", null, { timeout: 60_000 })
  return { page, warnings, errors }
}

async function withWebMcp(browser, url) {
  const { page, warnings, errors } = await open(browser, url)
  const r = await page.evaluate(async () => {
    const mc = document.modelContext
    if (!mc) return { missing: true }
    // A refusal fails here with its reason, before executeTool is handed a tool that is not there.
    const status = window.lab.snapshot().webmcp
    if (status !== "on") return { status }
    const tools = await mc.getTools()
    const byName = new Map(tools.map((t) => [t.name, t]))
    const call = async (name, input) => JSON.parse(await mc.executeTool(byName.get(name), input))
    const before = await call("lab_snapshot", {})
    const looks = await call("lab_list_looks", {})
    const names = (looks.presets ?? []).map((l) => l.name)
    const target = names.find((n) => n !== before.a?.name)
    const applied = target ? await call("lab_apply_look", { name: target, fresh: true }) : null
    const after = await call("lab_snapshot", {})
    const uiSnapshot = await call("snapshot", {})
    return {
      status: window.lab.snapshot().webmcp,
      names: tools.map((t) => t.name),
      largest: tools.map((t) => [t.name, JSON.stringify({ name: t.name, description: t.description, inputSchema: t.inputSchema, annotations: t.annotations }).length]).sort((x, y) => y[1] - x[1])[0],
      annotations: Object.fromEntries(["snapshot", "act", "lab_snapshot", "lab_apply_look"].map((n) => [n, byName.get(n)?.annotations ? { readOnlyHint: byName.get(n).annotations.readOnlyHint, consequentialHint: byName.get(n).annotations.consequentialHint } : null])),
      before: { webmcp: before.webmcp, a: before.a?.name },
      looks: names,
      target,
      applied,
      after: { webmcp: after.webmcp, a: after.a?.name },
      uiSnapshotIsList: Array.isArray(uiSnapshot),
    }
  })
  await page.close()
  check(!r.missing, "document.modelContext is missing with --enable-features=WebMCP")
  check(r.status === "on", 'lab.snapshot().webmcp is "on" before any tool is called', r.status)
  check(errors.length === 0, "page errors", errors)
  check(r.status === "on", 'lab.snapshot().webmcp is "on"', r.status)
  check(warnings.length === 0, "no WebMCP warning when it is on", warnings)
  check(new Set(r.names).size === r.names.length, "tool names are unique", r.names)
  for (const n of ["act", "query", "snapshot", "lab_snapshot", "lab_apply_look", "lab_list_looks"]) check(r.names.includes(n), `getTools() lists ${n}`, r.names)
  check(r.names.filter((n) => !n.startsWith("lab_")).sort().join() === "act,query,snapshot", "the only non-lab tools are ui-sdk's three", r.names)
  // agent-browser refuses its whole WebMCP catalog when one record passes 256 KiB.
  check(r.largest[1] < 262144, "every tool record is under agent-browser's 256 KiB cap", r.largest)
  check(r.annotations.lab_snapshot?.readOnlyHint === true && r.annotations.lab_apply_look?.readOnlyHint === false, "the browser keeps the readOnlyHint annotations", r.annotations)
  check(r.annotations.act?.consequentialHint === true, "the browser keeps act's consequentialHint", r.annotations)
  check(r.before.webmcp === "on" && typeof r.before.a === "string", "lab_snapshot through executeTool returns the snapshot with webmcp on", r.before)
  check(r.looks.length >= 2 && typeof r.target === "string", "lab_list_looks lists a look to switch to", r.looks)
  check(r.applied?.ok === true, "lab_apply_look through executeTool succeeds", r.applied)
  check(r.after.a === r.target, "slot a shows the applied look afterwards", r.after)
  check(r.uiSnapshotIsList, "ui-sdk's snapshot answers through executeTool")
  return { webmcp: r.status, tools: r.names.length, largestRecord: r.largest, applied: `${r.before.a} -> ${r.after.a}` }
}

async function withoutWebMcp(browser, url) {
  const { page, warnings, errors } = await open(browser, url)
  const r = await page.evaluate(() => ({ status: window.lab.snapshot().webmcp, api: typeof document.modelContext }))
  await page.close()
  check(errors.length === 0, "page errors", errors)
  check(r.api === "undefined", "no document.modelContext without the switch", r.api)
  check(r.status === "absent", 'lab.snapshot().webmcp is "absent"', r.status)
  check(warnings.length === 1 && /WebMCP is off/.test(warnings[0]), "exactly one WebMCP warning", warnings)
  return { webmcp: r.status, warning: warnings[0] }
}

async function main() {
  check(fs.existsSync(path.join(DIST, "index.html")), `a built lab at ${DIST} (pnpm --dir lab build)`)
  const server = await serve(DIST)
  const url = `http://127.0.0.1:${server.address().port}/`
  const { launcher, executablePath } = chromium()
  try {
    for (const [name, args, run] of [
      ["on", ["--enable-features=WebMCP"], withWebMcp],
      ["off", [], withoutWebMcp],
    ]) {
      const browser = await launcher.launch({ executablePath, args })
      try {
        console.log(JSON.stringify({ webmcp: name, chromium: browser.version(), ...(await run(browser, url)) }))
      } finally {
        await browser.close()
      }
    }
  } finally {
    server.close()
  }
  console.log("webmcp-check: ok")
}

main().catch((e) => {
  console.error(e.message ?? e)
  process.exit(1)
})
