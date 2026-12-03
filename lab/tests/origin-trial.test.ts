// origin-trial.mjs: the published page's origin-trial tokens. The tokens here
// are format fixtures (a zero signature, which Chrome would refuse); what
// matters is that the page carries exactly the recorded tokens and each says
// what origin-trial.mjs says about it.
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { describe, expect, it } from "vitest"
import { checkBundle } from "../scripts/check-bundle.mjs"
import { checkOriginTrials, decodeTrialToken, ORIGIN_TRIALS, RENEW_DAYS, trialMetaTags, trialTokensIn, type OriginTrial } from "../origin-trial.mjs"

/** A token in Chromium's layout: version, 64-byte signature, big-endian payload length, JSON payload. */
function token(payload: unknown, { version = 3, lengthDelta = 0 } = {}): string {
  const body = Buffer.from(typeof payload === "string" ? payload : JSON.stringify(payload))
  const head = Buffer.alloc(69)
  head[0] = version
  head.writeUInt32BE(body.length + lengthDelta, 65)
  return Buffer.concat([head, body]).toString("base64")
}

const EXPIRY = Date.UTC(2027, 2, 1, 12) / 1000
const GOOD = token({ origin: "https://www.scoot.sh:443", feature: "WebMCP", expiry: EXPIRY })
const trial = (over: Partial<OriginTrial> = {}): OriginTrial => ({ feature: "WebMCP", origin: "https://www.scoot.sh", token: GOOD, expires: "2027-03-01", trialEnds: "2027-03-30", ...over })
const page = (...tokens: string[]) => `<!doctype html><html><head>${tokens.map((t) => `<meta http-equiv="origin-trial" content="${t}">`).join("")}<meta charset="UTF-8" /></head></html>`
const NOW = new Date(Date.UTC(2026, 11, 3))

describe("decodeTrialToken", () => {
  it("reads a token's payload", () => {
    expect(decodeTrialToken(GOOD)).toEqual({ version: 3, origin: "https://www.scoot.sh:443", feature: "WebMCP", expiry: new Date(EXPIRY * 1000), isSubdomain: false, isThirdParty: false })
    expect(decodeTrialToken(token({ origin: "https://scoot.sh", feature: "WebMCP", expiry: EXPIRY, isSubdomain: true, isThirdParty: true }))).toMatchObject({ isSubdomain: true, isThirdParty: true })
    // isThirdParty is a version-3 field.
    expect(decodeTrialToken(token({ origin: "https://scoot.sh", feature: "WebMCP", expiry: EXPIRY, isThirdParty: true }, { version: 2 })).isThirdParty).toBe(false)
  })

  it.each([
    ["not base64", "not base64!"],
    ["header", Buffer.alloc(10).toString("base64")],
    ["version 1", token({ origin: "https://a.b", feature: "F", expiry: 1 }, { version: 1 })],
    ["payload length", token({ origin: "https://a.b", feature: "F", expiry: 1 }, { lengthDelta: 1 })],
    ["not JSON", token("{nope")],
    ["not an object", token("42")],
    ["no origin", token({ feature: "F", expiry: 1 })],
    ["no feature", token({ origin: "https://a.b", expiry: 1 })],
    ["expiry", token({ origin: "https://a.b", feature: "F", expiry: -5 })],
    ["expiry", token({ origin: "https://a.b", feature: "F", expiry: 1.5 })],
    ["6 KiB", "A".repeat(6148)],
  ])("refuses a malformed token (%s)", (reason, t) => {
    expect(() => decodeTrialToken(t)).toThrow(new RegExp(reason.split(" ")[0]!, "i"))
  })
})

