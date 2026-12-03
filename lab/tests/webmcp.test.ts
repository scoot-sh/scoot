// The one WebMCP path (src/webmcp.ts): every way a browser can answer
// (no API, a refusal, a throw, Chrome 150's promise-less registerTool, an
// abort) ends in the status lab.snapshot() reports and at most one warning.
// What a real browser does with the tools is lab/scripts/webmcp-check.cjs.
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest"
import { REASON_MAX, REGISTER_TIMEOUT_MS, registerWebMcp, webmcpStatus, type ModelContext, type WebMcpTool } from "../src/webmcp"
// Vue reads `document` when it loads: load it (through the lab state) before
// the fake `document` below exists, as tests/agent.test.ts does.
import "../src/state"

const tool = (name: string): WebMcpTool => ({ name, description: name, inputSchema: { type: "object", properties: {} }, annotations: { readOnlyHint: true }, execute: () => ({ ok: true }) })
const TOOLS = [tool("a"), tool("b"), tool("c")]

/** A modelContext that keeps what it took, refusing the names in `refuse` the way Chromium does (a rejected promise). */
function context(refuse: Record<string, unknown> = {}): ModelContext & { taken: Map<string, { tool: WebMcpTool; signal?: AbortSignal }> } {
  const taken = new Map<string, { tool: WebMcpTool; signal?: AbortSignal }>()
  return {
    taken,
    registerTool: async (t, options) => {
      if (t.name in refuse) throw refuse[t.name]
      taken.set(t.name, { tool: t, signal: options?.signal })
    },
  }
}

let warn: ReturnType<typeof vi.spyOn>
beforeEach(() => {
  warn = vi.spyOn(console, "warn").mockImplementation(() => {})
})
afterEach(() => warn.mockRestore())

describe("registerWebMcp", () => {
  it("is on when the browser takes every tool, each with the caller's signal, and warns about nothing", async () => {
    const mc = context()
    const signal = new AbortController().signal
    expect(await registerWebMcp(mc, TOOLS, signal)).toBe("on")
    expect(webmcpStatus()).toBe("on")
    expect([...mc.taken.keys()]).toEqual(["a", "b", "c"])
    expect([...mc.taken.values()].every((t) => t.signal === signal)).toBe(true)
    expect(mc.taken.get("a")!.tool).toBe(TOOLS[0])
    expect(warn).not.toHaveBeenCalled()
  })

  it("is pending until the browser answers", async () => {
    let answer!: () => void
    const p = registerWebMcp({ registerTool: () => new Promise<void>((r) => (answer = r)) }, [tool("a")], new AbortController().signal)
    expect(webmcpStatus()).toBe("pending")
    answer()
    expect(await p).toBe("on")
  })

  it.each([
    ["undefined", undefined],
    ["null", null],
    ["an object without registerTool (navigator-era shape)", {} as ModelContext],
  ])("is absent with %s, with one warning naming why", async (_, mc) => {
    expect(await registerWebMcp(mc, TOOLS, new AbortController().signal)).toBe("absent")
    expect(webmcpStatus()).toBe("absent")
    expect(warn).toHaveBeenCalledTimes(1)
    expect(String(warn.mock.calls[0]![0])).toMatch(/WebMCP is off: this browser has no document\.modelContext.*window\.lab still works/)
  })

  it("names an insecure context as the reason it is absent", async () => {
    expect(await registerWebMcp(undefined, TOOLS, new AbortController().signal, false)).toBe("absent")
    expect(String(warn.mock.calls[0]![0])).toMatch(/not a secure context/)
  })

  it("reports a refusal with the tool, the error and how many more, in one warning", async () => {
    const dup = Object.assign(new Error("Duplicate tool name"), { name: "InvalidStateError" })
    const policy = Object.assign(new Error("tools is not allowed"), { name: "NotAllowedError" })
    const mc = context({ b: dup, c: policy })
    const s = await registerWebMcp(mc, TOOLS, new AbortController().signal)
    expect(s).toBe("refused: b: InvalidStateError: Duplicate tool name (and 1 more of 3)")
    expect(webmcpStatus()).toBe(s)
    expect([...mc.taken.keys()]).toEqual(["a"])
    expect(warn).toHaveBeenCalledTimes(1)
    expect(String(warn.mock.calls[0]![0])).toBe("lab: WebMCP refused 2 of 3 tools: b: InvalidStateError: Duplicate tool name; c: NotAllowedError: tools is not allowed")
  })

  it("reports a single refusal without a count, and a non-Error rejection as its string", async () => {
    expect(await registerWebMcp(context({ a: "nope" }), TOOLS, new AbortController().signal)).toBe("refused: a: nope")
  })

  it("never throws: a registerTool that throws synchronously is a refusal", async () => {
    const mc: ModelContext = {
      registerTool: () => {
        throw new TypeError("bad tool")
      },
    }
    await expect(registerWebMcp(mc, [tool("a")], new AbortController().signal)).resolves.toBe("refused: a: TypeError: bad tool")
  })

  it("takes Chrome 150's registerTool, which returns no promise, as taken", async () => {
    const names: string[] = []
    const mc: ModelContext = { registerTool: (t) => void names.push(t.name) }
    expect(await registerWebMcp(mc, TOOLS, new AbortController().signal)).toBe("on")
    expect(names).toEqual(["a", "b", "c"])
  })

  it("does not call an abort (a hot reload unregistering) a refusal", async () => {
    const ac = new AbortController()
    const mc: ModelContext = { registerTool: (_t, o) => new Promise<void>((_, reject) => o?.signal?.addEventListener("abort", () => reject(o.signal!.reason))) }
    const p = registerWebMcp(mc, TOOLS, ac.signal)
    ac.abort()
    await p
    expect(warn).not.toHaveBeenCalled()
    expect(webmcpStatus()).not.toMatch(/^refused/)
  })

  it("clips each refusal's reason, in the status and the warning", async () => {
    const huge = Object.assign(new Error("x".repeat(5000)), { name: "InvalidStateError" })
    const s = await registerWebMcp(context({ a: huge, b: huge }), TOOLS, new AbortController().signal)
    // "refused: " + one clipped reason + " (and 1 more of 3)"
    expect(s.length).toBeLessThanOrEqual("refused: ".length + REASON_MAX + " (and 1 more of 3)".length)
    expect(s).toMatch(/^refused: a: InvalidStateError: x+… \(and 1 more of 3\)$/)
    const warning = String(warn.mock.calls[0]![0])
    expect(warning.length).toBeLessThan(2 * REASON_MAX + 100)
    expect(warning.match(/…/g)).toHaveLength(2)
  })

  it(`ends a registration the browser never answers in "refused: timeout" (${REGISTER_TIMEOUT_MS / 1000} s by default), with one warning`, async () => {
    const mc: ModelContext = { registerTool: () => new Promise<void>(() => {}) }
    expect(await registerWebMcp(mc, TOOLS, new AbortController().signal, true, 20)).toMatch(/^refused: timeout /)
    expect(webmcpStatus()).toMatch(/^refused: timeout /)
    expect(warn).toHaveBeenCalledTimes(1)
    expect(REGISTER_TIMEOUT_MS).toBe(10_000)
  })

  it("lets a registration that answers after the timeout update the status, without a second warning", async () => {
    let answer!: () => void
    const late = new Promise<void>((r) => (answer = r))
    expect(await registerWebMcp({ registerTool: () => late }, [tool("a")], new AbortController().signal, true, 20)).toMatch(/^refused: timeout/)
    answer()
    await vi.waitFor(() => expect(webmcpStatus()).toBe("on"))
    expect(warn).toHaveBeenCalledTimes(1)
  })

  it("does not call a timeout after an abort a refusal", async () => {
    const ac = new AbortController()
    const p = registerWebMcp({ registerTool: () => new Promise<void>(() => {}) }, TOOLS, ac.signal, true, 20)
    ac.abort()
    await p
    expect(warn).not.toHaveBeenCalled()
    expect(webmcpStatus()).not.toMatch(/^refused/)
  })

  it("takes no tools at all as on (nothing was refused)", async () => {
    expect(await registerWebMcp(context(), [], new AbortController().signal)).toBe("on")
  })
})

