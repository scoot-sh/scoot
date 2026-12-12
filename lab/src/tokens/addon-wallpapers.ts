// The add-on looks' wallpaper files (../addons/looks/*/wallpaper.*), as
// presets.ts reads them: none. An add-on look wears a photo whose licence is
// not free (evergreen: the Unsplash License), and the lab's public bundle is
// free (nix/design-lab.nix, scripts/check-bundle.mjs), so the published lab
// draws an add-on look over its `[wallpaper] fill`. vite.config.ts swaps
// this module for addon-wallpapers.unfree.ts when the lab runs with
// SCOOT_LAB_UNFREE=1: a local run, for comparing the lab with native.
export const ADDON_WALLPAPERS: Record<string, string> = {}
