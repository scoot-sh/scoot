---
title: "Lab: WebMCP actually on in the published lab, and tested"
status: "open"
area: "testing"
priority: "medium"
blocked: null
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
