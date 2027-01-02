import { expect, it } from "vitest"
import { filesFor } from "../src/scene/files"

it("finds files from two letters on, each word in one piece", () => {
  const found = (q: string) => filesFor(q).map((f) => f.name)
  expect(found("f")).toEqual([])
  expect(found("fo")).toEqual(["Forest walk.jpg", "Form 1040.pdf"])
  expect(found("1040 form")).toEqual(["Form 1040.pdf"])
  expect(found("frm")).toEqual([])
  expect(found("  ")).toEqual([])
})
