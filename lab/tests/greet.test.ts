// The greeter mock (src/greet.ts, src/tokens/greet.ts): what each state
// shows, the naming rule, the lockout text, the option checks the agent
// bridge relies on, and the greeter's sizes and colors.
import { describe, expect, it } from "vitest"
import {
  applyGreetOptions,
  armedOf,
  confirmOf,
  CONFIRM_TEXT,
  defaultGreet,
  DEFAULT_GREET_VARIANT,
  describeGreeter,
  GREET_SAMPLE,
  GREET_SCENARIOS,
  FIELD_STATES,
  CAPS_TEXT,
  CHECKING_TEXT,
  GREET_VARIANTS,
  greetOptionsOf,
  greetNow,
  greetView,
  initialsOf,
  lockoutTextMs,
  lockoutWakeMs,
  MAX_DOTS,
  POWER_LABEL,
  userRows,
  type GreetState,
} from "../src/greet"
import * as greetModule from "../src/greet"
import { clockPx, editorialSide, editorialX, greetColors, greetGlow, GREET, SCRIM, userColor } from "../src/tokens/greet"
import { BUTTON_HEIGHT, GLOW_DARK, GLOW_LIGHT, GLOW_RADIUS_PCT, lockoutText } from "../src/tokens/auth"
import { boundText, BOUNDS, GREET_MAX_MESSAGES } from "../src/scene/auth/text"
import { OTHER_USER } from "../src/scene/auth/types"
import { contrastRatio } from "../src/tokens/color"
import { presetByName } from "../src/tokens/presets"
import { resolveLook } from "../src/tokens/resolve"

const at = (patch: Partial<GreetState>): GreetState => ({ ...defaultGreet(), ...patch })

describe("greeter defaults", () => {
  it("opens on the editorial direction with the machine's people listed, as the native default", () => {
    const s = defaultGreet()
    expect(s.variant).toBe("editorial")
    expect(DEFAULT_GREET_VARIANT).toBe(GREET_VARIANTS[0])
    expect(s.users).toBe("list")
    expect(greetView(s).list).not.toBeNull()
  })

  it("with the list off (user-list = false) asks for a typed name: nothing is enumerated", () => {
    const v = greetView(at({ users: "typed" }))
    expect(v.list).toBeNull()
    expect(v.user).toBeNull()
    expect(v.fields.map((f) => [f.id, f.prompt, f.state, f.echo, f.focused])).toEqual([
      ["user", "Username", "idle", true, true],
      ["secret", "Password", "idle", false, false],
    ])
  })
})

const prompt = (v: ReturnType<typeof greetView>) => v.fields.find((f) => f.id === "secret")!

describe("the field's canonical states (shared with the lock screen)", () => {
  it("uses only idle, typing, checking, failed, lockout and disabled, in every scenario", () => {
    expect([...FIELD_STATES]).toEqual(["idle", "typing", "checking", "failed", "lockout", "disabled"])
    for (const users of ["typed", "list"] as const)
      for (const scenario of GREET_SCENARIOS)
        for (const f of greetView(at({ users, scenario })).fields) expect(FIELD_STATES, `${users}/${scenario}/${f.id}`).toContain(f.state)
  })

  it("maps each scenario onto the field's state, echo and prompt", () => {
    const want: Record<string, [string, boolean, string]> = {
      idle: ["idle", false, "Password"],
      typing: ["typing", false, "Password"],
      checking: ["checking", false, "Password"],
      failed: ["failed", false, "Password"],
      lockout: ["lockout", false, "Password"],
      // info is a MessageLine over an idle field, not a field state.
      info: ["idle", false, "Password"],
      // otp: the same field, echoed, with PAM's prompt.
      otp: ["typing", true, "Verification code"],
      // expired: the same field with another prompt, plus an info line.
      expired: ["typing", false, "Retype new password"],
      // fingerprint: closed, nothing typed is read.
      fingerprint: ["disabled", false, "Password"],
      // going-back: still checking, a back waiting for PAM's answer.
      "going-back": ["checking", false, "Password"],
      // going-back-finger: closed, as for the finger, the back waiting.
      "going-back-finger": ["disabled", false, "Password"],
    }
    for (const scenario of GREET_SCENARIOS) {
      const f = prompt(greetView(at({ scenario, users: "list" })))
      expect([f.state, f.echo, f.prompt], scenario).toEqual(want[scenario])
    }
    // One prompt field per scenario, whatever PAM asks.
    for (const scenario of GREET_SCENARIOS) expect(greetView(at({ scenario, users: "list" })).fields.filter((f) => f.id === "secret"), scenario).toHaveLength(1)
  })

  it("holds the typed name disabled once the conversation starts", () => {
    for (const scenario of GREET_SCENARIOS.filter((x) => x !== "idle")) {
      const name = greetView(at({ scenario, users: "typed" })).fields.find((f) => f.id === "user")!
      expect([name.state, name.echo, name.text, name.focused], scenario).toEqual(["disabled", true, "alex", false])
    }
  })
})

