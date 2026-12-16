import type { LabApproximation } from "../types"

export default {
  id: "default-bar-sample-data",
  what: "With the built-in default bar (lab.setBarLayout(\"default\")) the lab draws every module of crates/scootbar/default-bar.toml with sample data: four workspaces, a sample window title, Wi-Fi, volume, battery, a playing track, brightness, three tray items. scootbar drops a module whose source is absent and shows the session's own values, so a headless native shot (PROFILE=laptop) has no volume, media, Bluetooth or tray, a wired network icon and its own title and clock. Layout, spacing, colors and opacity match.",
} satisfies LabApproximation
