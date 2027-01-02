// Work that goes on: a ring where the bar shows it, a card where it does not.
import { beforeEach, describe, expect, it } from "vitest"
import { activities, barShowsActivities, initial, ringRow } from "../src/scene/activities"
import { state } from "../src/state"

const placed = { left: [], center: ["activities"], right: [] }
const bare = { left: [], center: [], right: ["clock"] }

describe("activities", () => {
  beforeEach(() => {
    state.surfaces.bar = true
    state.surfaces.activities = false
    state.surfaces.notifications = false
    state.barLayout = "example"
  })

  it("are in a bar that is there and has the module", () => {
    expect(barShowsActivities(placed)).toBe(true)
    expect(barShowsActivities(bare)).toBe(false)
    state.surfaces.bar = false
    expect(barShowsActivities(placed)).toBe(false)
  })

  it("are the samples' build while it goes on, or all samples", () => {
    expect(activities()).toEqual([])
    state.surfaces.notifications = true
    state.notifyCount = 3
    expect(activities().map((a) => a.app)).toEqual(["foot"])
    state.notifyCount = 4
    expect(activities()).toEqual([])
    state.notifyCount = 3
    state.surfaces.activities = true
    expect(activities().length).toBe(3)
  })

  it("measure as scootbar's do (activities.blood Row.of)", () => {
    expect(ringRow(13, 30)).toEqual({ side: 20, gap: 6, stroke: 2, letter: 13 * 0.64, number: 13 * 0.85 })
    expect(ringRow(40, 24).side).toBe(24)
  })

  it("have the app's first letter or digit", () => {
    expect(["files", " (x)", "7zip", "élan", "", "--"].map(initial)).toEqual(["F", "X", "7", "É", "•", "•"])
  })
})