describe("what each scenario shows", () => {
  it("speaks in MessageLines of kind info, error or lockout, with the brief's strings", () => {
    for (const users of ["typed", "list"] as const)
      for (const scenario of GREET_SCENARIOS) {
        const v = greetView(at({ users, scenario }))
        for (const m of v.messages) expect(["info", "error", "lockout"], `${users}/${scenario}`).toContain(m.kind)
        // Never "error", "invalid" or an exclamation mark in what the screen says (brief §4).
        for (const t of [...v.hints, ...v.messages.map((m) => m.text)]) expect(t, `${users}/${scenario}`).not.toMatch(/\berror\b|invalid|!/i)
      }
    expect(greetView(at({ scenario: "failed", users: "list" })).messages).toEqual([{ kind: "error", text: "That password didn't work. Try again." }])
    expect(greetView(at({ scenario: "failed", users: "typed" })).messages[0]!.text).toBe("Wrong username or password. Try again.")
    expect(greetView(at({ scenario: "info", users: "typed" })).messages).toEqual([{ kind: "info", text: GREET_SAMPLE.info }])
    const exp = greetView(at({ scenario: "expired", users: "list" }))
    expect(exp.messages).toEqual([{ kind: "info", text: GREET_SAMPLE.expired }])
    expect(exp.done.map((d) => d.label)).toEqual(["Current password", "New password"])
    const otp = greetView(at({ scenario: "otp" }))
    expect(otp.done).toEqual([{ label: "Password" }])
    expect(prompt(otp).text).toBe(GREET_SAMPLE.otpTyped)
    expect(prompt(otp).dots).toBe(0)
  })

  it("decides typed or picked by how the user was chosen, never by the list's size", () => {
    const failed = (users: "typed" | "list", user: string) => greetView(at({ scenario: "failed", users, user })).messages[0]!.text
    expect(failed("typed", "alex")).toBe("Wrong username or password. Try again.")
    // Other… out of a list is a typed name: not known to exist.
    expect(failed("list", OTHER_USER)).toBe("Wrong username or password. Try again.")
    for (const u of GREET_SAMPLE.users) expect(failed("list", u.name), u.name).toBe("That password didn't work. Try again.")
    expect(greetView(at({ users: "typed" })).typed).toBe(true)
    expect(greetView(at({ users: "list", user: OTHER_USER })).typed).toBe(true)
    expect(greetView(at({ users: "list", user: "build" })).typed).toBe(false)
  })

  it("asks for a name when Other… is chosen from a list, then holds it once the conversation starts", () => {
    const idle = greetView(at({ users: "list", user: OTHER_USER }))
    expect(idle.fields.map((f) => [f.id, f.prompt, f.state, f.echo, f.focused])).toEqual([
      ["user", "Username", "idle", true, true],
      ["secret", "Password", "idle", false, false],
    ])
    expect(idle.chosen).toBe(OTHER_USER)
    const typing = greetView(at({ users: "list", user: OTHER_USER, scenario: "typing" }))
    expect(typing.fields[0]).toMatchObject({ id: "user", state: "disabled", text: GREET_SAMPLE.typedUser })
    // A listed user needs no name field.
    expect(greetView(at({ users: "list", user: "sam" })).fields.map((f) => f.id)).toEqual(["secret"])
  })

  it("zeroes the entry on a failure and shakes once", () => {
    const v = greetView(at({ scenario: "failed", users: "list" }))
    expect(prompt(v).dots).toBe(0)
    expect(prompt(v).focused).toBe(true)
    expect(v.shake).toBe(true)
    expect(greetView(at({ scenario: "typing" })).shake).toBe(false)
  })

  it("while checking: the busy line, no session popup", () => {
    const v = greetView(at({ scenario: "checking", users: "list", sessionOpen: true }))
    expect(v.hints).toEqual([CHECKING_TEXT])
    expect(v.messages).toEqual([])
    expect(v.sessionOpen).toBe(false)
  })

  it("locks the field out and says when to try again with the greeter's own countdown", () => {
    const v = greetView(at({ scenario: "lockout", lockoutSeconds: 42 }))
    expect(prompt(v).state).toBe("lockout")
    expect(v.messages).toEqual([{ kind: "lockout", text: "Too many attempts. Try again in 42 seconds." }])
    for (const users of ["typed", "list"] as const) for (const n of [0, 1, 59, 60, 61, 600, 86400]) {
      const text = greetView(at({ scenario: "lockout", users, lockoutSeconds: n })).messages.map((m) => m.text).join(" ")
      expect(text, `${users}/${n}`).not.toMatch(/\b0 seconds|locked|account/i)
    }
  })

  it("at 0 s the lockout is over: the field is idle and focused again and the row says \"You can try again now.\"", () => {
    for (const [users, user] of [["typed", "alex"], ["list", "alex"], ["list", OTHER_USER]] as const) {
      const over = greetView(at({ scenario: "lockout", users, user, lockoutSeconds: 0 }))
      expect([prompt(over).state, prompt(over).focused], `${users}/${user}`).toEqual(["idle", true])
      expect(over.messages, `${users}/${user}`).toEqual([{ kind: "info", text: "You can try again now." }])
    }
    expect(lockoutTextMs(0)).toBe("You can try again now.")
    expect(lockoutTextMs(-5)).toBe("You can try again now.")
  })

  it("keeps the uniform lockout: its line is the greeter's countdown, never PAM's text, however the user was chosen", () => {
    const faillock = "The account is locked due to 3 failed logins. (10 minutes left to unlock)"
    for (const [users, user] of [["typed", "alex"], ["list", OTHER_USER], ["list", "sam"]] as const) {
      const v = greetView(at({ scenario: "lockout", users, user, lockoutSeconds: 600, pam: [faillock] }))
      expect(v.messages, `${users}/${user}`).toEqual([{ kind: "lockout", text: lockoutText(600) }])
    }
  })

  it("shows Caps Lock only on a focused, non-echoed field that takes input, as the glyph and a line", () => {
    const typing = greetView(at({ scenario: "typing", users: "typed", caps: true }))
    expect(typing.hints).toEqual([CAPS_TEXT])
    expect(prompt(typing).caps).toBe(true)
    // Typed idle: the focus is on the username, so no Caps hint yet.
    expect(greetView(at({ scenario: "idle", users: "typed", caps: true })).hints).toEqual([])
    // Listed idle: the preselected user's field is the focus.
    expect(greetView(at({ scenario: "idle", users: "list", caps: true })).hints).toEqual([CAPS_TEXT])
    // Checking, locked out, or an echoed prompt (OTP): none.
    for (const scenario of ["checking", "lockout", "otp"] as const) {
      const v = greetView(at({ scenario, caps: true }))
      expect(v.hints.includes(CAPS_TEXT), scenario).toBe(false)
      expect(prompt(v).caps, scenario).toBe(false)
    }
    // A failure keeps Caps (the glyph gives way to "!" in the slot, the line stays).
    const err = greetView(at({ scenario: "failed", users: "list", caps: true }))
    expect(prompt(err).caps).toBe(true)
    expect(err.hints).toEqual([CAPS_TEXT])
    expect(err.messages.map((m) => m.kind)).toEqual(["error"])
  })

  it("never draws more than MAX_DOTS, so the row stops measuring the secret", () => {
    for (const scenario of GREET_SCENARIOS) for (const f of greetView(at({ scenario })).fields) expect(f.dots).toBeLessThanOrEqual(MAX_DOTS)
  })

  it("shows the session chip only with more than one session, and the layout chip only with more than one group", () => {
    const v = greetView(defaultGreet())
    expect(v.sessionChip).toBe(true)
    expect(v.layout?.name).toBe("English (US)")
    const sample = GREET_SAMPLE as unknown as { sessions: unknown[]; layouts: unknown[] }
    const [sessions, layouts] = [sample.sessions, sample.layouts]
    try {
      sample.sessions = sessions.slice(0, 1)
      sample.layouts = layouts.slice(0, 1)
      const one = greetView(defaultGreet())
      expect(one.sessionChip).toBe(false)
      expect(one.layout).toBe(null)
    } finally {
      Object.assign(sample, { sessions, layouts })
    }
  })

  it("says Restart, not Reboot, and confirms Suspend, Restart and Shut down", () => {
    expect(POWER_LABEL).toEqual({ suspend: "Suspend", restart: "Restart", poweroff: "Shut down" })
    expect(CONFIRM_TEXT).toEqual({ suspend: "Suspend now?", restart: "Restart now?", poweroff: "Shut down now?" })
    const s = defaultGreet()
    expect(applyGreetOptions(s, { confirm: "suspend" })).toEqual({ ok: true })
    expect(greetView(s).confirm).toBe("suspend")
    expect(applyGreetOptions(s, { confirm: "reboot" }).ok).toBe(false)
    expect(applyGreetOptions(s, { confirm: "restart" })).toEqual({ ok: true })
    expect(greetView(s).confirm).toBe("restart")
  })
})

