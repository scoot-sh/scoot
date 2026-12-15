// The Look tab's kept-license note sits with the wallpaper fields, and the
// `license` field it is about sits further down under About: the note's
// "Edit license" button takes the user there (focusLicenseField). The
// lab's tests run without a DOM, so the field is a fake that records what
// was asked of it.
import { describe, expect, it } from "vitest"
import { focusLicenseField } from "../src/editor/license-field"

function fakeRoot(withField: boolean) {
  const calls: string[] = []
  const asked: string[] = []
  const field = {
    scrollIntoView: (o?: ScrollIntoViewOptions) => void calls.push(`scroll:${o?.block ?? ""}`),
    focus: (o?: FocusOptions) => void calls.push(`focus:${o?.preventScroll ? "still" : "scroll"}`),
  }
  const root = {
    querySelector: (sel: string) => {
      asked.push(sel)
      return withField && sel === '[aria-label="license"]' ? field : null
    },
  }
  return { root: root as unknown as ParentNode, calls, asked }
}

describe("the kept-license note's Edit license button", () => {
  it("scrolls the license field into view and focuses it", () => {
    const { root, calls } = fakeRoot(true)
    expect(focusLicenseField(root)).toBe(true)
    expect(calls).toEqual(["scroll:center", "focus:still"])
  })

  it("asks for the field by its name, the token's path", () => {
    const { root, asked } = fakeRoot(true)
    focusLicenseField(root)
    expect(asked).toEqual(['[aria-label="license"]'])
  })

  it("does nothing, and says so, when there is no license field or no panel", () => {
    const { root, calls } = fakeRoot(false)
    expect(focusLicenseField(root)).toBe(false)
    expect(calls).toEqual([])
    expect(focusLicenseField(null)).toBe(false)
  })
})
