// The greeter scene (src/scene/greet/) is composed from the auth kit's
// components, as the lock screen is: no placeholder widgets of its own, the
// kit's focus rings rather than the lab's generic outline, and a fidelity
// entry that names what is left rather than pending components.
import { existsSync, readFileSync } from "node:fs"
import { fileURLToPath } from "node:url"
import { describe, expect, it } from "vitest"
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

const rust = (rel: string) => read(`../../crates/${rel}`)
const login = (patch: Partial<GreetState>) => loginScreen({ ...defaultGreet(), ...patch })

describe("the login screen that ships", () => {
  it("says what the crates say", () => {
    const flow = rust("scootgreet/src/screen/flow.rs")
    for (const text of [LOGIN_TITLE, LOGIN_FINGER, LOGIN_GOING_BACK]) expect(flow).toContain(`"${text}"`)
    const kit = ["entry.rs", "entry/message.rs", "entry/field.rs"].map((f) => `../../crates/scootui/src/${f}`).filter((f) => existsSync(path(f))).map(read).join("\n")
    for (const text of [LOGIN_FAILED, LOGIN_FAILED_KNOWN, LOGIN_BUSY]) expect(kit).toContain(`"${text}"`)
    expect(rust("scootui/src/auth_screen/layout.rs")).toContain(`const LABEL_RISE: f32 = ${LOCK.labelRise}.0;`)
  })

  it("confirms Suspend as Restart and Shut down, in both: a press only ever arms", () => {
    expect(read("../src/scene/auth/PowerActions.vue")).toMatch(/function press\(k: PowerAction\) \{\s*if \(!allowed\(k\)\) return\s*emit\("update:armed", k\)\s*\}/)
    const kit = rust("scootui/src/entry/power.rs")
    expect(kit).toContain('Self::Suspend => "Suspend now?"')
    expect(kit).not.toMatch(/fn confirms\(/)
  })

  it("puts the power row's focus label over its button, in both, so the screen's edge and the refusal line never cover it", () => {
    expect(read("../src/scene/auth/PowerActions.vue")).toMatch(/<IconButton[\s\S]{0,600}?\btip-above\b/)
    expect(rust("scootui/src/entry/power_paint.rs")).toContain("IconButtonPainter::new(style, scale).with_label_above()")
  })

  it("keeps the end buttons' focus labels within the row, in both, so the corner's label keeps the inset", () => {
    const power = read("../src/scene/auth/PowerActions.vue")
    expect(power).toMatch(/:tip-align="tipAlign\(k\)"/)
    expect(power).toContain(`k === "shutdown" ? "end" : k === "suspend" && !slots.lead ? "start" : "center"`)
    const paint = rust("scootui/src/entry/power_paint.rs")
    // The lead slot's start on the row's line; on its own line above, the row's.
    expect(paint).toContain("(Some(lead), LeadSlot::Before) => lead.x,")
    expect(paint).toContain("_ => layout.row[0].x,")
    expect(paint).toContain("self.icons.paint_within(canvas, text, &v, r.x, r.y, span);")
  })

  it("gives the refusal line the crate's width, room for the longest refusal on one line", () => {
    expect(rust("scootui/src/surface/auth.rs")).toContain(`pub const POWER_REFUSED_WIDTH: u32 = ${POWER_REFUSED_WIDTH};`)
    expect(rust("scootgreet/src/screen/power/row.rs")).toContain("let width = px(POWER_REFUSED_WIDTH).min(room).min(free(refusal_top));")
    expect(read("../src/scene/auth/PowerActions.vue")).toContain("maxWidth: `${a.px(POWER_REFUSED_WIDTH)}px`")
  })

  it("caps the session popup at the rows that fit above the chip, with the crate's sizes", () => {
    const paint = rust("scootui/src/entry/session_picker_paint.rs")
    for (const line of [
      `const ROW: u32 = ${SESSION_ROW};`,
      `const ROW_GAP: u32 = ${SESSION_ROW_GAP};`,
      `pub const POPUP_GAP: u32 = ${SESSION_POPUP_GAP};`,
      "const POPUP_SHADOW_Y: u32 = 8;",
      "const POPUP_SHADOW_BLUR: u32 = 24;",
      "pub fn popup_rows_within(&self, space: u32) -> usize {",
    ])
      expect(paint).toContain(line)
    expect(SESSION_SHADOW_TOP).toBe(24 - 8)
    // The native test's figures (picker_paint_tests.rs): 200 px holds four rows, and there is always one.
    expect(popupRowsWithin(200)).toBe(4)
    expect(popupRowsWithin(0)).toBe(1)
    expect(popupRowsWithin(400, (n) => n * 2)).toBe(4)
    // The row's space: from the chip's top up to the window's top inset.
    expect(rust("scootgreet/src/screen/power/row.rs")).toContain("let rows = sessions.popup_rows_within(space.saturating_sub(g.inset));")
    expect(read("../src/scene/auth/SessionPicker.vue")).toContain("popupRowsWithin(top - a.value.px(POWER_INSET), a.value.px)")
    // The popup is capped at the rows that fit, and scrolls; all fitting, it is not.
    expect(read("../src/scene/auth/SessionPicker.vue")).toContain("...popupCap(names.value.length, fit.value, pad, A.px)")
    expect(popupCap(32, 4, 6)).toEqual({ maxHeight: `${2 * 6 + 4 * SESSION_ROW + 3 * SESSION_ROW_GAP}px`, overflowY: "auto" })
    expect(popupCap(32, 4, 12, (n) => n * 2)).toEqual({ maxHeight: `${2 * 12 + 4 * 2 * SESSION_ROW + 3 * 2 * SESSION_ROW_GAP}px`, overflowY: "auto" })
    expect(popupCap(3, 4, 6)).toEqual({})
    expect(popupCap(3, Infinity, 6)).toEqual({})
  })

  it("says a refused power action in the crate's words", () => {
    const power = rust("scootgreet/src/screen/power.rs")
    expect(power).toContain('format!("Can\'t {verb} right now. Another session is blocking it.")')
    const verbs = { suspend: "suspend", restart: "restart", poweroff: "shut down" } as const
    for (const a of GREET_POWER) {
      expect(power).toContain(`=> "${verbs[a]}"`)
      expect(POWER_REFUSED[a]).toBe(`Can't ${verbs[a]} right now. Another session is blocking it.`)
    }
  })

  it("asks for one thing at a time, and shows a name only once it has one", () => {
    expect(login({ scenario: "idle", users: "typed" })).toMatchObject({ known: false, user: "Sign in", prompt: "Username", echo: true, state: "idle" })
    for (const scenario of GREET_SCENARIOS.filter((s) => s !== "idle")) expect(login({ scenario, users: "typed" }), scenario).toMatchObject({ known: true, user: GREET_SAMPLE.typedUser })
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
    expect(login({ scenario: "going-back" })).toMatchObject({ state: "checking", chars: 0, message: LOGIN_GOING_BACK })
    const v = greetView({ ...defaultGreet(), scenario: "going-back" })
    expect(v.messages).toEqual([{ kind: "info", text: LOGIN_GOING_BACK }])
    expect(v.hints).not.toContain(LOGIN_BUSY)
  })

  it("keeps PAM's finger text and says a back waits, without the hint to wait, in both", () => {
    const message = "Place your finger on the fingerprint reader. " + LOGIN_GOING_BACK
    expect(login({ scenario: "going-back-finger" })).toMatchObject({ state: "disabled", message })
    expect(login({ scenario: "going-back-finger" }).message).not.toContain(LOGIN_FINGER)
    const v = greetView({ ...defaultGreet(), scenario: "going-back-finger" })
    expect(v.messages).toEqual([{ kind: "info", text: message }])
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
        expect(html.includes('data-lock="avatar"'), scenario).toBe(scenario !== "idle")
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
