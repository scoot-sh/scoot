// What a lock or greeter composition decides from the look and the output:
// which side the text column takes (opposite the wallpaper's subject,
// brief §2 direction C, with the centered direction B as the fallback) and
// the sample people the previews show.

import { OUTPUTS, state } from "../../state"
import { EDITORIAL_MIN_ASPECT_PERMILLE } from "../../tokens/auth"
import type { Theme } from "../theme"
import type { Side } from "./backdrop"
import type { AuthUser } from "./types"

/**
 * The text column's side: opposite the scene's `composition` (right → text
 * left), centered for a centered or subject-less scene, a photo (its
 * subject is unknown), a narrow output (aspect under 1.25) or a text scale
 * over 1.5.
 */
export function textSide(t: Theme, textScale = 1): Side {
  const out = OUTPUTS[state.output]
  if ((out.w * 1000) / out.h < EDITORIAL_MIN_ASPECT_PERMILLE || textScale > 1.5 || state.photo) return "center"
  const scene = t.look.lab?.["wallpaper-scene"]
  if (!scene) return "center"
  const c = scene.composition ?? "right"
  return c === "right" ? "left" : c === "left" ? "right" : "center"
}

/** A picture for the sample avatar: drawn here, no photo of anyone. */
export const SAMPLE_PICTURE =
  "data:image/svg+xml;utf8," +
  encodeURIComponent(
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#e9b08a"/><stop offset="1" stop-color="#7c5a8e"/></linearGradient></defs><rect width="64" height="64" fill="url(#g)"/><circle cx="32" cy="25" r="11" fill="#2b2230" opacity=".82"/><path d="M10 64c2-14 11-21 22-21s20 7 22 21z" fill="#2b2230" opacity=".82"/></svg>`,
  )

export const LOCK_USER: AuthUser = { user: "alex", name: "Alex Rivera", picture: null }

const NAMES: [string, string][] = [
  ["alex", "Alex Rivera"],
  ["ada", "Ada Lovelace"],
  ["grace", "Grace Hopper"],
  ["kenji", "Kenji Watanabe"],
  ["noor", "Noor Haddad"],
  ["sam", "Sam Okafor"],
  ["sam2", "Sam Okafor"],
  ["lin", "Lin Mei"],
  ["tomas", "Tomás Ruiz"],
]

/** The greeter's users for each sample set. */
export function sampleUsers(set: "one" | "few" | "many"): AuthUser[] {
  const n = set === "one" ? 1 : set === "few" ? 2 : NAMES.length
  return NAMES.slice(0, n).map(([user, name], i) => ({ user, name, picture: i === 1 ? SAMPLE_PICTURE : null }))
}

export const SESSIONS = ["scoot", "scoot (no bar)", "GNOME", "Plasma", "Hyprland", "Sway", "niri", "Xfce", "i3", "Openbox", "LXQt", "Cinnamon"]
