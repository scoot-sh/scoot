// The color an agent at work is marked in: a look's own token, that lab files
// once had as a comment.
import { describe, expect, it } from "vitest"
import { exportLook, importLook } from "../src/tokens/toml"
import { AGENT_COLOR, resolveLook } from "../src/tokens/resolve"

const PLAIN = `schema = 1
name = "a"
polarity = "dark"
[palette]
background = "#101010"
foreground = "#f0f0f0"
dim = "#808080"
accent = "#ff8000"
urgent = "#ff0000"
[fonts]
ui = "Inter"
sans = "Inter"
mono = "JetBrains Mono"
size = 10
[shape]
ring-width = 2
`
const read = (text: string) => importLook(text).look!

describe("the agent's color", () => {
  it("is scoot's own unless the look names one", () => {
    expect(resolveLook(read(PLAIN)).agent).toBe(AGENT_COLOR)
    expect(resolveLook(read(PLAIN.replace("[fonts]", 'agent = "#3f6fe0"\n[fonts]'))).agent).toBe("#3f6fe0")
  })

  it("moves out of an old lab comment, but not over what the look says", () => {
    const old = PLAIN + '# lab.agent-color = "#123456"\n'
    expect(read(old).palette.agent).toBe("#123456")
    expect(exportLook(read(old))).toContain('agent = "#123456"')
    expect(exportLook(read(old))).not.toContain("lab.agent-color")
    expect(read(old.replace("[fonts]", 'agent = "#3f6fe0"\n[fonts]')).palette.agent).toBe("#3f6fe0")
    expect(read(PLAIN + '# lab.agent-color = "blue"\n').palette.agent).toBeUndefined()
  })
})
