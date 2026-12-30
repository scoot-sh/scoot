// scootgreet's login screen as it ships: the lock screen's card, asking for
// one thing at a time (src/scoot-greet/flow.blood). What each
// scenario of the mock puts on that card. Pure, so the tests pin it against
// the strings in the crate.

import { GOING_BACK_TEXT, GREET_SAMPLE, type GreetState } from "../../greet"
import { OTHER_USER } from "../auth/types"
import { lockoutText } from "../../tokens/auth"
import { boundText, BOUNDS, GREET_MAX_MESSAGES } from "../auth/text"
import { SAMPLE_CHECKING_MS, type LockModel } from "../lock/options"

/** The card's title until it names someone. */
export const LOGIN_TITLE = "Sign in"
export const LOGIN_FAILED = "Wrong username or password. Try again."
/** A refusal for someone the screen named itself: the account is known to be there. */
export const LOGIN_FAILED_KNOWN = "That password didn't work. Try again."
export const LOGIN_BUSY = "Signing in…"
/** After a message that asks for a finger. */
export const LOGIN_FINGER = "Or wait to type your password."
/** Another person picked, or none (Shift+Tab, Escape), while PAM checks: in place of the busy line until PAM answers. */
export const LOGIN_GOING_BACK = GOING_BACK_TEXT

/** What the lock screen's card needs to be the login screen's. */
export interface LoginScreen extends LockModel {
  /** Whether the card names someone: no avatar while it asks who. */
  known: boolean
  /**
   * The card's user row lists the people (two or more listed): it names who
   * signs in, or "Other…", in place of the avatar and the name, and its
   * menu opens under it (src/scoot-greet/people_row.blood).
   */
  listed: boolean
  prompt: string
  /** A prompt that shows its answer: the username, a one-time code. */
  echo: boolean
  text: string
  busyText: string
}

/**
 * What `s` shows on the native login screen. With a list, the card's user
 * row (Greeter.vue's, in the card's who slot) names the chosen person, whose
 * password is asked at once, or "Other…", which asks for a typed name; the
 * session chip leads the power row in the corner slot. No list is a typed
 * name.
 */
export function loginScreen(s: GreetState): LoginScreen {
  // As greetView: a login that is not listed is the first listed one.
  const picked = s.users === "list" && s.user !== OTHER_USER ? (GREET_SAMPLE.users.find((u) => u.name === s.user) ?? GREET_SAMPLE.users[0]) : undefined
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
    user: picked ? picked.full || picked.name : GREET_SAMPLE.typedUser,
    login: picked ? picked.name : GREET_SAMPLE.typedUser,
    picture: false,
    known: true,
    listed: s.users === "list",
    prompt: "Password",
    echo: false,
    text: "",
    busyText: LOGIN_BUSY,
  }
  // The newest messages, joined: the row holds two lines (flow.rs `compose`).
  const notes = (all: readonly string[]) => all.slice(-GREET_MAX_MESSAGES).map((m) => boundText(m, BOUNDS.greeterMessage)).filter(Boolean).join(" ") || null
  const asksWho: LoginScreen = { ...base, known: false, user: LOGIN_TITLE, login: "", prompt: "Username", echo: true }
  // Someone picked is asked for their password at once; else the next name can be typed, and the last one typed is there to mend.
  const goingBack: LoginScreen = picked ? { ...base, state: "checking" } : s.users === "list" ? asksWho : { ...asksWho, state: "typing", text: GREET_SAMPLE.typedUser, chars: [...GREET_SAMPLE.typedUser].length }
  switch (s.scenario) {
    case "idle":
      return picked ? base : asksWho
    case "typing":
      return { ...base, state: "typing", chars: GREET_SAMPLE.typed }
    case "checking":
      // The answer is wiped as it is sent, so no dots (the lock keeps its).
      return { ...base, state: "checking" }
    case "failed":
      return { ...base, state: "failed", message: picked ? LOGIN_FAILED_KNOWN : LOGIN_FAILED }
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
    case "going-back":
      return { ...goingBack, message: LOGIN_GOING_BACK }
    case "going-back-finger":
      return { ...goingBack, message: `${notes([GREET_SAMPLE.finger])}. ${LOGIN_GOING_BACK}` }
  }
}
