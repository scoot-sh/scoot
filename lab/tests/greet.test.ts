// The greeter mock (src/greet.ts, src/tokens/greet.ts): what each state
// shows, the naming rule, the lockout text, the option checks the agent
// bridge relies on, and the greeter's sizes and colors.
import { describe, expect, it } from "vitest"
import {
  applyGreetOptions,
  boundName,
  boundText,
  CONFIRM_TEXT,
  defaultGreet,
  DEFAULT_GREET_VARIANT,
  describeGreeter,
  GREET_SAMPLE,
  GREET_STATES,
  GREET_VARIANTS,
  greetOptionsOf,
  greetView,
  initialsOf,
  lockoutText,
  lockoutTextMs,
  lockoutWakeMs,
  MAX_DOTS,
  MAX_MESSAGES,
  MESSAGE_MAX_BYTES,
  NAME_MAX_BYTES,
  POWER_LABEL,
  userRows,
  type GreetState,
} from "../src/greet"
import { clockPx, editorialSide, editorialX, greetColors, GREET, SCRIM, userColor } from "../src/tokens/greet"
import { contrastRatio } from "../src/tokens/color"
import { presetByName } from "../src/tokens/presets"
import { resolveLook } from "../src/tokens/resolve"

const at = (patch: Partial<GreetState>): GreetState => ({ ...defaultGreet(), ...patch })

describe("greeter defaults", () => {
  it("opens on the editorial direction with a typed name: nothing is enumerated", () => {
    const s = defaultGreet()
    expect(s.variant).toBe("editorial")
    expect(DEFAULT_GREET_VARIANT).toBe(GREET_VARIANTS[0])
    expect(s.users).toBe("typed")
    const v = greetView(s)
    expect(v.list).toBeNull()
    expect(v.user).toBeNull()
    expect(v.fields.map((f) => [f.id, f.label, f.mode])).toEqual([
      ["user", "Username", "active"],
      ["secret", "Password", "rest"],
    ])
  })
})

