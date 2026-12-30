// The auth kit's logic: the showcase's state setter, the backdrop math (the
// scrim, its solver and the contrast measure), the focus chain's walk, the
// stand-in PAM's timing, and the lockout text.
import { readFileSync } from "node:fs"
import { fileURLToPath } from "node:url"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import { constant, drawn, list, native } from "./native"
import { reactive } from "vue"
import { GAPS } from "../src/fidelity"
import { lockoutText, SCRIM_CAP, SCRIM_HIGH_CONTRAST } from "../src/tokens/auth"
import { contrastRatio, toHex } from "../src/tokens/color"
import { backdropAt, defaultScrim, scrimAt, scrimCss, solveScrim, worstIn, type Pixels } from "../src/scene/auth/backdrop"
import { parksOn, routeKey, stepFrom, type KeyState } from "../src/scene/auth/chain"
import { DEMO_LENGTH, useAuthDemo } from "../src/scene/auth/demo"
import { authKit, setAuthKit, type AuthKitState } from "../src/scene/auth/kit"
import { backgroundUrl } from "../src/scene/auth/sample"

const flat = (rgb: [number, number, number], w = 8, h = 8): Pixels => {
  const data = new Uint8ClampedArray(w * h * 4)
  for (let i = 0; i < w * h; i++) data.set([...rgb, 255], i * 4)
  return { width: w, height: h, data }
}

describe("setAuthKit", () => {
  it("sets what it is given and refuses a bad value without changing anything", () => {
    const before = { ...authKit }
    expect(setAuthKit({ view: "lock", state: "failed", chars: 3, layout: "de" }).ok).toBe(true)
    expect([authKit.view, authKit.state, authKit.chars, authKit.layout]).toEqual(["lock", "failed", 3, "DE"])
    const snap = { ...authKit }
    for (const bad of [
      { state: "broken" },
      { chars: -1 },
      { chars: 1.5 },
      { chars: 1e9 },
      { textScale: 3 },
      { textScale: Number.NaN },
      { layout: "<script>" },
      { time: "yesterday" },
      { message: 42 },
      { caps: "yes" },
      { nope: true },
      { view: "lock", state: "nah" },
      { picker: "list" },
      { userMenuOpen: "yes" },
    ])
      expect(setAuthKit(bad).ok, JSON.stringify(bad)).toBe(false)
    expect({ ...authKit }).toEqual(snap)
    expect(setAuthKit(null).ok).toBe(false)
    expect(setAuthKit([]).ok).toBe(false)
    expect(setAuthKit({ toString: 1 }).ok).toBe(false)
    Object.assign(authKit, before)
  })
})

