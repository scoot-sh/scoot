import type { LabApproximation } from "../types"

export default {
  id: "lock-avatar",
  what: "The lab draws the auth kit's sample picture (lab.setLock({ picture: true })) where scootlock reads the user's own AccountsService file, and takes the login from lab.setLock where scootlock takes getpwuid's; the tile's color and initials follow the same rule on both sides (scoot_look::avatar_color of the login, the full name's initials).",
} satisfies LabApproximation