describe("what each state shows", () => {
  it("covers every state with the brief's strings, for a typed name and a listed user", () => {
    for (const users of ["typed", "list"] as const)
      for (const step of GREET_STATES) {
        const v = greetView(at({ users, step }))
        expect(v.fields.length, `${users}/${step}`).toBeGreaterThan(0)
        // Never "error", "invalid" or an exclamation mark in what the screen says (brief §4).
        for (const m of v.messages) expect(m.text, `${users}/${step}`).not.toMatch(/\berror\b|invalid|!/i)
      }
    expect(greetView(at({ step: "error", users: "list" })).messages).toEqual([{ tone: "error", text: "That password didn't work. Try again." }])
    expect(greetView(at({ step: "error" })).messages[0]!.text).toBe("That username and password didn't match. Try again.")
    expect(greetView(at({ step: "authenticating" })).messages[0]).toEqual({ tone: "busy", text: "Signing in…" })
    const otp = greetView(at({ step: "otp" }))
    expect(otp.done).toEqual([{ label: "Password" }])
    expect(otp.fields.at(-1)).toMatchObject({ id: "otp", label: "Verification code", kind: "visible", mode: "active" })
    const exp = greetView(at({ step: "expired", users: "list" }))
    expect(exp.fields.map((f) => f.label)).toEqual(["New password", "Retype new password"])
    expect(exp.fields.map((f) => f.mode)).toEqual(["off", "active"])
  })

  it("zeroes the entry on a failure, shakes once and rings it urgent", () => {
    const v = greetView(at({ step: "error", users: "list" }))
    const f = v.fields.find((x) => x.id === "secret")!
    expect(f.dots).toBe(0)
    expect(f.mode).toBe("error")
    expect(f.trail).toBe("alert")
    expect(v.shake).toBe(true)
    expect(greetView(at({ step: "typing" })).shake).toBe(false)
  })

  it("holds input while signing in: a dim ring, the spinner, no session popup", () => {
    const v = greetView(at({ step: "authenticating", users: "list", sessionOpen: true }))
    const f = v.fields.find((x) => x.id === "secret")!
    expect(f.mode).toBe("busy")
    expect(f.trail).toBe("spinner")
    expect(v.sessionOpen).toBe(false)
  })

  it("locks the field out and says when to try again; at 0 s the lockout is over", () => {
    const v = greetView(at({ step: "lockout", lockoutSeconds: 42 }))
    expect(v.fields.find((x) => x.id === "secret")!.mode).toBe("off")
    expect(v.messages[0]!.text).toBe("Too many attempts. Try again in 42 seconds.")
    const over = greetView(at({ step: "lockout", lockoutSeconds: 0 }))
    expect(over.messages).toEqual([])
    expect(over.fields.find((x) => x.id === "secret")!.mode).toBe("active")
    for (const users of ["typed", "list"] as const) for (const n of [0, 1, 59, 60, 61, 600, 86400]) {
      const text = greetView(at({ step: "lockout", users, lockoutSeconds: n })).messages.map((m) => m.text).join(" ")
      expect(text, `${users}/${n}`).not.toMatch(/\b0 seconds|locked|account/i)
    }
  })

  it("shows Caps Lock only while a secret field is live, as the glyph and a line, never as urgent", () => {
    const typing = greetView(at({ step: "typing", caps: true }))
    expect(typing.messages[0]).toEqual({ tone: "caps", text: "Caps Lock is on" })
    expect(typing.fields.find((f) => f.id === "secret")!.trail).toBe("caps")
    // Typed idle: the focus is on the username, so no Caps hint yet.
    expect(greetView(at({ step: "idle", caps: true })).messages).toEqual([])
    // Listed idle: the preselected user's field is the focus.
    expect(greetView(at({ step: "idle", users: "list", caps: true })).messages[0]!.tone).toBe("caps")
    // Busy, locked out or past the password (OTP is visible): none.
    for (const step of ["authenticating", "lockout", "otp"] as const) expect(greetView(at({ step, caps: true })).messages.some((m) => m.tone === "caps"), step).toBe(false)
    // A failure keeps its "!" in the slot, and the Caps line still shows.
    const err = greetView(at({ step: "error", users: "list", caps: true }))
    expect(err.fields.find((f) => f.id === "secret")!.trail).toBe("alert")
    expect(err.messages.map((m) => m.tone)).toEqual(["caps", "error"])
  })

  it("never draws more than MAX_DOTS, so the row stops measuring the secret", () => {
    for (const step of GREET_STATES) for (const f of greetView(at({ step })).fields) expect(f.dots).toBeLessThanOrEqual(MAX_DOTS)
  })

  it("shows the session chip only with more than one session, and the layout chip only with more than one group", () => {
    const v = greetView(defaultGreet())
    expect(v.sessionChip).toBe(GREET_SAMPLE.sessions.length > 1)
    expect(v.layout).toEqual(GREET_SAMPLE.layouts.length > 1 ? GREET_SAMPLE.layouts[0] : null)
    expect(v.layout?.name).toBe("English (US)")
  })

  it("says Restart, not Reboot, and confirms only Restart and Shut down", () => {
    expect(POWER_LABEL).toEqual({ suspend: "Suspend", restart: "Restart", poweroff: "Shut down" })
    expect(CONFIRM_TEXT).toEqual({ restart: "Restart now?", poweroff: "Shut down now?" })
    const s = defaultGreet()
    expect(applyGreetOptions(s, { confirm: "suspend" }).ok).toBe(false)
    expect(applyGreetOptions(s, { confirm: "reboot" }).ok).toBe(false)
    expect(applyGreetOptions(s, { confirm: "restart" })).toEqual({ ok: true })
    expect(greetView(s).confirm).toBe("restart")
  })
})

