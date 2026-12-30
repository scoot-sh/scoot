// The greeter scene (src/scene/greet/) is composed from the auth kit's
// components, as the lock screen is: no placeholder widgets of its own, the
// kit's focus rings rather than the lab's generic outline, and a fidelity
// entry that names what is left rather than pending components.
import { existsSync, readFileSync } from "node:fs"
import { fileURLToPath } from "node:url"
import { describe, expect, it } from "vitest"
import { constant, drawn, native } from "./native"
import { createSSRApp, computed, defineComponent, h } from "vue"
import { renderToString } from "vue/server-renderer"
import { GAPS } from "../src/fidelity"
import { defaultGreet, GREET_POWER, GREET_SAMPLE, GREET_SCENARIOS, greetView, POWER_REFUSED, type GreetState } from "../src/greet"
import { OTHER_USER } from "../src/scene/auth/types"
import { labelAbove } from "../src/scene/auth/text"
import Greeter from "../src/scene/greet/Greeter.vue"
import { LOGIN_BUSY, LOGIN_FAILED, LOGIN_FAILED_KNOWN, LOGIN_FINGER, LOGIN_GOING_BACK, LOGIN_TITLE, loginScreen } from "../src/scene/greet/login"
import { LOCK } from "../src/scene/lock/layout"
import { POWER_REFUSED_WIDTH } from "../src/tokens/auth"
import { PAD_COMPACT } from "../src/tokens/surface"
import { popupCap, popupRowsWithin, SESSION_POPUP_GAP, SESSION_ROW, SESSION_ROW_GAP, SESSION_SHADOW_TOP } from "../src/scene/auth/session-rows"
import { provideTheme, themeFor } from "../src/scene/theme"
import { provideWallpaper } from "../src/scene/wallpaper"
import { state } from "../src/state"

const path = (rel: string) => fileURLToPath(new URL(rel, import.meta.url))
const read = (rel: string) => readFileSync(path(rel), "utf8")
const scene = () => ["../src/scene/greet/Greeter.vue", "../src/scene/greet/GreetForm.vue"].map(read).join("\n")

