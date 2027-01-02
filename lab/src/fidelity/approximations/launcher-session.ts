import type { LabApproximation } from "../types"

export default {
  id: "launcher-session",
  what: "The lab's launcher lists what it finds in a fixed order: programs, windows by title, then lock, log out, suspend, restart and shut down. scootlaunch ranks them all by how well they fit, and only keeps what ends the session from being first. A first Return asks in the same words; a second one only closes the lab's panel, except for Lock, which shows the lock screen. The second Return also counts within the first 300 ms, and moving to another row does not take the question back.",
} satisfies LabApproximation
