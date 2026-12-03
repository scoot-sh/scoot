// WebMCP: the one path every lab tool takes to the browser's agent.
//
// The API, as Chromium 158 ships it and the WebMCP draft
// (webmachinelearning.github.io/webmcp) defines it:
// `document.modelContext.registerTool(tool, { signal })`, where `tool` is
// `{ name, description, inputSchema, annotations, execute }`, `execute`
// takes `(input, { signal })`, and the call returns a promise that rejects
// on a refusal (a duplicate or invalid name, the `tools` permissions policy,
// a document that is not fully active). Aborting `signal` unregisters the
// tool. `document.modelContext` exists only in a secure context in a browser
// with WebMCP on: the origin trial (Chrome 149-162), or a flag locally.
// Chrome 149 had only `navigator.modelContext`, which reads as absent here;
// Chrome 150 added `document.modelContext`, and until 151 its registerTool
// returned nothing, which reads as taken.
//
// The status is the lab's answer to "did the browser take the tools?", in
// lab.snapshot().webmcp and in one console warning when the answer is no.

/** What the browser's agent is handed: the WebMCP `ModelContextTool` dictionary, the fields the lab sets. */
export interface WebMcpTool {
  name: string
  description: string
  inputSchema: object
  annotations: { readOnlyHint?: boolean; untrustedContentHint?: boolean; consequentialHint?: boolean }
  execute: (input: Record<string, unknown>, options?: { signal?: AbortSignal }) => unknown
}

/** `document.modelContext`, the member the lab calls. */
export interface ModelContext {
  registerTool: (tool: WebMcpTool, options?: { signal?: AbortSignal }) => Promise<void> | void
}

/**
 * "pending" until every registration settles; then "on" (the browser took
 * every tool), "absent" (no `document.modelContext`), or "refused: <reason>"
 * (at least one registration rejected: the first error and how many).
 */
export type WebMcpStatus = "pending" | "on" | "absent" | `refused: ${string}`

let status: WebMcpStatus = "pending"

/** The current WebMCP status, for lab.snapshot(). */
export function webmcpStatus(): WebMcpStatus {
  return status
}

/** Why `document.modelContext` is missing, for the one warning. */
function absentReason(secure: boolean): string {
  return secure
    ? "this browser has no document.modelContext (WebMCP needs Chrome with the WebMCP origin trial, on www.scoot.sh, or chrome://flags/#enable-webmcp-testing)"
    : "this page is not a secure context (WebMCP needs https or localhost)"
}

function describeError(e: unknown): string {
  if (e && typeof e === "object" && "name" in e && "message" in e) return `${String(e.name)}: ${String(e.message)}`
  return String(e)
}

const isAbort = (e: unknown, signal: AbortSignal) => signal.aborted && (e === signal.reason || (e as { name?: unknown } | null)?.name === "AbortError")

/**
 * Register every tool with `context` (pass `document.modelContext`), each
 * unregistered when `signal` aborts, and settle the status. Resolves with
 * it once every registration has settled; never rejects or throws, so a
 * browser that refuses cannot break the page. Warns once when the status
 * is not "on". A rejection caused by `signal` aborting is not a refusal.
 */
export async function registerWebMcp(context: ModelContext | null | undefined, tools: readonly WebMcpTool[], signal: AbortSignal, secure = true): Promise<WebMcpStatus> {
  if (!context || typeof context.registerTool !== "function") {
    status = "absent"
    console.warn(`lab: WebMCP is off: ${absentReason(secure)}. The lab's tools are not registered; window.lab still works.`)
    return status
  }
  status = "pending"
  // Called now, in order; a registerTool that throws, or returns no
  // promise, settles like one that rejects or resolves.
  const attempt = (tool: WebMcpTool): Promise<void> => {
    try {
      return Promise.resolve(context.registerTool(tool, { signal }))
    } catch (e) {
      return Promise.reject(e)
    }
  }
  const results = await Promise.allSettled(tools.map(attempt))
  if (signal.aborted) return status
  const refused: string[] = []
  results.forEach((r, i) => {
    if (r.status === "rejected" && !isAbort(r.reason, signal)) refused.push(`${tools[i]!.name}: ${describeError(r.reason)}`)
  })
  status = refused.length ? `refused: ${refused[0]}${refused.length > 1 ? ` (and ${refused.length - 1} more of ${tools.length})` : ""}` : "on"
  if (refused.length) console.warn(`lab: WebMCP refused ${refused.length} of ${tools.length} tools: ${refused.join("; ")}`)
  return status
}