describe("the greeter scene draws the auth kit's components", () => {
  it("uses the kit's password field, user and session pickers, power row and clock under the kit's theme", () => {
    const src = scene()
    for (const c of ["PasswordField", "MessageLine", "UserPicker", "SessionPicker", "PowerActions", "Clock"])
      expect(src, c).toMatch(new RegExp(`import ${c} from "\\.\\./auth/${c}\\.vue"`))
    expect(src).toMatch(/provideAuthTheme\(/)
  })

  it("has no placeholder widgets left", () => {
    for (const gone of ["GreetField.vue", "GreetPower.vue", "icons.ts"]) expect(existsSync(path(`../src/scene/greet/${gone}`)), gone).toBe(false)
  })

  it("draws the kicker through the kit's clock, so it is never dimmed", () => {
    expect(scene()).not.toMatch(/\.kicker\s*\{[^}]*opacity/)
  })
})

const greet = (file: string) => native(`scoot-greet/${file}`)
const login = (patch: Partial<GreetState>) => loginScreen({ ...defaultGreet(), ...patch })

describe("the login screen that ships", () => {
  it("says what the login screen says", () => {
    const flow = greet("flow.blood")
    for (const [name, text] of [["SIGN_IN", LOGIN_TITLE], ["FINGER", LOGIN_FINGER], ["GOING_BACK", LOGIN_GOING_BACK], ["FAILED_TYPED", LOGIN_FAILED], ["FAILED_LISTED", LOGIN_FAILED_KNOWN]]) expect(flow).toContain(`const ${name}: str = "${text}"`)
    expect(greet("flow_shown.blood")).toContain(`text: "${LOGIN_BUSY}"`)
    expect(constant("scootui/draw/fit.blood", "LABEL_RISE")).toBe(LOCK.labelRise)
  })

  it("confirms Suspend as Restart and Shut down, in both: a press only ever arms", () => {
    expect(read("../src/scene/auth/PowerActions.vue")).toMatch(/function press\(k: PowerAction\) \{\s*if \(!allowed\(k\)\) return\s*emit\("update:armed", k\)\s*\}/)
    const power = greet("controls.blood")
    expect(power).toContain('.Suspend => "Suspend now?"')
    // The one place a button's press goes: it opens the question.
    expect(power.match(/c\.open = \.Confirm \{ power: p, sure: false, /g)).toHaveLength(1)
  })

  it("puts the power row's focus label over its button, in both, so the screen's edge and the refusal line never cover it", () => {
    expect(read("../src/scene/auth/PowerActions.vue")).toMatch(/<IconButton[\s\S]{0,600}?\btip-above\b/)
    expect(greet("corner.blood")).toContain("scootui.draw.control.tip(c.scale, c.w.tips[i], c.button(i), !c.top, (from, FAR))")
  })

  it("keeps the end buttons' focus labels within the row, in both, so the corner's label keeps the inset", () => {
    const power = read("../src/scene/auth/PowerActions.vue")
    expect(power).toMatch(/:tip-align="tipAlign\(k\)"/)
    expect(power).toContain(`k === "shutdown" ? "end" : k === "suspend" && !slots.lead ? "start" : "center"`)
    // Held between the row's start and its right end, which is FAR; the start is the lead's when that is in the row.
    const corner = greet("corner.blood")
    expect(corner).toContain("scootui.draw.control.tip(c.scale, c.w.tips[i], c.button(i), !c.top, (from, FAR))")
    expect(corner).toContain("s.names[i] = s.moved(c.name(i, from))")
    expect(native("scootui/draw/control.blood")).toContain("if width <= span.1 - span.0 { x = std.num.clamp(x, span.0, span.1 - width) }")
  })

  it("gives the refusal line the login screen's width, room for the longest refusal on one line", () => {
    expect(drawn("scoot-greet/corner.blood", "c.refused = std.num.min(c.px(#), c.free(card, ")).toBe(POWER_REFUSED_WIDTH)
    expect(read("../src/scene/auth/PowerActions.vue")).toContain("maxWidth: `${a.px(POWER_REFUSED_WIDTH)}px`")
  })

  it("caps the session popup at the rows that fit above the chip, with the login screen's sizes", () => {
    const corner = "scoot-greet/corner.blood"
    // Its height: the pads, the rows and what is between them, a gap over the chip.
    const height = (at: string) => "2 * pad + rows * c.px(ROW) + (rows - 1) * c.px(GAP))".replace(at, "#").replace("ROW", String(SESSION_ROW)).replace("GAP", String(SESSION_ROW_GAP))
    expect(drawn(corner, height("ROW"))).toBe(SESSION_ROW)
    expect(drawn(corner, height("GAP"))).toBe(SESSION_ROW_GAP)
    expect(drawn(corner, "chip.y - c.px(#) - h")).toBe(SESSION_POPUP_GAP)
    // The rows that fit: gap, pads and shadow off first.
    expect(native(corner)).toContain(`let fixed = c.px(${SESSION_POPUP_GAP}) + 2 * c.px(${PAD_COMPACT}) + c.px(24) - c.px(8)`)
    expect(native(corner)).toContain(`(scootui.draw.geom.less(space, fixed) + c.px(${SESSION_ROW_GAP})) / (c.px(${SESSION_ROW}) + c.px(${SESSION_ROW_GAP}))`)
    expect(greet("corner_paint.blood")).toContain("raised(24, 8, ")
    expect(SESSION_SHADOW_TOP).toBe(24 - 8)
    // 200 px holds four rows, and there is always one.
    expect(popupRowsWithin(200)).toBe(4)
    expect(popupRowsWithin(0)).toBe(1)
    expect(popupRowsWithin(400, (n) => n * 2)).toBe(4)
    // The row's space: from the chip's top up to the window's top inset.
    expect(native(corner)).toContain("scootui.draw.geom.less(if c.top { c.height - chip.bottom() } else { chip.y }, c.inset)")
    expect(read("../src/scene/auth/SessionPicker.vue")).toContain("popupRowsWithin(top - a.value.px(POWER_INSET), a.value.px)")
    // The popup is capped at the rows that fit, and scrolls; all fitting, it is not.
    expect(read("../src/scene/auth/SessionPicker.vue")).toContain("...popupCap(names.value.length, fit.value, pad, A.px)")
    expect(popupCap(32, 4, 6)).toEqual({ maxHeight: `${2 * 6 + 4 * SESSION_ROW + 3 * SESSION_ROW_GAP}px`, overflowY: "auto" })
    expect(popupCap(32, 4, 12, (n) => n * 2)).toEqual({ maxHeight: `${2 * 12 + 4 * 2 * SESSION_ROW + 3 * 2 * SESSION_ROW_GAP}px`, overflowY: "auto" })
    expect(popupCap(3, 4, 6)).toEqual({})
    expect(popupCap(3, Infinity, 6)).toEqual({})
  })

  it("says a refused power action in the login screen's words", () => {
    const power = greet("powers.blood")
    expect(power).toContain('.Blocked => "Can\'t ${verb} right now. Another session is blocking it."')
    const native = { suspend: "Suspend", restart: "Restart", poweroff: "ShutDown" } as const
    const verbs = { suspend: "suspend", restart: "restart", poweroff: "shut down" } as const
    for (const a of GREET_POWER) {
      expect(power).toContain(`.${native[a]} => "${verbs[a]}"`)
      expect(POWER_REFUSED[a]).toBe(`Can't ${verbs[a]} right now. Another session is blocking it.`)
    }
  })

  it("asks for one thing at a time, and shows a name only once it has one", () => {
    expect(login({ scenario: "idle", users: "typed" })).toMatchObject({ known: false, user: "Sign in", prompt: "Username", echo: true, state: "idle" })
    for (const scenario of GREET_SCENARIOS.filter((s) => s !== "idle" && !s.startsWith("going-back"))) expect(login({ scenario, users: "typed" }), scenario).toMatchObject({ known: true, user: GREET_SAMPLE.typedUser })
  })

  it("draws no dots while checking, when the answer is already wiped", () => {
    expect(login({ scenario: "checking" }).chars).toBe(0)
  })

  it("names the user it picked and asks for their password at once", () => {
    expect(login({ scenario: "idle", users: "list", user: "sam" })).toMatchObject({ known: true, user: "Sam Okafor", login: "sam", prompt: "Password", echo: false })
    expect(login({ scenario: "idle", users: "list", user: "build" })).toMatchObject({ known: true, user: "build", prompt: "Password" })
    expect(login({ scenario: "idle", users: "list", user: OTHER_USER })).toMatchObject({ known: false, user: "Sign in", prompt: "Username" })
    // A list puts the user row on the card, naming the chosen person or Other…, in place of the avatar and the name.
    for (const user of ["sam", OTHER_USER]) expect(login({ scenario: "idle", users: "list", user }).listed, user).toBe(true)
    expect(login({ scenario: "idle", users: "typed" }).listed).toBe(false)
    expect(login({ scenario: "typing", users: "list", user: "sam" }).listed).toBe(true)
    expect(login({ scenario: "typing", users: "list", user: "sam" })).toMatchObject({ user: "Sam Okafor" })
  })

  it("words a lockout and a refusal the same for everyone", () => {
    for (const user of ["alex", "sam"]) for (const users of ["typed", "list"] as const) {
      expect(login({ scenario: "failed", users, user }).message).toBe(users === "list" ? LOGIN_FAILED_KNOWN : LOGIN_FAILED)
      expect(login({ scenario: "failed", users, user: OTHER_USER }).message).toBe(LOGIN_FAILED)
      expect(login({ scenario: "lockout", users, user, lockoutSeconds: 30 })).toMatchObject({ state: "lockout", message: null, lockoutSeconds: 30 })
    }
    expect(login({ scenario: "lockout", lockoutSeconds: 0 })).toMatchObject({ state: "idle", message: "You can try again now." })
  })

  it("says a back waits for the check, in place of the busy line, in both", () => {
    expect(login({ scenario: "going-back", users: "list", user: "sam" })).toMatchObject({ state: "checking", user: "Sam Okafor", prompt: "Password", echo: false, chars: 0, message: LOGIN_GOING_BACK })
    const v = greetView({ ...defaultGreet(), scenario: "going-back" })
    expect(v.messages).toEqual([{ kind: "info", text: LOGIN_GOING_BACK }])
    expect(v.hints).not.toContain(LOGIN_BUSY)
  })

  it("keeps PAM's finger text and says a back waits, without the hint to wait, in both", () => {
    const message = "Place your finger on the fingerprint reader. " + LOGIN_GOING_BACK
    expect(login({ scenario: "going-back-finger", users: "list", user: "sam" })).toMatchObject({ state: "checking", message })
    expect(login({ scenario: "going-back-finger" }).message).not.toContain(LOGIN_FINGER)
    const v = greetView({ ...defaultGreet(), scenario: "going-back-finger" })
    expect(v.messages).toEqual([{ kind: "info", text: message }])
  })

  it("takes the next username while the check ends, with the one typed before to mend", () => {
    for (const scenario of ["going-back", "going-back-finger"] as const) {
      expect(login({ scenario, users: "typed" })).toMatchObject({ known: false, user: "Sign in", prompt: "Username", echo: true, state: "typing", text: GREET_SAMPLE.typedUser })
      expect(login({ scenario, users: "list", user: OTHER_USER })).toMatchObject({ known: false, prompt: "Username", echo: true, state: "idle", text: "" })
    }
  })

  it("closes the field while PAM waits for a finger", () => {
    expect(login({ scenario: "fingerprint" })).toMatchObject({ state: "disabled", message: expect.stringMatching(/fingerprint reader\. Or wait to type your password/) })
  })

  it("labels a prompt that the field alone would not explain", () => {
    expect(["", "Password: ", "username:", "PASSWORD"].map(labelAbove)).toEqual([null, null, null, null])
    expect(labelAbove("Verification code: ")).toBe("Verification code")
  })

  it("is what scoot-native mode draws, with none of the parts that do not ship", async () => {
    const saved = { fidelity: state.fidelity, scenario: state.greet.scenario, users: state.greet.users, greeter: state.surfaces.greeter }
    const draw = () =>
      renderToString(
        createSSRApp(
          defineComponent(() => {
            const t = themeFor("a")
            provideTheme(computed(() => t.value!))
            provideWallpaper(computed(() => t.value!))
            return () => h(Greeter)
          }),
        ),
      )
    try {
      state.surfaces.greeter = true
      state.fidelity = "native"
      state.greet.users = "typed"
      for (const scenario of GREET_SCENARIOS) {
        state.greet.scenario = scenario
        const html = await draw()
        expect(html, scenario).toContain('data-surface="greeter"')
        expect(html, scenario).toContain('data-lock="field"')
        expect(html, scenario).not.toMatch(/data-greet-(form|users)/)
        // The power row ships (scootgreet's screen/power/).
        expect(html, scenario).toContain("data-greet-power")
        // No face while nobody is named: at the start, and once a typed name is gone back from.
        expect(html.includes('data-lock="avatar"'), scenario).toBe(!["idle", "going-back", "going-back-finger"].includes(scenario))
        // The screen's own wait is no word on the account.
        expect(html, scenario).not.toContain("Locked")
      }
      // A refusal is said under the row, in the crate's words.
      state.greet.refused = "poweroff"
      expect(await draw()).toContain(POWER_REFUSED.poweroff.replace("'", "&#39;"))
      state.greet.refused = null
      state.fidelity = "aspirational"
      expect(await draw()).toContain("data-greet-power")
    } finally {
      state.fidelity = saved.fidelity
      state.greet.scenario = saved.scenario
      state.greet.users = saved.users
      state.surfaces.greeter = saved.greeter
    }
  })
})

describe("the greeter's keyboard focus is the kit's ring", () => {
  it("leaves the lab's generic outline to the surfaces that have no ring of their own", () => {
    const css = read("../src/styles/lab.css")
    const rule = /:is\(([^)]*)\)\s*:is\(button, input, textarea, \[tabindex\]\):focus-visible/.exec(css)
    expect(rule).not.toBeNull()
    expect(rule![1]).not.toContain('"greeter"')
  })
})

describe("gap:greeter", () => {
  const greeter = GAPS.find((g) => g.id === "greeter")!
  const text = greeter.description

  it("names no pending component or placeholder: the kit's own gaps carry what is left", () => {
    expect(text).not.toMatch(/placeholder|pending scootui/i)
    expect(text).toMatch(/gap:auth-/)
  })

  it("states the kit's numbers and lockout ending", () => {
    expect(text).not.toMatch(/26\/255|0\.9 x/)
    expect(text).toContain("You can try again now.")
    expect(text).toContain("scene/auth/text.ts")
  })
})