describe("the power row is the kit's", () => {
  it("maps the greeter's confirm onto the kit's armed action and back", () => {
    expect(armedOf(null)).toBeNull()
    expect(armedOf("restart")).toBe("restart")
    expect(armedOf("poweroff")).toBe("shutdown")
    expect(confirmOf(null)).toBeNull()
    expect(confirmOf("restart")).toBe("restart")
    expect(confirmOf("shutdown")).toBe("poweroff")
  })

  it("draws its text buttons at the kit's 40 px BUTTON_HEIGHT", () => {
    expect(BUTTON_HEIGHT).toBe(40)
    expect(GREET.button.height).toBe(BUTTON_HEIGHT)
  })
})

describe("the clock is the kit's", () => {
  it("draws the lab's fixed time on the sample day, Tuesday, December 1, and the live minute otherwise", () => {
    const at = greetNow("9:06 pm")!
    expect([at.getFullYear(), at.getMonth(), at.getDate(), at.getDay(), at.getHours(), at.getMinutes()]).toEqual([2026, 11, 1, 2, 21, 6])
    expect(greetNow("12:00 am")!.getHours()).toBe(0)
    expect(greetNow("12:30 PM")!.getHours()).toBe(12)
    expect(greetNow("14:07")!.getHours()).toBe(14)
    for (const bad of [null, "", "noon", "25:00", "9:61", "13:00 pm", "0:10 am"]) expect(greetNow(bad), String(bad)).toBeNull()
  })
})

