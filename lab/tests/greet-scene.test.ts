// The greeter scene (src/scene/greet/) is composed from the auth kit's
// components, as the lock screen is: no placeholder widgets of its own, the
// kit's focus rings rather than the lab's generic outline, and a fidelity
// entry that names what is left rather than pending components.
import { existsSync, readFileSync } from "node:fs"
import { fileURLToPath } from "node:url"
import { describe, expect, it } from "vitest"
import { GAPS } from "../src/fidelity"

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
