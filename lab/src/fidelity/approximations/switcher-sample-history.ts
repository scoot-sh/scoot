import type { LabApproximation } from "../types"

export default {
  id: "switcher-sample-history",
  what: "The lab's switcher orders its cards from the scene (the active workspace's focused window, the rest of its strip, then the other workspaces) because the lab has no focus history; scoot orders them by real recency. The selection, sizes, colors and the position strip match. Its letter tile is cut from the window's app key; scootlaunch cuts it from the desktop entry's Name, which starts with the same letter for every app the lab names. A card's picture is the mocked app, shrunk by the browser; scoot's is the mean of the window's own pixels, and a window that has nothing on it yet shows its icon at 56 px in place of a picture.",
} satisfies LabApproximation