describe("trialMetaTags and trialTokensIn", () => {
  it("writes a tag per trial with a token, and reads it back in any attribute order or quoting", () => {
    expect(trialMetaTags([trial(), trial({ feature: "Other", token: null })])).toEqual([{ tag: "meta", attrs: { "http-equiv": "origin-trial", content: GOOD }, injectTo: "head-prepend" }])
    expect(trialTokensIn(page(GOOD))).toEqual([GOOD])
    expect(trialTokensIn(`<META content='${GOOD}' HTTP-EQUIV=origin-trial>`)).toEqual([GOOD])
    expect(trialTokensIn(`<meta content=${GOOD} http-equiv="origin-trial"/>`)).toEqual([GOOD])
    expect(trialTokensIn('<meta name="viewport" content="width=device-width">')).toEqual([])
  })

  it("the shipped trials have no token yet, so the published page writes none", () => {
    // A token lands with its expiry (origin-trial.mjs's header): this pins
    // the record to the WebMCP trial and its end.
    expect(ORIGIN_TRIALS.map((t) => [t.feature, t.origin, t.trialEnds])).toEqual([["WebMCP", "https://www.scoot.sh", "2027-03-30"]])
    for (const t of ORIGIN_TRIALS) if (t.token) expect(t.expires, `${t.feature}: a token needs its expiry`).toMatch(/^\d{4}-\d\d-\d\d$/)
  })
})

describe("checkOriginTrials", () => {
  it("passes a page with exactly the recorded token, and a page with none when none is recorded", () => {
    expect(checkOriginTrials(page(GOOD), [trial()], NOW)).toEqual({ failures: [], warnings: [] })
    expect(checkOriginTrials(page(), [trial({ token: null, expires: null })], NOW)).toEqual({ failures: [], warnings: [] })
  })

  it("fails a token nobody records, and a recorded token missing from the page", () => {
    expect(checkOriginTrials(page(GOOD), [], NOW).failures).toEqual([expect.stringContaining("no trial in origin-trial.mjs records")])
    expect(checkOriginTrials(page(), [trial()], NOW).failures).toEqual([expect.stringContaining("is not in the page")])
  })

  it("fails a token for another feature or origin, or with another expiry than recorded", () => {
    const other = token({ origin: "https://scoot.sh", feature: "WebGPU", expiry: EXPIRY })
    const f = checkOriginTrials(page(other), [trial({ token: other })], NOW).failures
    expect(f).toEqual([expect.stringContaining("for feature WebGPU"), expect.stringContaining("for https://scoot.sh, not https://www.scoot.sh")])
    expect(checkOriginTrials(page(GOOD), [trial({ expires: "2027-04-01" })], NOW).failures).toEqual([expect.stringContaining('set expires: "2027-03-01"')])
    expect(checkOriginTrials(page(GOOD), [trial({ expires: null })], NOW).failures).toEqual([expect.stringContaining('set expires: "2027-03-01"')])
  })

  it("fails a malformed recorded token", () => {
    expect(checkOriginTrials(page("abc"), [trial({ token: "abc" })], NOW).failures).toEqual([expect.stringContaining("is malformed")])
  })

  it(`warns, without failing, within ${RENEW_DAYS} days of the expiry, past it, and past the trial's end`, () => {
    const soon = new Date(EXPIRY * 1000 - 10 * 86_400_000)
    expect(checkOriginTrials(page(GOOD), [trial()], soon)).toEqual({ failures: [], warnings: [expect.stringContaining("in 10 days: renew it")] })
    const after = new Date(Date.UTC(2027, 2, 15))
    expect(checkOriginTrials(page(GOOD), [trial()], after)).toEqual({ failures: [], warnings: [expect.stringContaining("expired 2027-03-01")] })
    const ended = new Date(Date.UTC(2027, 3, 1))
    expect(checkOriginTrials(page(), [trial({ token: null, expires: null })], ended).warnings).toEqual([expect.stringContaining("trial ended 2027-03-30")])
  })
})

describe("check-bundle carries the origin-trial check", () => {
  it("fails a built page with an unrecorded token, and reports a renewal as a warning", () => {
    const root = mkdtempSync(join(tmpdir(), "lab-trial-"))
    try {
      mkdirSync(join(root, "dist"))
      writeFileSync(join(root, "dist", "index.html"), page(GOOD))
      expect(checkBundle(join(root, "dist"), new Set(), { trials: [], now: NOW })).toEqual([expect.stringContaining("no trial in origin-trial.mjs records")])
      const warnings: string[] = []
      expect(checkBundle(join(root, "dist"), new Set(), { trials: [trial()], now: new Date(EXPIRY * 1000 - 86_400_000), warnings })).toEqual([])
      expect(warnings).toEqual([expect.stringContaining("in 1 day:")])
    } finally {
      rmSync(root, { recursive: true, force: true })
    }
  })
})