describe("the backdrop", () => {
  const s = defaultScrim(true)
  it("holds the text alpha behind the column and fades to the subject's", () => {
    expect(scrimAt(0, "left", s)).toBe(s.text)
    expect(scrimAt(1, "left", s)).toBe(s.subject)
    expect(scrimAt(1, "right", s)).toBe(s.text)
    expect(scrimAt(0.5, "left", s)).toBeLessThan(s.text)
    expect(scrimAt(0.5, "left", s)).toBeGreaterThan(s.subject)
    expect(scrimAt(0.9, "center", s)).toBe(s.text)
    expect(scrimAt(0.9, "left", s, true)).toBe(SCRIM_HIGH_CONTRAST / 255)
    expect(scrimCss("#141615", "left", s)).toMatch(/^linear-gradient\(90deg/)
    expect(scrimCss("#141615", "right", s)).toMatch(/^linear-gradient\(270deg/)
  })

  it("measures text over the composite, and the solver raises the scrim until fg reads", () => {
    const base = { img: flat([255, 255, 255]), w: 100, h: 100, bg: "#141615", side: "left" as const, dark: true }
    // White wallpaper: the starting 55 % scrim leaves fg below 4.5.
    const start = worstIn({ ...base, scrim: s }, { x: 0, y: 0, w: 20, h: 20 }, "#f1efea").ratio
    expect(start).toBeLessThan(4.5)
    const r = solveScrim(base, s, { x: 0, y: 0, w: 20, h: 20 }, "#f1efea")
    expect(r.reached).toBe(true)
    expect(r.worst).toBeGreaterThanOrEqual(4.5)
    expect(r.scrim.text).toBeGreaterThan(s.text)
    expect(r.scrim.text).toBeLessThanOrEqual(SCRIM_CAP / 255)
    // Already dark: nothing to raise.
    const dark = solveScrim({ ...base, img: flat([10, 10, 10]) }, s, { x: 0, y: 0, w: 20, h: 20 }, "#f1efea")
    expect(dark.scrim.text).toBe(s.text)
    // An ink the cap cannot read takes high contrast's alpha.
    const past = solveScrim({ ...base, bg: "#000000" }, s, { x: 0, y: 0, w: 20, h: 20 }, "#949494")
    expect(past.scrim.text).toBeCloseTo(SCRIM_HIGH_CONTRAST / 255, 6)
    expect(past.reached).toBe(true)
    expect(past.scrim.full).toBeUndefined()
  })

  it("gives up the glow and the picture for a look with no contrast to spare, and no more than its own background", () => {
    const column = { x: 0, y: 0, w: 50, h: 20 }
    const glow = { x: 20, y: 10, r: 60 }
    const base = { img: flat([255, 255, 255]), w: 100, h: 100, bg: "#141615", side: "left" as const, dark: true, glow, accent: "#fd8c60" }
    const tight = solveScrim(base, s, column, "#808080")
    expect(tight.reached).toBe(true)
    expect(tight.scrim).toMatchObject({ full: true, hold: 0.5, subject: s.subject })
    expect(tight.scrim.text).toBeGreaterThan(SCRIM_HIGH_CONTRAST / 255)
    expect(scrimAt(0.5, "left", tight.scrim)).toBe(tight.scrim.text)
    expect(scrimAt(1, "left", tight.scrim)).toBe(s.subject)
    expect(scrimCss("#141615", "left", tight.scrim)).toContain(" 50%")
    const never = solveScrim(base, s, column, "#606060")
    expect(never.reached).toBe(false)
    expect(never.scrim.text).toBe(1)
    expect(never.worst).toBeCloseTo(contrastRatio("#606060", "#141615"), 5)
    // The text column on the right ends at its left edge.
    const right = solveScrim({ ...base, side: "right" }, s, { x: 40, y: 0, w: 60, h: 20 }, "#808080")
    expect(right.scrim.hold).toBe(0.6)
  })

  it("counts a translucent ink and a surface under it", () => {
    const c = { img: flat([128, 128, 128]), w: 10, h: 10, bg: "#000000", side: "center" as const, scrim: { text: 0, subject: 0 }, dark: true }
    const opaque = worstIn(c, { x: 0, y: 0, w: 10, h: 10 }, "#ffffff").ratio
    const half = worstIn(c, { x: 0, y: 0, w: 10, h: 10 }, "#ffffff", 0.5).ratio
    expect(half).toBeLessThan(opaque)
    const onFill = worstIn(c, { x: 0, y: 0, w: 10, h: 10 }, "#ffffff", 1, { color: "#000000", alpha: 1 }).ratio
    expect(onFill).toBeCloseTo(contrastRatio("#ffffff", "#000000"), 5)
    // A zero-sized rect still samples, and pixels outside the image clamp.
    expect(worstIn(c, { x: -50, y: 500, w: 0, h: 0 }, "#ffffff").ratio).toBeGreaterThan(1)
    // The glow, at both ends of its dither; past its edge there is none.
    const lit = { ...c, glow: { x: 5, y: 5, r: 4 }, accent: "#ff0000" }
    expect(backdropAt(lit, 5, 5)).toEqual([[153, 102, 102], [154, 103, 103]])
    expect(backdropAt(lit, 5, 9)).toEqual([[128, 128, 128]])
  })

  it("reads over every dot of the glow's dither, as the native bake does", () => {
    // Found by night: with the darkest dots alone the native solver stopped a step early, and pixels between had 4.43:1.
    const c = { w: 1000, h: 800, bg: "#464646", side: "center" as const, dark: true, accent: "#3aa589", glow: { x: 500, y: 256, r: 449 } }
    let lit = 0
    for (let v = 0; v < 256; v++) {
      const over = { ...c, img: flat([v, v, v]) }
      const { scrim } = solveScrim(over, defaultScrim(true), { x: 496, y: 252, w: 8, h: 8 }, "#d8d8d8")
      if (scrim.full) continue
      lit++
      for (const [r, g, b] of backdropAt({ ...over, scrim }, 498, 254)) expect(contrastRatio("#d8d8d8", toHex({ r, g, b })), `grey ${v}`).toBeGreaterThanOrEqual(4.5)
    }
    expect(lit).toBeGreaterThan(100)
  })

  it("reads the picture's url from a paint style", () => {
    expect(backgroundUrl({ backgroundImage: 'url("blob:x/1")' })).toBe("blob:x/1")
    expect(backgroundUrl({ background: "url(a.webp) center/cover" })).toBe("a.webp")
    expect(backgroundUrl({ background: "#000" })).toBeNull()
  })
})

describe("the focus chain", () => {
  const els = ["a", "b", "c"].map((id) => ({ id, contains: (o: unknown) => o === id }) as unknown as HTMLElement)
  it("walks both ways and wraps", () => {
    expect(stepFrom(els, els[0]!, 1)).toBe(els[1])
    expect(stepFrom(els, els[2]!, 1)).toBe(els[0])
    expect(stepFrom(els, els[0]!, -1)).toBe(els[2])
    expect(stepFrom(els, null, 1)).toBe(els[0])
    expect(stepFrom(els, null, -1)).toBe(els[2])
    expect(stepFrom([], null, 1)).toBeNull()
  })

  it("walks on from a field parked in a lockout, not from the top", () => {
    // Document order: picker, field (off, so not a member), chip, power.
    const order = ["picker", "field", "chip", "power"]
    const node = (id: string) =>
      ({
        id,
        contains: (o: { id?: string } | null) => o?.id === id,
        compareDocumentPosition: (o: { id: string }) => (order.indexOf(o.id) > order.indexOf(id) ? 4 : 2),
      }) as unknown as HTMLElement
    const [picker, field, chip, power] = order.map(node)
    const members = [picker!, chip!, power!]
    expect(stepFrom(members, field!, 1)).toBe(chip)
    expect(stepFrom(members, field!, -1)).toBe(picker)
    // Parked after the last member: wraps to the first (or from before the first, the last).
    expect(stepFrom([picker!], field!, 1)).toBe(picker)
    expect(stepFrom([chip!], field!, -1)).toBe(chip)
  })
})

describe("the focus chain's key routing (twin of AuthChain::key)", () => {
  const at = (over: Partial<KeyState>): KeyState => ({
    key: "a",
    shift: false,
    ctrl: false,
    alt: false,
    meta: false,
    onField: false,
    inInput: false,
    onPicker: false,
    parked: false,
    fieldLive: true,
    canType: true,
    ...over,
  })

  it("Escape off the field backs out to it while it is live", () => {
    expect(routeKey(at({ key: "Escape" }))).toEqual({ kind: "field" })
    expect(routeKey(at({ key: "Escape", inInput: true }))).toEqual({ kind: "field" })
  })

  it("Escape off the field during a lockout leaves focus where it is", () => {
    expect(routeKey(at({ key: "Escape", fieldLive: false }))).toEqual({ kind: "ignore" })
    expect(routeKey(at({ key: "Escape", fieldLive: false, inInput: true }))).toEqual({ kind: "ignore" })
  })

  it("Escape on the field is the field's, live or not", () => {
    for (const fieldLive of [true, false]) expect(routeKey(at({ key: "Escape", onField: true, fieldLive }))).toEqual({ kind: "control" })
  })

  it("typing off the field moves to it only when it is live and the screen can type, and otherwise goes nowhere", () => {
    expect(routeKey(at({ key: "h" }))).toEqual({ kind: "type" })
    expect(routeKey(at({ key: "h", fieldLive: false }))).toEqual({ kind: "ignore" })
    expect(routeKey(at({ key: "h", canType: false }))).toEqual({ kind: "ignore" })
    expect(routeKey(at({ key: "h", fieldLive: false, canType: false }))).toEqual({ kind: "ignore" })
    expect(routeKey(at({ key: "h", inInput: true }))).toEqual({ kind: "control" })
    for (const over of [{ key: " " }, { key: "Enter" }, { ctrl: true }, { alt: true }, { meta: true }])
      expect(routeKey(at(over))).toEqual({ kind: "control" })
  })

  it("every printable key in the user picker's open menu is the menu's, as natively: a digit or punctuation never moves to the field", () => {
    for (const fieldLive of [true, false])
      for (const canType of [true, false])
        for (const key of ["h", "7", "0", ".", "-", "é"])
          expect(routeKey(at({ key, onPicker: true, fieldLive, canType })), `${key}, field live: ${fieldLive}, can type: ${canType}`).toEqual({ kind: "control" })
    // Off the open menu a key moves to the field and types (a power button, the session chip, the closed user row): a password typed on the row is never taken for a person.
    for (const key of ["7", "h", "u", "n"]) expect(routeKey(at({ key }))).toEqual({ kind: "type" })
    // On the picker, Tab still walks, Escape still backs out, and a parked screen still ignores.
    expect(routeKey(at({ key: "Tab", onPicker: true }))).toEqual({ kind: "step", delta: 1 })
    expect(routeKey(at({ key: "Escape", onPicker: true }))).toEqual({ kind: "field" })
    expect(routeKey(at({ key: "7", onPicker: true, parked: true }))).toEqual({ kind: "ignore" })
  })

  it("focus parked on a control that went off ignores every key but Tab", () => {
    for (const fieldLive of [true, false])
      for (const key of ["h", " ", "Enter", "Escape", "ArrowUp", "ArrowDown", "Backspace"])
        expect(routeKey(at({ key, parked: true, fieldLive })), `${key}, field live: ${fieldLive}`).toEqual({ kind: "ignore" })
    expect(routeKey(at({ key: "Tab", parked: true }))).toEqual({ kind: "step", delta: 1 })
    expect(routeKey(at({ key: "Tab", shift: true, parked: true }))).toEqual({ kind: "step", delta: -1 })
  })

  it("Tab walks from anywhere, and Ctrl, Alt or Meta with it is not a walk", () => {
    for (const where of [{}, { onField: true }, { inInput: true }, { fieldLive: false }])
      expect(routeKey(at({ key: "Tab", ...where }))).toEqual({ kind: "step", delta: 1 })
    for (const mod of [{ ctrl: true }, { alt: true }, { meta: true }]) expect(routeKey(at({ key: "Tab", ...mod }))).toEqual({ kind: "control" })
  })

  it("a chain control that loses focus to nothing because it went off parks; anything else does not", () => {
    const control = (chain = true) => ({ hasAttribute: (n: string) => chain && n === "data-chain" }) as unknown as HTMLElement
    const off = control()
    const live = control()
    expect(parksOn(off, null, [live])).toBe(true)
    // Still a member (focus left by a click on nothing): not parked.
    expect(parksOn(live, null, [live])).toBe(false)
    // Focus went somewhere: not parked.
    expect(parksOn(off, live, [live])).toBe(false)
    // Not a chain control (the field's inner input, a menu row).
    expect(parksOn(control(false), null, [live])).toBe(false)
    expect(parksOn(null, null, [live])).toBe(false)
  })
})

describe("the stand-in PAM", () => {
  let kit: AuthKitState
  beforeEach(() => {
    vi.useFakeTimers()
    kit = reactive({ ...authKit, state: "idle", chars: 0, message: null }) as AuthKitState
  })
  afterEach(() => vi.useRealTimers())

  it("counts keys, ignores an empty Enter, fails a wrong length and keeps keys typed while it checks", () => {
    const d = useAuthDemo(kit)
    d.submit()
    expect(kit.state).toBe("idle")
    d.type(3)
    expect([kit.state, kit.chars]).toEqual(["typing", 3])
    d.submit()
    expect(kit.state).toBe("checking")
    d.type(2)
    d.erase()
    expect(kit.chars).toBe(3)
    vi.advanceTimersByTime(5000)
    expect([kit.state, kit.chars]).toEqual(["failed", 2])
    d.type(1)
    expect(kit.state).toBe("typing")
    d.dispose()
  })

  it("passes the demo length and locks out after three failures", () => {
    const d = useAuthDemo(kit)
    d.type(DEMO_LENGTH)
    d.submit()
    vi.advanceTimersByTime(5000)
    expect([kit.state, kit.chars]).toEqual(["idle", 0])
    for (let i = 0; i < 3; i++) {
      d.type(1)
      d.submit()
      vi.advanceTimersByTime(5000)
    }
    expect(kit.state).toBe("lockout")
    d.type(1)
    expect(kit.chars).toBe(0)
    d.lockoutOver()
    expect(kit.state).toBe("idle")
  })
})

describe("the auth kit's fidelity entries", () => {
  it("lists one gap per component, each on the lock or greeter", () => {
    const ids = GAPS.map((g) => g.id as string).filter((id) => id.startsWith("auth-"))
    // The Caps Lock mark and the layout chip are drawn natively (scootui's FieldPainter), and so
    // are the text and icon buttons (ButtonPainter, IconButtonPainter); what they leave is
    // auth-button-tweens, and auth-focus-ring is down to the field's bloom.
    // The clock and the message line are native too (ClockPainter, MessagePainter), and so are
    // both pickers (UserPickerPainter, SessionPickerPainter); auth-picker-motion is what they leave.
    // The power row and its confirm are native (PowerActions, PowerPainter); auth-power-actions is
    // down to the cross-fade and where a Tab out of the confirm lands.
    for (const gone of ["auth-caps-indicator", "auth-layout-chip", "auth-button", "auth-icon-button", "auth-clock", "auth-message-line", "auth-user-picker", "auth-session-picker"]) expect(ids).not.toContain(gone)
    for (const want of ["auth-password-field", "auth-button-tweens", "auth-focus-ring", "auth-avatar", "auth-picker-motion", "auth-power-actions"])
      expect(ids).toContain(want)
  })
})

describe("lockoutText", () => {
  it("speaks minutes, then seconds, then lets go", () => {
    expect(lockoutText(600)).toBe("Too many attempts. Try again in 10 minutes.")
    expect(lockoutText(61)).toBe("Too many attempts. Try again in 2 minutes.")
    expect(lockoutText(60)).toBe("Too many attempts. Try again in 1 minute.")
    expect(lockoutText(1)).toBe("Too many attempts. Try again in 1 second.")
    expect(lockoutText(0)).toBe("You can try again now.")
    expect(lockoutText(Number.NaN)).toBe("You can try again now.")
  })
})

describe("avatar colors", () => {
  it("never land in the yellow-olive band and always read 4.5:1 on both default looks", async () => {
    const { avatarColor, AVATAR_HUES } = await import("../src/scene/auth/avatar-color")
    for (const h of AVATAR_HUES) expect(h < 65 || h > 135, `hue ${h}`).toBe(true)
    const names = ["alex", "ada", "grace", "kenji", "noor", "sam", "sam2", "lin", "tomas", "", "  ", "é", "x".repeat(300)]
    for (const [dark, bg, fg] of [
      [true, "#141615", "#f1efea"],
      [false, "#f7f2ea", "#1d2433"],
    ] as const)
      for (const n of names) {
        const c = avatarColor(n, dark, bg, fg)
        expect(contrastRatio(c.ink, c.fill), `${n} on ${bg}`).toBeGreaterThanOrEqual(4.5)
      }
  })
})

describe("the user picker's rows (twin of UserPicker::set_users)", () => {
  it("shows the login under look-alike names, and a name that draws nothing as its login", async () => {
    const { userRows } = await import("../src/scene/auth/user-rows")
    const rows = userRows([
      { user: "sam", name: "Sam Okafor" },
      { user: "sam2", name: "SAM\u200d OKAFOR" },
      { user: "ada", name: "Ada Lovelace" },
      { user: "bob", name: "\u3164\u200b" },
    ])
    expect(rows).toEqual([
      { user: "sam", title: "Sam Okafor", sub: "sam", cut: "sam" },
      { user: "sam2", title: "SAM\u200d OKAFOR", sub: "sam2", cut: "sam2" },
      { user: "ada", title: "Ada Lovelace", sub: "", cut: "" },
      { user: "bob", title: "bob", sub: "", cut: "" },
    ])
  })
  it("catches a name that looks like another user's login, or like Other…", async () => {
    const { userRows } = await import("../src/scene/auth/user-rows")
    for (const spoof of ["admin", "Ad\u200bmin", "ADMIN"]) {
      const rows = userRows([
        { user: "admin", name: "" },
        { user: "mallory", name: spoof },
      ])
      expect(rows.map((r) => r.sub), spoof).toEqual(["admin", "mallory"])
    }
    expect(userRows([{ user: "eve", name: "OTHER\u2026" }])[0]!.sub).toBe("eve")
  })
})

describe("the user picker's rows: titles and logins share one clash map", () => {
  const read = (rel: string) => readFileSync(fileURLToPath(new URL(rel, import.meta.url)), "utf8")
  it("holds the shared fixture UserPicker::set_users reads", async () => {
    const { pickerList, userRows } = await import("../src/scene/auth/user-rows")
    const cases = (JSON.parse(read("./fixtures/user-rows.json")) as { cases: { name: string; users: [string, string][]; expected: string[][] | null }[] }).cases
    expect(cases.length).toBeGreaterThanOrEqual(12)
    for (const k of cases) {
      const list = k.users.map(([user, name]) => ({ user, name }))
      // null: two rows would draw alike, so the picker is typed.
      if (k.expected === null) {
        expect(pickerList(list), k.name).toBeNull()
        continue
      }
      expect(pickerList(list), k.name).not.toBeNull()
      const rows = userRows(list)
      // [title, login line, cut line]; a row of two cuts to its line.
      expect(
        rows.map((r) => [r.title, r.sub, r.cut]),
        k.name,
      ).toEqual(k.expected.map(([title, sub, cut]) => [title, sub, cut ?? sub]))
    }
  })
  it("bounds a 10 kB hostile login's line, with the ellipsis", async () => {
    const { userRows } = await import("../src/scene/auth/user-rows")
    const rows = userRows([
      { user: "x", name: "" },
      { user: "a".repeat(10_000), name: "x" },
      { user: "\u200b".repeat(3_400), name: "" },
    ])
    expect(rows[1]!.sub.endsWith("…")).toBe(true)
    expect(new TextEncoder().encode(rows[1]!.sub).length).toBeLessThanOrEqual(128)
    expect(rows[2]!.title.startsWith("\u2039U+200B\u203a")).toBe(true)
  })
  it("draws the chosen user's login line on the closed row, as the menu row does", async () => {
    const { computed, createSSRApp, defineComponent, h } = await import("vue")
    const { renderToString } = await import("vue/server-renderer")
    const { default: UserPicker } = await import("../src/scene/auth/UserPicker.vue")
    const { provideTheme, themeFor } = await import("../src/scene/theme")
    const { provideAuthTheme } = await import("../src/scene/auth/theme")
    const users = [
      { user: "admin", name: "Administrator" },
      { user: "mallory", name: "admin" },
      { user: "ada", name: "Ada" },
    ]
    const closedRow = async (selected: string) => {
      // The auth theme reads the desktop's, so it is provided a level down.
      const Kit = defineComponent({
        setup() {
          provideAuthTheme(() => ({}))
          return () => h(UserPicker, { users, selected, mode: "menu" })
        },
      })
      const Host = defineComponent({
        setup() {
          const theme = themeFor("a")
          provideTheme(computed(() => theme.value!))
          return () => h(Kit)
        },
      })
      const html = await renderToString(createSSRApp(Host))
      return /<button[^>]*class="who"[\s\S]*?<\/button>/.exec(html)?.[0] ?? ""
    }
    const flagged = await closedRow("mallory")
    expect(flagged).toMatch(/<span class="sub"[^>]*>mallory<\/span>/)
    expect(await closedRow("ada")).not.toMatch(/class="sub"/)
  })
  it("offers the typed name instead of a menu whose rows would draw alike", async () => {
    const { computed, createSSRApp, defineComponent, h } = await import("vue")
    const { renderToString } = await import("vue/server-renderer")
    const { default: UserPicker } = await import("../src/scene/auth/UserPicker.vue")
    const { provideTheme, themeFor } = await import("../src/scene/theme")
    const { provideAuthTheme } = await import("../src/scene/auth/theme")
    const marks = ["\u200b", "\u200c"]
    const alike = marks.flatMap((a) => marks.map((b) => ({ user: "\u200b".repeat(8) + a + b, name: "Same" })))
    const render = async (users: { user: string; name: string }[]) => {
      const Kit = defineComponent({
        setup() {
          provideAuthTheme(() => ({}))
          return () => h(UserPicker, { users, selected: users[0]!.user, mode: "menu" })
        },
      })
      const Host = defineComponent({
        setup() {
          const theme = themeFor("a")
          provideTheme(computed(() => theme.value!))
          return () => h(Kit)
        },
      })
      return renderToString(createSSRApp(Host))
    }
    const held = await render(alike)
    expect(held).toMatch(/class="name-input"/)
    expect(held).not.toMatch(/class="who"/)
    const apart = await render(alike.slice(0, 2))
    expect(apart).toMatch(/class="who"/)
  })
  it("marks the menu row and the avatar row as the user picker, which the focus chain reads to keep every printable key there; the typed name is an entry, not the picker", async () => {
    const { computed, createSSRApp, defineComponent, h } = await import("vue")
    const { renderToString } = await import("vue/server-renderer")
    const { default: UserPicker } = await import("../src/scene/auth/UserPicker.vue")
    const { provideTheme, themeFor } = await import("../src/scene/theme")
    const { provideAuthTheme } = await import("../src/scene/auth/theme")
    const users = [
      { user: "alex", name: "Alex Rivera" },
      { user: "ada", name: "Ada Lovelace" },
    ]
    const render = async (mode: "typed" | "menu" | "avatars") => {
      const Kit = defineComponent({
        setup() {
          provideAuthTheme(() => ({}))
          return () => h(UserPicker, { users, selected: "alex", mode })
        },
      })
      const Host = defineComponent({
        setup() {
          const theme = themeFor("a")
          provideTheme(computed(() => theme.value!))
          return () => h(Kit)
        },
      })
      return renderToString(createSSRApp(Host))
    }
    // The focusable stop in each mode: the menu's combobox row, the avatar row's listbox, the typed name's input.
    const stop = (html: string, re: RegExp) => re.exec(html)?.[0] ?? ""
    const menu = stop(await render("menu"), /<button[^>]*class="who"[^>]*>/)
    const avatars = stop(await render("avatars"), /<div[^>]*class="faces"[^>]*>/)
    const typed = stop(await render("typed"), /<input[^>]*class="name-input"[^>]*>/)
    for (const [name, tag] of [["menu", menu], ["avatars", avatars], ["typed", typed]])
      expect(tag, `${name} renders its focusable stop`).toMatch(/data-chain/)
    expect(menu).toMatch(/data-user-picker/)
    expect(avatars).toMatch(/data-user-picker/)
    expect(typed).not.toMatch(/data-user-picker/)
  })
})

describe("the avatar table natively", () => {
  it("is blood/scootui/draw/avatar.blood's: the same hues, chroma and colors", async () => {
    const { avatarColor, AVATAR_HUES, AVATAR_CHROMA } = await import("../src/scene/auth/avatar-color")
    const avatar = "scootui/draw/avatar.blood"
    expect(list(avatar, "HUES").map(Number)).toEqual([...AVATAR_HUES])
    expect(drawn(avatar, "scootkit.hue.oklch(l, #, a.hue.to_f64())")).toBe(AVATAR_CHROMA)
    // The colors blood/scootui/draw/avatar_tests.blood pins.
    const tests = native("scootui/draw/avatar_tests.blood")
    const afterglow = ["#141615", "#f1efea"] as const
    for (const [user, fill] of [["alex", "#45cab1"], ["Ada", "#c89bea"], ["grace", "#55bef0"], ["noor", "#e791c2"], ["", "#c89bea"], ["x".repeat(300), "#f49286"]] as const) {
      expect(avatarColor(user, true, ...afterglow).fill, user).toBe(fill)
      expect(tests, fill).toContain(`"${fill}"`)
    }
  })
  it("cuts the row name where the login screen's list of people does", async () => {
    const { USER_NAME_MAX } = await import("../src/tokens/auth")
    const row = "scoot-greet/people_row.blood"
    expect(USER_NAME_MAX).toBe(256)
    expect(constant(row, "NAME_ROOM")).toBe(USER_NAME_MAX)
    expect(native(row)).toContain("wide = std.num.min(wide, p.px(NAME_ROOM))")
    // Beside the name: the picture, the chevron, three gaps and the pads.
    expect([constant(row, "GAP"), drawn(row, "let (pad, d) = (p.px(#), p.px(40))"), drawn(row, "w: pad + d + 3 * p.px(GAP) + wide + p.px(#)")]).toEqual([12, 4, 16])
  })
})

describe("the auth kit in the fidelity gate", () => {
  it("draws every auth-* gap while its surface shows, none in native mode", async () => {
    const { drawnGaps, state, AUTH_GAPS } = await import("../src/state")
    const { GAP_BY_ID } = await import("../src/fidelity")
    const before = state.surfaces.authkit
    const auth = () => drawnGaps(state.look, "aspirational").filter((id) => id.startsWith("auth-"))
    try {
      state.surfaces.authkit = true
      expect(AUTH_GAPS).toEqual(expect.arrayContaining(["auth-backdrop", "auth-access-settings", "auth-password-field"]))
      expect(auth()).toEqual(AUTH_GAPS.filter((id) => GAP_BY_ID.get(id)?.rendered))
      expect(drawnGaps(state.look, "native")).toEqual([])
      state.surfaces.authkit = false
      expect(auth()).toEqual([])
    } finally {
      state.surfaces.authkit = before
    }
  })
})
