// The add-on looks' wallpaper files, for a local lab run only: vite.config.ts
// puts this module in addon-wallpapers.ts's place when SCOOT_LAB_UNFREE=1.
// Never in a published build: these photos are not free (see
// addon-wallpapers.ts), and scripts/check-bundle.mjs refuses them. Aspect
// files too, but not a portrait one, as for the shipped looks.
export const ADDON_WALLPAPERS = import.meta.glob(["../../../addons/looks/*/wallpaper.{png,jpg,jpeg,webp}", "../../../addons/looks/*/wallpaper.[1-9]*x[1-9]*.{png,jpg,jpeg,webp}", "!../../../addons/looks/*/wallpaper.9x16.*"], { query: "?url", import: "default", eager: true }) as Record<string, string>
