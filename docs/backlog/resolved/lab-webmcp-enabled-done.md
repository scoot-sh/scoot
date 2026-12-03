---
title: "Lab: WebMCP actually on in the published lab, and tested"
status: "resolved"
area: "resolved"
priority: null
blocked: null
resolved: "2026-12-03"
---

# Lab: WebMCP actually on in the published lab, and tested

Filed 2026-12-02 (user request: "make sure WebMCP is enabled"). Serves
**computer use**: the lab is designed to be driven by an agent, and WebMCP
is how an agent in the browser reaches it without a bridge.

## The gap

The lab registers its tools, but nothing shows that a real browser sees
them:

- `lab/src/agent.ts` registers ui-sdk's `snapshot`/`query`/`act` through
  `registerTools` and the lab's own `lab_*` tools through
  `document.modelContext?.registerTool(...)`, and swallows any error
  (`.catch(() => {})`). When the API is missing, or has a different name or
  shape, every `lab_*` tool silently goes unregistered (how ui-sdk's
  `registerTools` fails is unchecked).
- Every test stubs `document.modelContext` with the shape `agent.ts`
  expects (`lab/tests/agent.test.ts:14` and others). The tests check the
  lab against its own assumption, not against a browser.
- The published bundle (www.scoot.sh/lab/) has no origin-trial token or
  any other opt-in, and nothing records which browser, version or flag
  WebMCP needs to work there.

## What to do

1. **Pin the API against the browser that ships it.** Name the browser,
   version and flag or origin trial. Check the entry point
   (`document.modelContext` or `navigator.modelContext`) and the
   `registerTool` shape (`execute`, `inputSchema`, `annotations`) against
   that browser, not memory. Fix `agent.ts` if they differ, and register
   through one helper instead of two paths.
2. **Turn it on where it is published.** If the browser needs an origin
   trial, add the token for www.scoot.sh to the bundle (check-bundle.mjs
   must allow it), and record its expiry so it is renewed.
3. **Stop failing silently.** Log one console warning naming the reason
   when registration is refused or the API is missing, and report it in
   `lab.snapshot()` (for example `webmcp: "on" | "absent" | "refused:
   <reason>"`), so an agent and a person can both tell.
4. **Test it in a real browser.** Add a Playwright check against the
   built bundle in a browser with WebMCP enabled: list the registered
   tools, call `lab_snapshot` and one write tool (`lab_apply_look`) through
   WebMCP, and assert both results. If CI's Chromium can't enable it,
   say so and make it a scripted manual check with its last run recorded.
5. **Document it** in lab/README.md: what to enable, where, and how to see
   that it worked.

## Not in this ticket

New tools. The lab already exposes its whole API as `lab_*` tools, and
gaps in that set belong to the feature that adds the call.

## Resolution (2026-12-03)

- **API, pinned against Chromium 158** (Playwright's 158.0.8127.36 and the
  flake's nixpkgs 158.0.8127.88): `document.modelContext` with
  `registerTool(tool, { signal })` returning a promise, plus `getTools()`
  and `executeTool()`; no `navigator.modelContext`. Enabled by
  `--enable-features=WebMCP` (the Finch name chromestatus lists), by
  `--enable-experimental-web-platform-features`, or by
  `chrome://flags/#enable-webmcp-testing`. The shape `agent.ts` already used
  matched; with the switch, the old code registered all 47 tools.
- **One path**: `lab/src/webmcp.ts` registers ui-sdk's three tools (built
  from `agent.tools`, ui-sdk's annotations, executed through the agent's
  public methods) and every `lab_*` tool, and settles
  `lab.snapshot().webmcp` (`pending`, `on`, `absent`, `refused: …`) with one
  console warning when it is not `on`. ui-sdk's own `registerTools` drops
  refusals outside its dev build, and (read from its source) would throw
  synchronously, failing agent.ts, on a
  registerTool that returned no promise (Chrome 150).
- **Real browser**: `lab/scripts/webmcp-check.cjs`, in the CI `lab` job
  with the flake's Chromium.
- **Found on the way**: `lab_generate_look`'s input schema nested the
  whole scene schema (276 KB), past agent-browser's 256 KiB per-record cap,
  so agent-browser listed and invoked none of the lab's tools. It now takes
  `wallpaperSpec: { type: "object" }` like its siblings; a test holds each
  record under 32 KiB.
- **Origin trial**: `lab/origin-trial.mjs`, the meta tag from
  `vite.config.ts`, the check in `check-bundle.mjs`. The token is a human
  step: [lab-webmcp-origin-trial-token](../testing/lab-webmcp-origin-trial-token.md).