describe("the lab's registration (agent.ts)", () => {
  const taken = new Map<string, WebMcpTool>()
  let lab: typeof import("../src/agent").lab
  let agentTools: typeof import("../src/agent").AGENT_TOOLS
  beforeAll(async () => {
    const g = globalThis as unknown as { window?: unknown; document?: Record<string, unknown> }
    g.window ??= globalThis
    g.document ??= {}
    g.document.modelContext = { registerTool: async (t: WebMcpTool) => void taken.set(t.name, t) } satisfies ModelContext
    const m = await import("../src/agent")
    lab = m.lab
    agentTools = m.AGENT_TOOLS
    await vi.waitFor(() => expect(m.lab.snapshot().webmcp).toBe("on"))
  })

  it("registers ui-sdk's three tools (every one ui-sdk has) and every lab_* tool through the one helper", () => {
    expect(agentTools.map((t) => t.name).sort()).toEqual(["act", "query", "snapshot"])
    for (const name of ["act", "query", "snapshot", "lab_snapshot", "lab_apply_look"]) expect(taken.has(name)).toBe(true)
    expect([...taken.keys()].filter((n) => !n.startsWith("lab_")).sort()).toEqual(["act", "query", "snapshot"])
  })

  it("annotates ui-sdk's tools as ui-sdk does, and the lab's by readOnly", () => {
    expect(taken.get("snapshot")!.annotations).toEqual({ readOnlyHint: true, untrustedContentHint: true, consequentialHint: false })
    expect(taken.get("act")!.annotations).toEqual({ readOnlyHint: false, untrustedContentHint: true, consequentialHint: true })
    expect(taken.get("lab_snapshot")!.annotations).toEqual({ readOnlyHint: true })
    expect(taken.get("lab_apply_look")!.annotations).toEqual({ readOnlyHint: false })
  })

  it("keeps every tool's record small: agent-browser refuses its whole catalog past 256 KiB for one", () => {
    // agent-browser 0.45 ("webmcp_output_too_large: WebMCP tool record is
    // 276453 bytes; maximum is 262144 bytes") listed and invoked nothing
    // while lab_generate_look nested the scene schema. 32 KiB leaves room;
    // a schema that big belongs in its own tool (lab_wallpaper_schema).
    const sizes = [...taken.values()].map((t) => [t.name, JSON.stringify({ name: t.name, description: t.description, inputSchema: t.inputSchema, annotations: t.annotations }).length] as const)
    expect(sizes.filter(([, n]) => n > 32 * 1024)).toEqual([])
  })

  it("reports the status in lab.snapshot(), and lab_snapshot carries it", async () => {
    expect(lab.snapshot().webmcp).toBe("on")
    expect(((await taken.get("lab_snapshot")!.execute({})) as { webmcp: string }).webmcp).toBe("on")
  })
})
