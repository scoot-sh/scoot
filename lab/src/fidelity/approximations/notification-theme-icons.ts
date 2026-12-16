import type { LabApproximation } from "../types"

export default {
  id: "notification-theme-icons",
  what: "The lab does no icon-theme or desktop-entry lookup: only a sample card carrying its own drawing (the UPower battery) shows an icon, and the rest draw the app's initial. The notification center's sample Power group draws that drawing on its tile only while lab.setCenter({ icons: true }) is on (off by default, as the default shot installs no icons). scootnotify draws the app's icon, on cards and on the center's group tiles alike, where it finds a PNG (app_icon as a file or theme name, a theme name in image-path with no app_icon, else the desktop entry's Icon=), with the same tile, halo and (on a card) critical badge around it, and the initial where it finds none. It reads a group's icon from the group's newest entry that names one, which the lab's single-entry sample does not tell apart.",
} satisfies LabApproximation
