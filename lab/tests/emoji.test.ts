import { expect, it } from "vitest"
import { EMOJI, emojiFor } from "../src/scene/emoji"

it("finds emoji after a colon, each word in the name or in the other words", () => {
  const found = (q: string) => emojiFor(q).map((e) => e.emoji)
  expect(found(":party")).toEqual(["🥳", "🎂", "🎈", "🎉"])
  expect(found(": love red")).toEqual(["❤️"])
  expect(found(":")).toHaveLength(EMOJI.length)
  expect(found(":zzz")).toEqual([])
  expect(found("party")).toEqual([])
})
