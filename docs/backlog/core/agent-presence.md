---
title: "Agent presence: agent cursor, ring and bar chip"
status: "open"
area: "core"
priority: "medium"
blocked: null
---

# Agent presence: agent cursor, ring and bar chip

Filed 2026-12-01. Serves **computer use** (humans can see what an agent is doing to their desktop).

## The gap

Nothing marks agent input: input injected over `scoot msg` is
indistinguishable from the user's. The lab mocks an agent cursor, an
agent-colored ring on the window it acts on and a bar chip saying what it is
doing (`lab/src/scene/Window.vue`, `bar/Bar.vue`, token `lab.agent-color`).
Gap `agent-presence` in `lab/src/fidelity.ts`.

## What to do

- While an agent session is live over IPC: an agent cursor at the last
  injected pointer position, a ring in the agent color on the window it acts
  on, and a scootbar chip with the agent's status text.
- Agent color from the look; everything disappears when the session ends or
  goes idle. Zero cost when no agent is live.
- IPC to set and query presence/status, documented under `site/.../msg/`.
- Lab and native match; the gap closes in `lab/src/fidelity.ts`.

## Not in this ticket

Permission prompts or gating of agent input.

## Status (2026-12-01)

Not started: dropped from the 2026-12-01 polish push by its 05:45 UTC
deadline, since it spans scoot (agent cursor and ring elements), scoot-ipc
(presence and status requests), scootctl and scootbar (the chip) and could
not be reviewed and merged in time. No branch. Next: design the IPC shape
first (who is an agent: a `scoot msg agent begin/status/end` session vs.
any input-injecting connection), then the compositor elements reusing the
ring strips and, once it lands, the ring-glow tables (`ring-glow`), then
the bar chip.
