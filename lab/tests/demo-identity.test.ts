// The lab is published and its scene lands in promo and review
// screenshots, so its demo windows must not show a real person's name.
// The fastfetch window's user@host line greets a generic user on NixOS
// (the OS stays true to what scoot's promos run). Any other user@host or
// address the scene's sources write must use a generic user too. The
// lab's tests run without a DOM, so these read the sources.
import { readdirSync, readFileSync } from "node:fs"
import { join, relative } from "node:path"
import { fileURLToPath } from "node:url"
import { describe, expect, it } from "vitest"

const SRC = fileURLToPath(new URL("../src", import.meta.url))
const GENERIC_USERS = new Set(["you", "user", "guest", "demo"])

const read = (path: string) => readFileSync(join(SRC, path), "utf8")

function sources(dir: string): string[] {
  return readdirSync(dir, { withFileTypes: true }).flatMap((e) => {
    const path = join(dir, e.name)
    if (e.isDirectory()) return sources(path)
    return /\.(vue|ts|js|json|html|css)$/.test(e.name) ? [path] : []
  })
}

// "name@host" in plain text, or split over markup as fastfetch's line is:
// `<b ...>name</b>@<b ...>host</b>`. A host starts with a letter, so the
// tokens' `fg@8` and `bg@0.5` weights are not addresses.
const PLAIN = /(?<![\w@/.-])([A-Za-z_][\w.-]*)@([A-Za-z][\w-]*)/g
const MARKUP = />\s*([^<>\s]+)\s*<\/[a-z]+>\s*@\s*<[a-z][^>]*>\s*([^<>\s]+)\s*</g

function users(text: string): { user: string; host: string }[] {
  return [...text.matchAll(PLAIN), ...text.matchAll(MARKUP)].map((m) => ({ user: m[1]!, host: m[2]! }))
}

describe("the demo identity", () => {
  it("greets a generic user on NixOS in the fastfetch window", () => {
    const sfc = read("scene/clients/Terminal.vue")
    const block = sfc.slice(sfc.indexOf("kind === 'fastfetch'"), sfc.indexOf("kind === 'gitlog'"))
    const found = users(block)
    expect(found).toEqual([{ user: "you", host: "nixos" }])
    expect(sfc).toMatch(/\["OS", "NixOS /)
  })

  it("finds the user@host line however it is marked up", () => {
    expect(users(`<b style="color: var(--c4)">someone</b>@<b style="color: var(--c4)">nixos</b>`)).toEqual([{ user: "someone", host: "nixos" }])
    expect(users("someone@nixos ~ ❯")).toEqual([{ user: "someone", host: "nixos" }])
    expect(users("fg@8 bg@0.5 @fontsource/inter")).toEqual([])
  })

  it("writes no user@host or address with a user that isn't generic", () => {
    const offenders = sources(SRC).flatMap((path) =>
      users(readFileSync(path, "utf8"))
        .filter(({ user }) => !GENERIC_USERS.has(user.toLowerCase()))
        .map(({ user, host }) => `${relative(SRC, path)}: ${user}@${host}`),
    )
    expect(offenders).toEqual([])
  })
})
