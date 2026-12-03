// Chrome origin trials the published lab (www.scoot.sh/lab/) opts into, and
// the code that ships and checks their tokens. One trial today: WebMCP,
// which puts `document.modelContext` in a visitor's Chrome so the browser's
// agent can call the lab's tools (src/webmcp.ts).
//
// vite.config.ts writes a `<meta http-equiv="origin-trial">` into
// index.html for each trial with a token; scripts/check-bundle.mjs decodes
// every such tag in the built page and fails the bundle unless each is a
// well-formed token for its trial's feature and origin whose expiry is the
// one recorded here (warning, not failing, once it is near or past: an
// expired token is harmless and the gate must not break the site on a date).
//
// Adding or renewing a token (a human step: tokens are minted for a Google
// account at https://developer.chrome.com/origintrials/#/view_trial/4163014905550602241):
// register the origin below, paste the token into `token`, set `expires`
// to the date the console shows (check-bundle says if it is wrong), and
// build. lab/README.md has the steps.
//
// A token is base64 of: a version byte (2 or 3), a 64-byte Ed25519
// signature, a 4-byte big-endian payload length, then the JSON payload
// { origin, feature, expiry (Unix seconds), isSubdomain?, isThirdParty?,
// usage? } (Chromium third_party/blink/common/origin_trials/trial_token.cc).
// The signature is Chrome's to check; this checks the rest.

/**
 * @typedef {{ feature: string, origin: string, token: string | null, expires: string | null, trialEnds: string }} OriginTrial
 * `origin`: the origin the token is registered for. `expires`: the token's
 * expiry, YYYY-MM-DD (UTC). `trialEnds`: when the trial itself ends
 * (chromestatus), past which no token renews it.
 */

/** @type {OriginTrial[]} */
export const ORIGIN_TRIALS = [
  // Chrome 149-162 (chromestatus.com/feature/5117755740913664; trial id
  // 4163014905550602241); the lab reports "on" from 150 (src/webmcp.ts).
  // No token yet: see the header.
  { feature: "WebMCP", origin: "https://www.scoot.sh", token: null, expires: null, trialEnds: "2027-03-30" },
]

/** Days before a token's expiry that check-bundle starts warning. */
export const RENEW_DAYS = 30

const DAY_MS = 86_400_000

/**
 * The payload of an origin-trial token. Throws an Error naming what is
 * wrong with a malformed one.
 * @param {string} token
 * @returns {{ version: number, origin: string, feature: string, expiry: Date, isSubdomain: boolean, isThirdParty: boolean }}
 */
export function decodeTrialToken(token) {
  if (typeof token !== "string" || !/^[A-Za-z0-9+/]+={0,2}$/.test(token)) throw new Error("not base64")
  if (token.length > 6144) throw new Error("longer than Chrome's 6 KiB limit")
  const bytes = Buffer.from(token, "base64")
  if (bytes.length < 69) throw new Error(`${bytes.length} bytes, shorter than a token's 69-byte header`)
  const version = bytes[0]
  if (version !== 2 && version !== 3) throw new Error(`version ${version}, not 2 or 3`)
  const length = bytes.readUInt32BE(65)
  if (length !== bytes.length - 69) throw new Error(`payload length ${length}, but ${bytes.length - 69} bytes follow`)
  let payload
  try {
    payload = JSON.parse(bytes.subarray(69).toString("utf8"))
  } catch {
    throw new Error("payload is not JSON")
  }
  if (!payload || typeof payload !== "object") throw new Error("payload is not an object")
  const { origin, feature, expiry } = payload
  if (typeof origin !== "string" || !origin) throw new Error("payload has no origin")
  if (typeof feature !== "string" || !feature) throw new Error("payload has no feature")
  if (!Number.isSafeInteger(expiry) || expiry <= 0) throw new Error("payload has no positive integer expiry")
  return { version, origin, feature, expiry: new Date(expiry * 1000), isSubdomain: payload.isSubdomain === true, isThirdParty: version === 3 && payload.isThirdParty === true }
}

