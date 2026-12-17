import type { LabApproximation } from "../types"

export default {
  id: "greeter-sample-world",
  what: "The greeter's users, sessions, keymap groups, time and date are fixed samples (src/greet.ts GREET_SAMPLE) so captures are reproducible; natively the name is what is typed, the session is greet.toml's, the layout is the compositor's keymap's (its chip says the layout's own short name, US where the sample says EN) and the time is the clock's, in the hour cycle of the greeter's locale. What the native screen says when the login service goes away, breaks off or stops answering (crates/scootgreet/src/screen/flow.rs) has no scenario here.",
} satisfies LabApproximation
