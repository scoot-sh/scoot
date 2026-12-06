// A stand-in for PAM in the showcase, so the kit can be driven live: it
// keeps the length of what was typed (never the keys), "checks" an attempt
// with a short delay, and fails it unless the attempt is exactly eight
// characters. Three failures lock out for 30 s. It keeps the brief's busy
// timing: the spinner appears 300 ms after Enter and, once shown, stays
// 400 ms; keys typed while checking are held and land after the answer,
// under the failure, so its shake and message still show. scootui's
// Attempt (crates/scootui/src/entry/attempt.rs) is the native timing.

import { BUSY_DELAY_MS, BUSY_MIN_MS } from "../../tokens/auth"
import type { AuthKitState } from "./kit"

export const DEMO_LENGTH = 8
const CHECK_MS = 1100
const LOCKOUT_AFTER = 3
const LOCKOUT_S = 30

export function useAuthDemo(kit: AuthKitState) {
  let held = 0
  let failures = 0
  let pending: ReturnType<typeof setTimeout> | null = null
  const busy = () => kit.state === "checking"

  function type(count: number) {
    if (kit.state === "lockout" || kit.state === "disabled") return
    if (busy()) {
      held += count
      return
    }
    kit.message = null
    kit.chars = Math.min(4096, kit.chars + count)
    kit.state = "typing"
  }
  function erase() {
    if (busy() || kit.state === "lockout" || kit.state === "disabled") return
    kit.chars = Math.max(0, kit.chars - 1)
    if (kit.state === "failed") kit.state = kit.chars ? "typing" : "idle"
  }
  function clear() {
    if (busy() || kit.state === "lockout" || kit.state === "disabled") return
    kit.chars = 0
    kit.message = null
    kit.state = "idle"
  }
  function submit() {
    if (busy() || kit.chars === 0 || kit.state === "lockout" || kit.state === "disabled") return
    const ok = kit.chars === DEMO_LENGTH
    const asked = performance.now()
    kit.state = "checking"
    held = 0
    pending = setTimeout(() => {
      // A spinner that appeared stays its minimum before the answer shows.
      const elapsed = performance.now() - asked
      const wait = elapsed >= BUSY_DELAY_MS ? Math.max(0, BUSY_DELAY_MS + BUSY_MIN_MS - elapsed) : 0
      pending = setTimeout(() => answer(ok), wait)
    }, CHECK_MS)
  }
  function answer(ok: boolean) {
    pending = null
    kit.chars = 0
    if (ok) {
      failures = 0
      kit.state = "idle"
      kit.message = "Unlocked (the demo resets)."
      return
    }
    failures++
    if (failures >= LOCKOUT_AFTER) {
      failures = 0
      kit.state = "lockout"
      kit.lockoutSeconds = LOCKOUT_S
      kit.message = null
      return
    }
    // Keys typed while it checked are the retry's start: kept, under the
    // failure (shake and message still show; the next key clears them).
    kit.state = "failed"
    kit.message = null
    kit.chars = held
    held = 0
  }
  function lockoutOver() {
    if (kit.state === "lockout") kit.state = "idle"
  }
  function dispose() {
    if (pending) clearTimeout(pending)
  }
  return { type, erase, clear, submit, lockoutOver, dispose }
}
