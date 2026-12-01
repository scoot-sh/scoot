// The auth kit's glyphs: line icons on a 24 px box, drawn with a 1.75 px
// round stroke at 20 px (a 16 px slot glyph scales it). Drawn for scoot,
// MIT like the rest of the lab. Natively they become fill paths for
// scootui's path rasterizer (fill only); the shapes are kept simple so the
// outline converts without new geometry.

export const AUTH_ICONS = {
  /** Caps Lock (⇪): an outlined up arrow over a bar. */
  caps: ["M12 4.2 19.6 12.3H15.4V15.6H8.6V12.3H4.4Z", "M8.6 19.4H15.4"],
  /** A failed attempt: a ring with a bar and a dot. */
  alert: ["M12 3.6a8.4 8.4 0 1 0 0 16.8 8.4 8.4 0 0 0 0-16.8Z", "M12 7.8v5.1", "M12 16.1v.2"],
  /** A lockout: a padlock. */
  lock: ["M7.6 10.6V8a4.4 4.4 0 0 1 8.8 0v2.6", "M6.4 10.6h11.2a1 1 0 0 1 1 1v7.2a1 1 0 0 1-1 1H6.4a1 1 0 0 1-1-1v-7.2a1 1 0 0 1 1-1Z"],
  suspend: ["M19.6 14.6A8 8 0 1 1 9.4 4.4a6.4 6.4 0 0 0 10.2 10.2Z"],
  restart: ["M19.4 12a7.4 7.4 0 1 1-2.2-5.3", "M17.6 3.2v3.9h-3.9"],
  shutdown: ["M12 3.6v8", "M7.3 6.3a7.4 7.4 0 1 0 9.4 0"],
  chevron: ["M7.5 10 12 14.5 16.5 10"],
  check: ["M5.6 12.6 9.8 16.8 18.4 7.6"],
  plus: ["M12 5.6v12.8", "M5.6 12h12.8"],
  back: ["M14.6 6.4 9 12l5.6 5.6"],
  switchUser: ["M9.6 11.2a3.4 3.4 0 1 0 0-6.8 3.4 3.4 0 0 0 0 6.8Z", "M3.4 19.6a6.2 6.2 0 0 1 12.4 0", "M15.6 4.6a3.4 3.4 0 0 1 0 6.4", "M18 14a6.2 6.2 0 0 1 2.6 5.6"],
} as const

export type AuthIcon = keyof typeof AUTH_ICONS
