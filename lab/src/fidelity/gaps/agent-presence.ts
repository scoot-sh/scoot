import type { GapEffect } from "../types"

export default {
  id: "agent-presence",
  title: "Agent presence (scoot signature)",
  description:
    "While an AI agent drives the desktop over scoot's IPC: a second cursor and a ring in the agent color on the window it acts on, and a bar chip saying what it is doing. Nothing marks agent input today.",
  cost: "cheap",
  cheaperPath:
    "The agent cursor is one more small cursor element; the agent ring reuses the focus-ring strips in another color; the chip is a bar module fed by the IPC session. All appear only while an agent session is live.",
  tokens: ["lab.agent-color"],
  surfaces: ["windows", "bar"],
  rendered: true,
} satisfies GapEffect
