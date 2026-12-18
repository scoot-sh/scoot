// scootgreet's login screen as it ships: the lock screen's card, asking for
// one thing at a time (crates/scootgreet/src/screen/flow.rs). What each
// scenario of the mock puts on that card. Pure, so the tests pin it against
// the strings in the crate.

import { GREET_SAMPLE, type GreetState } from "../../greet"
import { lockoutText } from "../../tokens/auth"
import { boundText, BOUNDS, GREET_MAX_MESSAGES } from "../auth/text"
import { SAMPLE_CHECKING_MS, type LockModel } from "../lock/options"

/** The card's title until it names someone. */
export const LOGIN_TITLE = "Sign in"
export const LOGIN_FAILED = "Wrong username or password. Try again."
export const LOGIN_BUSY = "Signing in…"
/** After a message that asks for a finger. */
export const LOGIN_FINGER = "Or wait to type your password."

/** What the lock screen's card needs to be the login screen's. */
export interface LoginScreen extends LockModel {
  /** Whether the card names someone: no avatar while it asks who. */
  known: boolean
  prompt: string
  /** A prompt that shows its answer: the username, a one-time code. */
  echo: boolean
  text: string
  busyText: string
}

/** What `s` shows on the native login screen's card. It has no user list or session menu, so those settings change nothing; the power row is Greeter.vue's, in the card's corner slot. */
export function loginScreen(s: GreetState): LoginScreen {
  const base: LoginScreen = {
    variant: "editorial",
    state: "idle",
    chars: 0,
    message: null,
    caps: s.caps,
    layout: GREET_SAMPLE.layouts.length > 1 ? GREET_SAMPLE.layouts[0].short : null,
    lockoutSeconds: s.lockoutSeconds,
    checkingMs: SAMPLE_CHECKING_MS,
    output: "focused",
    user: GREET_SAMPLE.typedUser,
    login: GREET_SAMPLE.typedUser,
    picture: false,
    known: true,
    prompt: "Password",
    echo: false,
    text: "",
    busyText: LOGIN_BUSY,
  }
  // The newest messages, joined: the row holds two lines (flow.rs `compose`).
  const notes = (all: readonly string[]) => all.slice(-GREET_MAX_MESSAGES).map((m) => boundText(m, BOUNDS.greeterMessage)).filter(Boolean).join(" ") || null
  switch (s.scenario) {
    case "idle":
      return { ...base, known: false, user: LOGIN_TITLE, login: "", prompt: "Username", echo: true }
    case "typing":
      return { ...base, state: "typing", chars: GREET_SAMPLE.typed }
    case "checking":
      // The answer is wiped as it is sent, so no dots (the lock keeps its).
      return { ...base, state: "checking" }
    case "failed":
      return { ...base, state: "failed", message: LOGIN_FAILED }
    case "lockout":
      return s.lockoutSeconds > 0 ? { ...base, state: "lockout" } : { ...base, message: lockoutText(0) }
    case "info":
      return { ...base, message: notes(s.pam ?? [GREET_SAMPLE.info]) }
    case "otp":
      return { ...base, state: "typing", prompt: "Verification code", echo: true, text: GREET_SAMPLE.otpTyped, chars: [...GREET_SAMPLE.otpTyped].length }
    case "expired":
      return { ...base, state: "typing", prompt: "Retype new password", chars: 4, message: notes([GREET_SAMPLE.expired]) }
    case "fingerprint":
      return { ...base, state: "disabled", message: `${notes([GREET_SAMPLE.finger])}. ${LOGIN_FINGER}` }
  }
}