describe("users", () => {
  it("names a user by full name, the login name where it is empty, and under it where two share it", () => {
    const rows = userRows(GREET_SAMPLE.users, 0)
    expect(rows.map((r) => [r.title, r.sub])).toEqual([
      ["Alex Rivera", null],
      ["Sam Okafor", "sam"],
      ["Sam Okafor", "sokafor"],
      ["build", null],
    ])
    expect(rows.map((r) => r.chosen)).toEqual([true, false, false, false])
  })

  it("takes initials by grapheme, not code point", () => {
    // A decomposed É (E + combining acute), a flag, a family ZWJ sequence.
    expect(initialsOf({ name: "x", full: "E\u0301mile Zola" })).toBe("E\u0301Z")
    expect(initialsOf({ name: "x", full: "🇳🇴 Nord" })).toBe("🇳🇴N")
    expect(initialsOf({ name: "x", full: "👩‍👩‍👧 Family" })).toBe("👩‍👩‍👧F")
    expect(initialsOf({ name: "x", full: "\u202eabc" })).toBe("A")
  })

  it("takes initials from the full name, two for First Last, never empty", () => {
    expect(initialsOf({ name: "alex", full: "Alex Rivera" })).toBe("AR")
    expect(initialsOf({ name: "x", full: "Ada Augusta King Lovelace" })).toBe("AL")
    expect(initialsOf({ name: "build", full: "" })).toBe("B")
    expect(initialsOf({ name: "ø", full: "  " })).toBe("Ø")
    expect(initialsOf({ name: "", full: "" })).toBe("?")
    expect(initialsOf({ name: "z", full: "émile zola" })).toBe("ÉZ")
  })

  it("gives each user one color, readable and stable, like an app", () => {
    for (const look of ["afterglow", "linen"]) {
      const p = resolveLook(presetByName(look)!.look).palette
      for (const u of GREET_SAMPLE.users) {
        const c = userColor(u.name, p)
        expect(contrastRatio(c.ink, c.fill), `${look}/${u.name}`).toBeGreaterThanOrEqual(4.5)
        expect(userColor(u.name, p)).toEqual(c)
      }
      expect(userColor("", p).fill).toBe(p.accent)
    }
  })
})

describe("lockout text and its wakes", () => {
  it("counts seconds under a minute and minutes, rounded up, after; nothing once over", () => {
    expect(lockoutText(1)).toBe("Too many attempts. Try again in 1 second.")
    expect(lockoutText(0.2)).toBe("Too many attempts. Try again in 1 second.")
    expect(lockoutText(59)).toBe("Too many attempts. Try again in 59 seconds.")
    expect(lockoutText(60)).toBe("Too many attempts. Try again in 1 minute.")
    expect(lockoutText(61)).toBe("Too many attempts. Try again in 2 minutes.")
    expect(lockoutText(600)).toBe("Too many attempts. Try again in 10 minutes.")
    for (const n of [0, -5, Number.NaN, Number.NEGATIVE_INFINITY, Number.POSITIVE_INFINITY]) expect(lockoutText(n), String(n)).toBeNull()
  })

  it("wakes once a second with a minute or less left, else at whole minutes from the lockout's end, and the text changes exactly there", () => {
    expect(lockoutWakeMs(600_000)).toBe(60_000)
    expect(lockoutWakeMs(90_500)).toBe(30_500)
    expect(lockoutWakeMs(60_000)).toBe(1000)
    expect(lockoutWakeMs(42_300)).toBe(300)
    expect(lockoutWakeMs(1)).toBe(1)
    for (const n of [0, -1, Number.NaN]) expect(lockoutWakeMs(n)).toBeNull()
    // Walk a 10-minute lockout from wake to wake: the text holds until each wake and changes at it.
    let ms = 600_000 - 1234
    let wakes = 0
    while (ms > 0) {
      const w = lockoutWakeMs(ms)!
      expect(w).toBeGreaterThan(0)
      expect(lockoutTextMs(ms - w + 1), `at ${ms}`).toBe(lockoutTextMs(ms))
      expect(lockoutTextMs(ms - w), `at ${ms}`).not.toBe(lockoutTextMs(ms))
      ms -= w
      wakes++
    }
    // 9 minute wakes above the last minute, then 60 second wakes.
    expect(wakes).toBe(9 + 60)
  })
})

