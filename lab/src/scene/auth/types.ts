// Types the auth kit's components share with the screens that compose them.

export type { FieldState } from "./kit"

/** A pinned visual state for a button or icon button (the component sheet); unset, the control is live. */
export type ButtonState = "rest" | "hover" | "pressed" | "focus" | "disabled" | "busy"

export interface AuthUser {
  /** The login name: the avatar's hue comes from it (one user, one color). */
  user: string
  /** The full name (GECOS); empty shows the login name. */
  name: string
  /** A picture (AccountsService icon), or null for the initials tile. */
  picture?: string | null
}

export type PowerAction = "suspend" | "restart" | "shutdown"

/** The "Other…" choice in a user picker: never a login name (a login cannot hold NUL). */
export const OTHER_USER = `${String.fromCharCode(0)}other`