describe("the clock's glow is the kit's", () => {
  it("blooms at 51/255 on dark looks and 28/255 on light ones, 1.3 times the clock's width", () => {
    expect([GLOW_DARK, GLOW_LIGHT, GLOW_RADIUS_PCT]).toEqual([51, 28, 130])
    expect(greetGlow(true, 400)).toEqual({ alpha: 51, radius: 520 })
    expect(greetGlow(false, 400)).toEqual({ alpha: 28, radius: 520 })
    expect(greetGlow(true, 0).radius).toBe(0)
    expect(greetGlow(true, Number.NaN).radius).toBe(0)
  })

  it("draws the date kicker at full foreground (no alpha of its own)", () => {
    expect("alpha" in GREET.kicker).toBe(false)
  })
})

describe("users", () => {
  it("names a user by full name, the login name where it is empty, and under it where two share it", () => {
    const rows = userRows(GREET_SAMPLE.users, "alex")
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
  it("counts with the kit's lockout text: seconds under a minute, minutes rounded up after, then \"You can try again now.\"", () => {
    for (const ms of [1, 999, 1000, 42_300, 59_000, 60_000, 61_000, 600_000]) expect(lockoutTextMs(ms), String(ms)).toBe(lockoutText(Math.ceil(ms / 1000)))
    expect(lockoutTextMs(200)).toBe("Too many attempts. Try again in 1 second.")
    expect(lockoutTextMs(61_000)).toBe("Too many attempts. Try again in 2 minutes.")
    for (const n of [0, -5, Number.NaN, Number.NEGATIVE_INFINITY]) expect(lockoutTextMs(n), String(n)).toBe("You can try again now.")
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
  it("has no sanitizer of its own: the greeter draws through the kit's shared boundText", () => {
    expect("boundText" in greetModule).toBe(false)
    expect("boundName" in greetModule).toBe(false)
    expect(BOUNDS.greeterMessage).toMatchObject({ maxBytes: 512, maxLines: 1 })
    expect(BOUNDS.name).toMatchObject({ maxBytes: 128, maxLines: 1 })
    expect(GREET_MAX_MESSAGES).toBe(4)
  })

  it("strips control and bidi characters and cuts to the greeter's byte bounds at a character boundary (the greeter's cases, on the shared boundText)", () => {
    const msg = BOUNDS.greeterMessage
    expect(boundText("a\u0000b\u001b[31mc\u007f\u0085d\u202ee\u2066f\n\tg  h ", msg)).toBe("a b [31mc d e f g h")
    const cut = boundText("é".repeat(400), msg)
    expect(new TextEncoder().encode(cut).length).toBeLessThanOrEqual(512)
    expect(cut.endsWith("…")).toBe(true)
    expect(cut).not.toMatch(/\uFFFD/)
    // A 4-byte character never splits.
    expect(boundText("😀".repeat(200), { maxBytes: 13 })).toBe("😀😀…")
    expect(boundText("exactly", { maxBytes: 7 })).toBe("exactly")
    expect(boundText("", msg)).toBe("")
    expect(boundText("abc", { maxBytes: 0 })).toBe("")
    expect(boundText("abcd", { maxBytes: 3 })).toBe("…")
    expect(boundText("abc", { maxBytes: Number.NaN })).toBe("")
  })

  it("keeps the newest 4 PAM messages, each bounded by the shared boundText, and the greeter's Caps line on top", () => {
    const pam = Array.from({ length: 9 }, (_, i) => `m${i}\u001b ${"x".repeat(600)}`)
    const v = greetView(at({ scenario: "info", pam, caps: true }))
    expect(v.hints).toEqual([CAPS_TEXT])
    const rest = v.messages
    expect(rest).toHaveLength(GREET_MAX_MESSAGES)
    for (const m of rest) expect(m.kind).toBe("info")
    expect(rest.map((m) => m.text.slice(0, 2))).toEqual(["m5", "m6", "m7", "m8"])
    expect(rest.map((m) => m.text)).toEqual(pam.slice(-4).map((m) => boundText(m, BOUNDS.greeterMessage)))
    for (const m of rest) {
      expect(new TextEncoder().encode(m.text).length).toBeLessThanOrEqual(512)
      expect(m.text).not.toMatch(/[\u0000-\u001f]/)
    }
  })

  it("bounds GECOS, login and session names with the shared name bound", () => {
    const rows = userRows([{ name: "a\u0007b", full: "Eve\u202e" + "z".repeat(300) }], "a\u0007b")
    expect(rows[0]!.name).toBe("a b")
    expect(rows[0]!.login).toBe("a\u0007b")
    expect(rows[0]!.chosen).toBe(true)
    expect(new TextEncoder().encode(rows[0]!.title).length).toBeLessThanOrEqual(128)
    expect(rows[0]!.title).not.toMatch(/\u202e/)
    for (const s of greetView(defaultGreet()).sessions) expect(s.name).toBe(boundText(s.name, BOUNDS.name))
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
    expect(applyGreetOptions(s, { variant: "card", scenario: "otp", users: "list", user: "sokafor", caps: true, sessionOpen: true, session: 1, confirm: "poweroff", lockoutSeconds: 30, open: true })).toEqual({ ok: true })
    expect(s).toMatchObject({ variant: "card", scenario: "otp", users: "list", user: "sokafor", caps: true, sessionOpen: true, session: 1, confirm: "poweroff", lockoutSeconds: 30 })
  })

  it("refuses a bad key and changes nothing, even when other keys were fine", () => {
    const bad: unknown[] = [
      null,
      [],
      "editorial",
      { variant: "spotlight" },
      { scenario: "done" },
      { scenario: "authenticating" },
      { scenario: "error" },
      { state: "idle" },
      { users: "all" },
      { user: 9 },
      { user: 2 },
      { user: 1.5 },
      { user: -1 },
      { user: "nobody" },
      { user: "Sam Okafor" },
      { user: "other" },
      { user: "" },
      { session: 3 },
      { caps: "yes" },
      { open: 1 },
      { confirm: "halt" },
      { lockoutSeconds: 86401 },
      { lockoutSeconds: Number.NaN },
      { variant: "card", nope: true },
      { variant: "card", user: "root" },
      { __proto__: { variant: "card" }, toString: 1 },
    ]
    for (const opts of bad) {
      const s = defaultGreet()
      const r = applyGreetOptions(s, opts)
      expect(r.ok, JSON.stringify(opts)).toBe(false)
      expect(s, JSON.stringify(opts)).toEqual(defaultGreet())
    }
  })

  it("identifies the chosen user by the raw login, with OTHER_USER for Other…", () => {
    expect(defaultGreet().user).toBe(GREET_SAMPLE.users[0]!.name)
    for (const login of [...GREET_SAMPLE.users.map((u) => u.name), OTHER_USER]) {
      const s = defaultGreet()
      expect(applyGreetOptions(s, { users: "list", user: login }), JSON.stringify(login)).toEqual({ ok: true })
      expect(s.user).toBe(login)
      expect(greetView(s).chosen).toBe(login)
    }
    // Two users share "Sam Okafor": the login tells them apart.
    const s = defaultGreet()
    applyGreetOptions(s, { users: "list", user: "sokafor" })
    expect(greetView(s).list!.filter((r) => r.chosen).map((r) => r.login)).toEqual(["sokafor"])
    expect(describeGreeter().listedUsers).toEqual([...GREET_SAMPLE.users.map((u) => u.name), OTHER_USER])
  })

  it("round-trips: the options read back apply unchanged", () => {
    const s = defaultGreet()
    applyGreetOptions(s, { variant: "column", scenario: "lockout", users: "list", user: OTHER_USER, caps: true, session: 2, confirm: "restart", lockoutSeconds: 75, pam: ["hello"] })
    const opts = greetOptionsOf(s, true)
    expect(opts.scenario).toBe("lockout")
    const t = defaultGreet()
    expect(applyGreetOptions(t, opts)).toEqual({ ok: true })
    expect(t).toEqual(s)
  })

  it("describes itself for an agent", () => {
    const d = describeGreeter()
    expect(d.variants.filter((v) => v.default).map((v) => v.name)).toEqual(["editorial"])
    expect(d.scenarios).toEqual([...GREET_SCENARIOS])
    expect(d.fieldStates).toEqual([...FIELD_STATES])
    expect(d.confirms).toEqual(["suspend", "restart", "poweroff"])
    expect(d.bounds).toEqual({ messages: GREET_MAX_MESSAGES, messageBytes: BOUNDS.greeterMessage.maxBytes, nameBytes: BOUNDS.name.maxBytes })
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

  it("sets the text opposite the subject (an absent composition is the spec's default, right), and falls back to the hero for a centered or narrow one", () => {
    expect(editorialSide("right", 1920, 1080)).toBe("left")
    expect(editorialSide("left", 1920, 1080)).toBe("right")
    expect(editorialSide("center", 1920, 1080)).toBe("center")
    expect(editorialSide(undefined, 1920, 1080)).toBe("left")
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