describe("untrusted text", () => {
  it("strips control and bidi characters and cuts to the byte bound at a character boundary", () => {
    expect(boundText("a\u0000b\u001b[31mc\u007f\u0085d\u202ee\u2066f\n\tg  h ", 512)).toBe("a b [31mc d e f g h")
    const long = "é".repeat(400)
    const cut = boundText(long, MESSAGE_MAX_BYTES)
    expect(new TextEncoder().encode(cut).length).toBeLessThanOrEqual(MESSAGE_MAX_BYTES)
    expect(cut.endsWith("…")).toBe(true)
    expect(cut).not.toMatch(/\uFFFD/)
    // A 4-byte character never splits.
    const emoji = boundText("😀".repeat(200), 13)
    expect(emoji).toBe("😀😀…")
    expect(boundText("exactly", 7)).toBe("exactly")
    expect(boundText("", 512)).toBe("")
    expect(boundText("abc", 0)).toBe("")
    expect(boundText("abcd", 3)).toBe("…")
    expect(boundText("abc", Number.NaN)).toBe("")
  })

  it("keeps the newest 4 PAM messages, each bounded, and the greeter's Caps line on top", () => {
    const pam = Array.from({ length: 9 }, (_, i) => `m${i}\u001b ${"x".repeat(600)}`)
    const v = greetView(at({ step: "info", pam, caps: true }))
    expect(v.messages[0]).toEqual({ tone: "caps", text: "Caps Lock is on" })
    const rest = v.messages.slice(1)
    expect(rest).toHaveLength(MAX_MESSAGES)
    expect(rest.map((m) => m.text.slice(0, 2))).toEqual(["m5", "m6", "m7", "m8"])
    for (const m of rest) {
      expect(new TextEncoder().encode(m.text).length).toBeLessThanOrEqual(MESSAGE_MAX_BYTES)
      expect(m.text).not.toMatch(/[\u0000-\u001f]/)
    }
  })

  it("bounds GECOS, login and session names", () => {
    const rows = userRows([{ name: "a\u0007b", full: "Eve\u202e" + "z".repeat(300) }], 0)
    expect(rows[0]!.name).toBe("a b")
    expect(new TextEncoder().encode(rows[0]!.title).length).toBeLessThanOrEqual(NAME_MAX_BYTES)
    expect(rows[0]!.title).not.toMatch(/\u202e/)
    expect(boundName("scoot\u0000 (Wayland)")).toBe("scoot (Wayland)")
    for (const s of greetView(defaultGreet()).sessions) expect(new TextEncoder().encode(s.name).length).toBeLessThanOrEqual(NAME_MAX_BYTES)
  })

  it("refuses a pam list that is not strings or too big", () => {
    for (const pam of [["ok", 1], "text", Array(17).fill("x"), ["y".repeat(4097)]]) {
      const s = defaultGreet()
      expect(applyGreetOptions(s, { pam }).ok, JSON.stringify(pam).slice(0, 40)).toBe(false)
      expect(s.pam).toBeNull()
    }
    const s = defaultGreet()
    expect(applyGreetOptions(s, { pam: ["a"] })).toEqual({ ok: true })
    expect(applyGreetOptions(s, { pam: null })).toEqual({ ok: true })
    expect(s.pam).toBeNull()
  })
})

describe("setGreeter's checks", () => {
  it("applies a whole valid call", () => {
    const s = defaultGreet()
    expect(applyGreetOptions(s, { variant: "card", state: "otp", users: "list", user: 2, caps: true, sessionOpen: true, session: 1, confirm: "poweroff", lockoutSeconds: 30, open: true })).toEqual({ ok: true })
    expect(s).toMatchObject({ variant: "card", step: "otp", users: "list", user: 2, caps: true, sessionOpen: true, session: 1, confirm: "poweroff", lockoutSeconds: 30 })
  })

  it("refuses a bad key and changes nothing, even when other keys were fine", () => {
    const bad: unknown[] = [
      null,
      [],
      "editorial",
      { variant: "spotlight" },
      { state: "done" },
      { users: "all" },
      { user: 9 },
      { user: 1.5 },
      { user: -1 },
      { session: 3 },
      { caps: "yes" },
      { open: 1 },
      { confirm: "halt" },
      { lockoutSeconds: 86401 },
      { lockoutSeconds: Number.NaN },
      { variant: "card", nope: true },
      { variant: "card", user: 99 },
      { __proto__: { variant: "card" }, toString: 1 },
    ]
    for (const opts of bad) {
      const s = defaultGreet()
      const r = applyGreetOptions(s, opts)
      expect(r.ok, JSON.stringify(opts)).toBe(false)
      expect(s, JSON.stringify(opts)).toEqual(defaultGreet())
    }
  })

  it("round-trips: the options read back apply unchanged", () => {
    const s = defaultGreet()
    applyGreetOptions(s, { variant: "column", state: "lockout", users: "list", user: 3, caps: true, session: 2, confirm: "restart", lockoutSeconds: 75, pam: ["hello"] })
    const opts = greetOptionsOf(s, true)
    expect(opts.state).toBe("lockout")
    expect("step" in opts).toBe(false)
    const t = defaultGreet()
    expect(applyGreetOptions(t, opts)).toEqual({ ok: true })
    expect(t).toEqual(s)
  })

  it("describes itself for an agent", () => {
    const d = describeGreeter()
    expect(d.variants.filter((v) => v.default).map((v) => v.name)).toEqual(["editorial"])
    expect(d.states).toEqual([...GREET_STATES])
    expect(d.confirms).toEqual(["restart", "poweroff"])
  })
})

