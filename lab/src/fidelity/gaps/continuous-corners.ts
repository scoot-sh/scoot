import type { GapEffect } from "../types"

export default {
  id: "continuous-corners",
  title: "Continuous (squircle) corners",
  description:
    "Corners whose curvature eases in, as macOS and iOS draw them, instead of circular arcs. Every scootui rounded fill (bar, launcher, notifications, popups, and the greeter's card and column panels, which scootgreet will draw with scootui) uses circles. Windows differ only in who chooses the curve: the compositor already cuts window corners and their ring on either curve (rounded/mask.rs), from the user's own [appearance] corner_profile = \"continuous\", but a look cannot set it (it is not on scoot-look's look allowlist), so a look with continuous corners still gets circular windows.",
  cost: "cheap",
  cheaperPath:
    "A superellipse profile in the same per-radius coverage tables scootui already builds, as the compositor's window corners already do: zero per frame, same table cost. Windows need only appearance.corner_profile on scoot-look's look allowlist.",
  tokens: ["lab.corners"],
  surfaces: ["windows", "bar", "launcher", "notifications", "popups", "greeter"],
  rendered: true,
} satisfies GapEffect
