// The greeter mock (src/greet.ts, src/tokens/greet.ts): what each state
// shows, the naming rule, the lockout text, the option checks the agent
// bridge relies on, and the greeter's sizes and colors.
import { describe, expect, it } from "vitest"
import {
  applyGreetOptions,
  CONFIRM_TEXT,
  defaultGreet,
  DEFAULT_GREET_VARIANT,
  describeGreeter,
  GREET_SAMPLE,
  GREET_STATES,
  GREET_VARIANTS,
  greetView,
  initialsOf,
  lockoutText,
  MAX_DOTS,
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

  it("locks the field out and says when to try again", () => {
    const v = greetView(at({ step: "lockout", lockoutSeconds: 42 }))
    expect(v.fields.find((x) => x.id === "secret")!.mode).toBe("off")
    expect(v.messages[0]!.text).toBe("Too many attempts. Try again in 42 seconds.")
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
    expect(v.layout).toBe(GREET_SAMPLE.layouts.length > 1 ? GREET_SAMPLE.layouts[0] : null)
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

describe("lockout text", () => {
  it("counts seconds under a minute and minutes, rounded up, after", () => {
    expect(lockoutText(1)).toBe("Too many attempts. Try again in 1 second.")
    expect(lockoutText(0)).toBe("Too many attempts. Try again in 0 seconds.")
    expect(lockoutText(59.9)).toBe("Too many attempts. Try again in 59 seconds.")
    expect(lockoutText(60)).toBe("Too many attempts. Try again in 1 minute.")
    expect(lockoutText(61)).toBe("Too many attempts. Try again in 2 minutes.")
    expect(lockoutText(600)).toBe("Too many attempts. Try again in 10 minutes.")
    expect(lockoutText(-5)).toBe("Too many attempts. Try again in 0 seconds.")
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
