import { expect, it } from "vitest"
import { SESSION, holds } from "../src/scene/session-rows"

it("finds the session's rows by name and by what else people call them", () => {
  const found = (q: string) => SESSION.filter((s) => holds(q, s.name, ...s.words)).map((s) => s.name)
  expect(found("lock")).toEqual(["Lock"])
  expect(found("log o")).toEqual(["Log out"])
  expect(found("reboot")).toEqual(["Restart"])
  expect(found("Power off")).toEqual(["Shut down"])
  expect(found("sleep")).toEqual(["Suspend"])
  expect(found("for")).toEqual([])
  expect(found("firefox")).toEqual([])
  expect(SESSION.filter((s) => !s.twice).map((s) => s.name)).toEqual(["Lock"])
})
