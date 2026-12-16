import type { LabApproximation } from "../types"

export default {
  id: "greeter-sample-world",
  what: "The greeter's users, sessions, keymap groups, time and date are fixed samples (src/greet.ts GREET_SAMPLE) so captures are reproducible; natively they come from greet.toml's users, the wayland-sessions directories, the compositor's keymap and the clock.",
} satisfies LabApproximation
