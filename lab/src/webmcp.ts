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
// with WebMCP on: the origin trial (Chrome 149-162; the lab reports "on"
// from 150), or a flag locally.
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
 * "pending" until every registration settles (at most REGISTER_TIMEOUT_MS);
 * then "on" (the browser took every tool), "absent" (no
 * `document.modelContext`), or "refused: <reason>" (at least one
 * registration rejected: the first error, clipped to REASON_MAX, and how
 * many; or "refused: timeout ..." when the browser did not answer in time).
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

/** How long the browser has to answer every registration before the status reads "refused: timeout". */
export const REGISTER_TIMEOUT_MS = 10_000

/** The longest one refusal's reason gets, in the status and the warning: the status rides in every lab_snapshot, and the error text is the browser's (or a page's). */
export const REASON_MAX = 200

const clip = (text: string) => (text.length > REASON_MAX ? `${text.slice(0, REASON_MAX - 1)}…` : text)

/**
 * Register every tool with `context` (pass `document.modelContext`), each
 * unregistered when `signal` aborts, and settle the status. Resolves with
 * it once every registration has settled, or after `timeoutMs` with
 * "refused: timeout" (a registration that settles later still updates the
 * status, without a second warning); never rejects or throws, so a browser
 * that refuses cannot break the page. Warns once when the status is not
 * "on". A rejection caused by `signal` aborting is not a refusal.
 */
export async function registerWebMcp(
  context: ModelContext | null | undefined,
  tools: readonly WebMcpTool[],
  signal: AbortSignal,
  secure = true,
  timeoutMs = REGISTER_TIMEOUT_MS,
): Promise<WebMcpStatus> {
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
  const settled = Promise.allSettled(tools.map(attempt))
  // The final status once every registration has answered.
  const settle = (results: PromiseSettledResult<void>[]) => {
    const refused: string[] = []
    results.forEach((r, i) => {
      if (r.status === "rejected" && !isAbort(r.reason, signal)) refused.push(clip(`${tools[i]!.name}: ${describeError(r.reason)}`))
    })
    status = refused.length ? `refused: ${refused[0]}${refused.length > 1 ? ` (and ${refused.length - 1} more of ${tools.length})` : ""}` : "on"
    return refused
  }
  let timer: ReturnType<typeof setTimeout> | undefined
  const timeout = new Promise<"timeout">((resolve) => (timer = setTimeout(() => resolve("timeout"), timeoutMs)))
  const first = await Promise.race([settled, timeout])
  clearTimeout(timer)
  if (signal.aborted) return status
  if (first === "timeout") {
    status = `refused: timeout (the browser did not answer every registration in ${Math.round(timeoutMs / 1000)} s)`
    console.warn(`lab: WebMCP ${status}; the lab's tools may be missing.`)
    void settled.then((results) => {
      if (!signal.aborted) settle(results)
    })
    return status
  }
  const refused = settle(first)
  if (refused.length) console.warn(`lab: WebMCP refused ${refused.length} of ${tools.length} tools: ${refused.join("; ")}`)
  return status
}