describe("greeter sizes (ux-brief §1-2)", () => {
  it("sizes the clock from the output's height, on the step, clamped", () => {
    expect(clockPx(1080)).toBe(160)
    expect(clockPx(800)).toBe(120)
    expect(clockPx(1440)).toBe(200)
    expect(clockPx(2160)).toBe(200)
    expect(clockPx(600)).toBe(72)
    expect(clockPx(0)).toBe(72)
    for (const h of [480, 720, 768, 900, 1050, 1200, 1600]) expect(clockPx(h) % 8, String(h)).toBe(0)
  })

  it("puts the editorial column at 8 % of the width on the step, at most 240", () => {
    expect(editorialX(1920)).toBe(152)
    expect(editorialX(1280)).toBe(104)
    expect(editorialX(3440)).toBe(240)
    expect(editorialX(0)).toBe(0)
  })

  it("sets the text opposite the subject, and falls back to the hero for a centered, absent or narrow composition", () => {
    expect(editorialSide("right", 1920, 1080)).toBe("left")
    expect(editorialSide("left", 1920, 1080)).toBe("right")
    expect(editorialSide("center", 1920, 1080)).toBe("center")
    expect(editorialSide(undefined, 1920, 1080)).toBe("center")
    expect(editorialSide("right", 1080, 1920)).toBe("center")
    expect(editorialSide("right", 1200, 1000)).toBe("center")
    expect(editorialSide("right", 1920, 0)).toBe("center")
    expect(editorialSide("right", Number.NaN, 1080)).toBe("center")
  })

  it("keeps the brief's field, avatar, power and shake numbers", () => {
    expect(GREET.field.height).toEqual([48, 44])
    expect(GREET.field.width).toEqual([360, 320])
    expect(GREET.avatar).toMatchObject({ chosen: 64, list: 40 })
    expect(GREET.power).toMatchObject({ size: 40, edge: 24, gap: 12 })
    expect(GREET.shake).toEqual({ amp: 10, ms: 360, osc: 3 })
    expect(SCRIM.dark).toMatchObject({ text: 0.55, subject: 0.25 })
    expect(SCRIM.light).toMatchObject({ text: 0.3, subject: 0.1 })
  })
})

describe("greeter colors in the default looks", () => {
  for (const name of ["afterglow", "linen"]) {
    const r = resolveLook(presetByName(name)!.look)
    const c = greetColors(r.palette)
    it(`${name}: text, placeholder, ring and the destructive button read`, () => {
      // The field's fill, taken opaque (at FROSTED's tint the backdrop under it is the scrimmed wallpaper).
      expect(contrastRatio(c.fg, c.field)).toBeGreaterThanOrEqual(4.5)
      expect(contrastRatio(c.body, c.field)).toBeGreaterThanOrEqual(4.5)
      expect(contrastRatio(c.urgentFg, c.urgent)).toBeGreaterThanOrEqual(4.5)
      // The ring on the field's own fill (WCAG 1.4.11: 3:1).
      expect(contrastRatio(c.accent, c.field)).toBeGreaterThanOrEqual(3)
      expect(contrastRatio(c.urgent, c.field)).toBeGreaterThanOrEqual(3)
    })
  }
})