/** `https://www.scoot.sh:443` and `https://www.scoot.sh` are one origin; null when it does not parse. */
function normalOrigin(origin) {
  try {
    return new URL(origin).origin
  } catch {
    return null
  }
}

/** YYYY-MM-DD, UTC. */
const day = (date) => date.toISOString().slice(0, 10)

/**
 * The `<meta http-equiv="origin-trial">` tags for every trial with a token,
 * as Vite's transformIndexHtml takes them.
 * @param {OriginTrial[]} trials
 */
export function trialMetaTags(trials = ORIGIN_TRIALS) {
  return trials.filter((t) => t.token).map((t) => ({ tag: "meta", attrs: { "http-equiv": "origin-trial", content: t.token }, injectTo: "head-prepend" }))
}

/** Every origin-trial token in a page's `<meta http-equiv="origin-trial" content="…">` tags, in order. */
export function trialTokensIn(html) {
  const tokens = []
  for (const tag of html.match(/<meta\b[^>]*>/gi) ?? []) {
    if (!/\bhttp-equiv\s*=\s*["']?origin-trial["']?/i.test(tag)) continue
    const content = tag.match(/\bcontent\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+))/i)
    tokens.push(content ? (content[1] ?? content[2] ?? content[3] ?? "") : "")
  }
  return tokens
}

/**
 * Check a built page's origin-trial tags against `trials`: every token in
 * the page belongs to a trial and every trial's token is in the page; each
 * decodes, for its trial's feature and origin, with the recorded expiry.
 * Failures are reasons to refuse the bundle; warnings (a token near or past
 * its expiry, a trial past its end) are for a person to act on.
 * @param {string} html
 * @param {OriginTrial[]} trials
 * @param {Date} now
 * @returns {{ failures: string[], warnings: string[] }}
 */
export function checkOriginTrials(html, trials = ORIGIN_TRIALS, now = new Date()) {
  const failures = []
  const warnings = []
  const inPage = trialTokensIn(html)
  for (const token of inPage) {
    if (!trials.some((t) => t.token === token)) failures.push(`index.html: an origin-trial token no trial in origin-trial.mjs records (${token.slice(0, 16)}…)`)
  }
  for (const trial of trials) {
    if (now.getTime() > Date.parse(trial.trialEnds)) warnings.push(`${trial.feature}: the origin trial ended ${trial.trialEnds}; drop it from origin-trial.mjs (or move to the shipped API)`)
    if (!trial.token) continue
    const name = `${trial.feature} origin-trial token`
    if (!inPage.includes(trial.token)) failures.push(`index.html: the ${name} is not in the page (vite.config.ts writes it)`)
    let t
    try {
      t = decodeTrialToken(trial.token)
    } catch (e) {
      failures.push(`origin-trial.mjs: the ${name} is malformed: ${e.message}`)
      continue
    }
    if (t.feature !== trial.feature) failures.push(`origin-trial.mjs: the ${name} is for feature ${t.feature}`)
    if (normalOrigin(t.origin) !== normalOrigin(trial.origin)) failures.push(`origin-trial.mjs: the ${name} is for ${t.origin}, not ${trial.origin}`)
    if (trial.expires !== day(t.expiry)) failures.push(`origin-trial.mjs: the ${name} expires ${day(t.expiry)}; set expires: "${day(t.expiry)}" (it says ${trial.expires})`)
    const left = Math.floor((t.expiry.getTime() - now.getTime()) / DAY_MS)
    if (t.expiry.getTime() <= now.getTime()) warnings.push(`the ${name} expired ${day(t.expiry)}: renew it (lab/README.md, WebMCP)`)
    else if (left < RENEW_DAYS) warnings.push(`the ${name} expires ${day(t.expiry)}, in ${left} day${left === 1 ? "" : "s"}: renew it (lab/README.md, WebMCP)`)
  }
  return { failures, warnings }
}
